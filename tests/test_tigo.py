import time
from prompt_toolkit.application import dummy
import pytest
from pathlib import Path
from tigo.database import Database
import tigo.file_parsing as file_parsing
from datetime import datetime
from tigo.commands.add_command import parse_datetime, insert_into_database
from tigo.type_names import Item
from tigo.file_checker import find_matches

@pytest.fixture
def dummy_files(tmp_path):
  (tmp_path / "folder_a").mkdir()
  (tmp_path / "folder_a" / "file1.txt").touch()
  (tmp_path / "folder_a" / "file2.txt").touch()
  (tmp_path / "empty_folder").mkdir()
  return tmp_path

def test_get_root_items(dummy_files):
    res = file_parsing.get_root_items(dummy_files)
    exp = [Path(dummy_files / "folder_a"), Path(dummy_files / "empty_folder")]
    assert sorted(res) == sorted(exp)

def test_get_folder_items(dummy_files):
    res1 = file_parsing.get_folder_items(Path(dummy_files / "folder_a"))
    res2 = file_parsing.get_folder_items(Path(dummy_files / "empty_folder"))
    exp1 = [Path(dummy_files / "folder_a" / "file1.txt"), Path(dummy_files / "folder_a" / "file2.txt")]
    exp2 = []
    assert sorted(res1) == sorted(exp1)
    assert res2 == exp2

def test_parse_datetime():
    res1 = parse_datetime("2012-01-10 12:00")
    exp1 = datetime.strptime("2012-01-10 12:00", "%Y-%m-%d %H:%M")
    res2 = parse_datetime("hahah lol xd")
    val2 = None

    assert res1 == exp1
    assert res2 == val2


def test_database_insertion(dummy_files):
    db = Database(dummy_files)
    db.init_db()
    folder = dummy_files / "folder_a"
    empty_folder = dummy_files / "empty_folder"
    file1 = folder / "file1.txt"
    file2 = folder / "file2.txt"
    paths = [folder, empty_folder, file1, file2]
    expiration = datetime(2012, 1, 10, 12, 0)

    insert_into_database(paths, expiration, db)

    items_by_path = {
        item.item_path: item for item in db.list_scheduled_items()
    }
    assert set(items_by_path) == set(paths)

    for path in paths:
        assert items_by_path[path].exp_date == expiration, path

    assert sorted(items_by_path[folder].items_inside or []) == [file1, file2]
    for path in (empty_folder, file1, file2):
        assert items_by_path[path].items_inside is None, path


def test_delete_expired_items(dummy_files, monkeypatch):
    from tigo import background_checker

    root = dummy_files
    linked_folder = root / "folder_a"
    linked_file = root / "linked.txt"
    free_folder = root / "free_folder"
    free_file = root / "free.txt"
    linked_file.touch()
    free_file.touch()
    free_folder.mkdir()
    (free_folder / "child.txt").touch()
    (root / "references.txt").write_text(f"{linked_folder}\n{linked_file}\n", encoding="utf-8")

    db = Database(root)
    db.init_db()
    paths = [linked_folder, linked_file, free_folder, free_file]
    insert_into_database(paths, datetime(2012, 1, 10, 12, 0), db)

    notifications = []

    def search_test_directory(_root, query):
        return find_matches(root, query)

    def record_notification(path, count):
        notifications.append((path, count))

    monkeypatch.setattr(background_checker, "db", db)
    monkeypatch.setattr(background_checker, "find_matches", search_test_directory)
    monkeypatch.setattr(background_checker, "notification_on_fail", record_notification)

    background_checker.daemon.check_items()

    assert linked_folder.is_dir()
    assert linked_file.is_file()
    assert not free_folder.exists()
    assert not free_file.exists()
    assert {item.item_path for item in db.list_scheduled_items()} == {linked_folder, linked_file}
    expected_notifications = [(str(linked_folder), 1), (str(linked_file), 1)]
    assert sorted(notifications) == sorted(expected_notifications)

    notifications.clear()
    background_checker.daemon.check_items()

    assert sorted(notifications) == sorted(expected_notifications)
