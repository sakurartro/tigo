from contextlib import closing
from datetime import datetime
from pathlib import Path

from tigo import file_parsing
from tigo.database import Database
from tigo.type_names import Item


def insert_into_database(paths: list[Path], dt: datetime, test_db: Database | None = None): #test_db is used for testing the database
    data_for_db: list[Item] = []
    for path in paths:
        items_inside = None
        if path.is_dir():
            items_inside = file_parsing.get_folder_items(path) or None
        data_for_db.append(Item(item_path=path, exp_date=dt, items_inside=items_inside))
    if test_db is not None:
        test_db.insert_items_into_db(data_for_db)
        return
    db = Database()
    with closing(db.conn):
        db.init_db()
        db.insert_items_into_db(data_for_db)
