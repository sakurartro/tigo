from dataclasses import dataclass
from pathlib import Path
from datetime import datetime


@dataclass
class File:
    file_path: Path
    exp_date: datetime


@dataclass
class Files:
    files: list[File]
