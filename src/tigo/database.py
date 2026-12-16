import sqlite3
from tigo.type_names import File, Files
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

    def list_scheduled_files(self) -> Files:
        cur = self.conn.cursor()
        files: list[File] = []
        res = cur.execute("SELECT file_path, exp_date FROM files_to_expire")
        for file_path, exp_date in res.fetchall():
            file_path_formated: Path = Path(file_path)
            exp_date_formated: datetime = datetime.fromisoformat(exp_date)
            files.append(File(file_path=file_path_formated, exp_date=exp_date_formated))

        return Files(files)

    def insert_into_db(self, data: list[tuple[Path, datetime]]) -> None:
        path_str = str(data[0][0])
        date_exp = data[0][1].isoformat()
        cur = self.conn.cursor()
        with self.conn:
            cur.execute(
                """
                INSERT INTO files_to_expire (file_path, exp_date)
                VALUES (?, ?)
                ON CONFLICT(file_path) DO UPDATE SET
                    exp_date = excluded.exp_date
                """,
                (path_str, date_exp),
            )
