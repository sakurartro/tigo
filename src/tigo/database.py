from datetime import datetime
import json
import sqlite3
from tigo.type_names import Failed, Item, Match
from pathlib import Path


# main class for the database
class Database:
    def __init__(self, db_path: Path | None = None):
        # connection to the database
        data_dir = Path.home() / ".local" / "share" / "tigo" if db_path is None else db_path
        data_dir.mkdir(parents=True, exist_ok=True)
        self.db_path = data_dir / "main.db"
        self.conn: sqlite3.Connection = sqlite3.connect(self.db_path)

    def init_db(self) -> None:
        # initializing the database
        cur = self.conn.cursor()
        cur.execute("""
            CREATE TABLE IF NOT EXISTS items_to_expire (
                item_path TEXT NOT NULL PRIMARY KEY,
                exp_date TEXT NOT NULL,
                items_inside NULL
            );
        """)
        cur.execute("""
            CREATE TABLE IF NOT EXISTS blocked_items (
                item_path TEXT NOT NULL PRIMARY KEY,
                exp_date TEXT NOT NULL,
                items_inside TEXT,
                num_matches INTEGER NOT NULL,
                matches TEXT NOT NULL
            );
        """)

    def list_scheduled_items(self) -> list[Item]:
        cur = self.conn.cursor()
        res = cur.execute("SELECT item_path, exp_date, items_inside FROM items_to_expire;")
        items: list[Item] = []
        for item_path, exp_date, items_inside in res.fetchall():
            item = Item(Path(item_path), datetime.fromisoformat(exp_date), [Path(path) for path in items_inside.split("~|~")] if items_inside else None)
            items.append(item)
        return items

    def remove_item(self, path: Path | str) -> None:
        path = str(path)
        cur = self.conn.cursor()
        with self.conn:
            cur.execute(
                "DELETE FROM items_to_expire WHERE item_path = ?",
                (path,)
            )

    def insert_items_into_db(self, data: list[Item]):
        cur = self.conn.cursor()
        with self.conn:
            cur.executemany(
                """
                INSERT INTO items_to_expire (item_path, exp_date, items_inside)
                VALUES (?, ?, ?)
                ON CONFLICT (item_path) DO UPDATE SET
                    exp_date = excluded.exp_date,
                    items_inside = excluded.items_inside
                """,
                (
                    (
                        str(item.item_path),
                        item.exp_date.isoformat(),
                        "~|~".join([str(path) for path in item.items_inside]) if item.items_inside is not None else None
                    )
                    for item in data
                )
            )

    def list_blocked_items(self) -> list[Failed]:
        cur = self.conn.cursor()
        res = cur.execute("""
            SELECT item_path, exp_date, items_inside, num_matches, matches
            FROM blocked_items;
        """)
        items: list[Failed] = []
        for item_path, exp_date, items_inside, num_matches, matches in res.fetchall():
            item = Item(
                item_path=Path(item_path),
                exp_date=datetime.fromisoformat(exp_date),
                items_inside=[Path(path) for path in json.loads(items_inside)]
                if items_inside is not None else None,
            )
            items.append(Failed(
                item=item,
                num_matches=num_matches,
                matches=[
                    Match(path=Path(row["path"]), line_num=row["line_num"], text=row["text"])
                    for row in json.loads(matches)
                ],
            ))
        return items

    def remove_blocked_item(self, path: Path | str) -> None:
        cur = self.conn.cursor()
        with self.conn:
            cur.execute(
                "DELETE FROM blocked_items WHERE item_path = ?",
                (str(path),)
            )

    def insert_blocked_items_into_db(self, data: list[Failed]) -> None:
        cur = self.conn.cursor()
        with self.conn:
            cur.executemany(
                """
                INSERT INTO blocked_items (item_path, exp_date, items_inside, num_matches, matches)
                VALUES (?, ?, ?, ?, ?)
                ON CONFLICT (item_path) DO UPDATE SET
                    exp_date = excluded.exp_date,
                    items_inside = excluded.items_inside,
                    num_matches = excluded.num_matches,
                    matches = excluded.matches
                """,
                (
                    (
                        str(failed.item.item_path),
                        failed.item.exp_date.isoformat(),
                        json.dumps([str(path) for path in failed.item.items_inside])
                        if failed.item.items_inside is not None else None,
                        failed.num_matches,
                        json.dumps([
                            {"path": str(match.path), "line_num": match.line_num, "text": match.text}
                            for match in failed.matches
                        ]),
                    )
                    for failed in data
                )
            )
