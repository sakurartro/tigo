from pathlib import Path


def get_root_files(root: str | Path) -> list[str] | None:
    path = Path(root)
    if path.is_dir():
        return [item.name for item in path.iterdir() if item.is_file()]
    return None


def get_root_folders(root: str | Path) -> list[str] | None:
    data: list[dict] = []
    path = Path(root)
    if path.is_dir():
        return [item.name for item in path.iterdir() if item.is_dir()]

    return None


def get_folder_files(folder_path: str | Path) -> list[Path] | None:
    data: list[Path] = []
    path = Path(folder_path)
    if path.is_dir():
        data = [item for item in path.iterdir()]
        return data
    return None
