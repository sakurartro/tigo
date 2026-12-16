from pathlib import Path


def get_root_files(root: str | Path) -> list[str] | None:
    path = Path(root)
    if path.is_dir():
        return [item.name for item in path.iterdir() if item.is_file()]
    return None
