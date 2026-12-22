from dataclasses import dataclass
from typing import NamedTuple
from pathlib import Path
from datetime import datetime


@dataclass
class Item:
    item_path: Path
    exp_date: datetime
    items_inside: list[Path] | None = None

@dataclass
class Match:
    path: Path
    line_num: int
    text: str

@dataclass
class Failed:
    item: Item
    num_matches: int
    matches: list[Match]
