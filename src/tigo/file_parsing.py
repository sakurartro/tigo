from pathlib import Path


def get_root_items(root: Path) -> list[Path]:
    return [item for item in Path.iterdir(root)]

def get_folder_items(folder_path: Path) -> list[Path]:
    if not folder_path.is_dir():
        return []
    return [item for item in folder_path.iterdir()]
