import sqlite3
from tigo.type_names import File, Files, Folder, Folders, Items
from pathlib import Path
from datetime import date, datetime


# main class for the database
class Database:
    def __init__(self):
        # connection to the database
        data_dir = Path.home() / ".local" / "share" / "tigo"
        data_dir.mkdir(parents=True, exist_ok=True)

        self.db_path = data_dir / "main.db"
        self.conn: sqlite3.Connection = sqlite3.connect(self.db_path)

    def init_db(self) -> None:
        # initializing the database
        cur = self.conn.cursor()
        cur.execute("""
            CREATE TABLE IF NOT EXISTS files_to_expire (
                file_path TEXT NOT NULL PRIMARY KEY,
                exp_date TEXT NOT NULL
            );
        """)
        cur.execute("""
            CREATE TABLE IF NOT EXISTS folders_to_expire (
                folder_path TEXT NOT NULL PRIMARY KEY,
                exp_date TEXT NOT NULL,
                items_when_added TEXT
            );
        """)

    def list_scheduled_items(self) -> Items:
        cur = self.conn.cursor()
        # getting files from the database
        files: list[File] = []
        res = cur.execute("SELECT file_path, exp_date FROM files_to_expire")
        for file_path, exp_date in res.fetchall():
            file_path_formated: Path = Path(file_path)
            exp_date_file_formatted: datetime = datetime.fromisoformat(exp_date)
            files.append(
                File(file_path=file_path_formated, exp_date=exp_date_file_formatted)
            )

        # getting folders from the database
        folders: list[Folder] = []
        res = cur.execute(
            "SELECT folder_path, exp_date, items_when_added FROM folders_to_expire"
        )
        for folder_path, exp_date, items in res.fetchall():
            folder_path_formated: Path = Path(folder_path)
            exp_date_folder_formatted: datetime = datetime.fromisoformat(exp_date)
            items_when_added: list[Path] = [Path(item) for item in items.split("~|~")]
            folders.append(
                Folder(
                    folder_path=folder_path_formated,
                    exp_date=exp_date_folder_formatted,
                    items=items_when_added,
                )
            )

        return Items(files=Files(files), folders=Folders(folders))

    def remove_item_from_files(self, path: Path | str) -> None:
        path = str(path)
        cur = self.conn.cursor()
        with self.conn:
            cur.execute(
                "DELETE FROM files_to_expire WHERE file_path = ?;",
                (path,)
            )

    def remove_item_from_folders(self, path: Path | str) -> None:
        path = str(Path)
        cur = self.conn.cursor()
        with self.conn:
            cur.execute(
                "DELETE FROM folders_to_expire WHERE folder_path = ?;",
                (path,)
            )

    def insert_files_into_db(self, data: list[tuple[Path, datetime]]) -> None:
        data_formatted: list[tuple[str, str]] = [
            (str(item[0]), item[1].isoformat()) for item in data
        ]
        cur = self.conn.cursor()
        with self.conn:
            cur.executemany(
                """
                INSERT INTO files_to_expire (file_path, exp_date)
                VALUES (?, ?)
                ON CONFLICT(file_path) DO UPDATE SET
                    exp_date = excluded.exp_date
                """,
                data_formatted,
            )

    def insert_folders_into_db(
        self, data: list[tuple[Path, datetime, list[str]]]
    ) -> None:
        data_formatted: list[tuple[str, str, str]] = [
            (
                str(item[0]),
                item[1].isoformat(),
                "~|~".join(str(p) for p in item[2]),
            )  # NOTE: ~|~ is a separator for storing a list of files which was in the folder
            for item in data
        ]
        cur = self.conn.cursor()
        with self.conn:
            cur.executemany(
                """
                INSERT INTO folders_to_expire (folder_path, exp_date, items_when_added)
                VALUES (?, ?, ?)
                ON CONFLICT(folder_path) DO UPDATE SET
                    exp_date = excluded.exp_date,
                    items_when_added = excluded.items_when_added
                """,
                data_formatted,
            )
