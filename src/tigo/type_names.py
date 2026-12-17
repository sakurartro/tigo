from dataclasses import dataclass
from pathlib import Path
from datetime import datetime


@dataclass
class Folder:
    folder_path: Path
    exp_date: datetime
    items: list[Path]


@dataclass
class Folders:
    folders: list[Folder]


@dataclass
class File:
    file_path: Path
    exp_date: datetime


@dataclass
class Files:
    files: list[File]


@dataclass
class Items:
    files: Files
    folders: Folders
