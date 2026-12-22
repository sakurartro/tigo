"""
This file contains code for checking file's mention in other files before its deletion.
"""
from pathlib import Path
import subprocess
import shutil
from fnmatch import fnmatchcase
from tigo.type_names import Match


IGNORE_DIRS = [
    ".git",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    "build",
    "dist",
    "target",
    "node_modules",
    ".next",
]
IGNORE_FILES = [
    ".ignore",
    ".gitignore",
    ".gitattributes",
    ".gitmodules",
    "uv.lock",
    "poetry.lock",
    "Pipfile.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
]

def iter_dir(root: Path | str):
    root = Path(root)
    for item in Path.iterdir(root):
        if item.is_file():
            if any(fnmatchcase(item.name, pattern) for pattern in IGNORE_FILES):
                continue
            yield item
        elif item.is_dir():
            if any(fnmatchcase(item.name, pattern) for pattern in IGNORE_DIRS):
                continue
            yield from iter_dir(item)

def is_binary(file_path: Path | str) -> bool:
    file_path = Path(file_path)
    try:
        with open(file_path, "rb") as f:
            chunk = f.read(1024)
            if b"\x00" in chunk:
                return True
        return False
    except OSError:
        return True


def check_rg() -> bool:
    return False if not shutil.which("rg") else True

def check_grep() -> bool:
    return False if not shutil.which("grep") else True

def find_matches(root: Path | str, query: str) -> list[Match]:
    matches: list[Match] = []
    if check_rg():
        exclude_files = [f"--glob=!{pattern}" for pattern in IGNORE_FILES]
        exclude_dirs = [f"--glob=!{pattern}/" for pattern in IGNORE_DIRS]
        res = subprocess.run(
            [
                "rg", "-F", "--line-number", "--no-heading", "--color=never",
                "--null", *exclude_files, *exclude_dirs, "--", query, str(root),
            ],
            capture_output=True,
            text=True,
        )
        for line in res.stdout.splitlines():
            path, rest = line.split("\0", 1)
            line_num, text = rest.split(":", 1)
            matches.append(Match(path=Path(path), line_num=int(line_num), text=text))
    #in case ripgrep check failed
    elif check_grep():
        exclude_files = [f"--exclude={pattern}" for pattern in IGNORE_FILES]
        exclude_dirs = [f"--exclude-dir={pattern}" for pattern in IGNORE_DIRS]
        res = subprocess.run(
            [
                "grep", "-rnIFZ", "--color=never", *exclude_files, *exclude_dirs,
                "--", query, str(root),
            ],
            capture_output=True,
            text=True,
        )
        for line in res.stdout.splitlines():
            path, rest = line.split("\0", 1)
            line_num, text = rest.split(":", 1)
            matches.append(Match(path=Path(path), line_num=int(line_num), text=text))
    #in case ripgrep and grep check failed(lmao what are u using)
    else:
        for file_path in iter_dir(root):
            if is_binary(file_path):
                continue
            try:
                with open(file_path, "r", encoding="utf-8", errors="ignore") as f:
                    for line_num, line in enumerate(f, 1):
                        if query in line:
                            matches.append(Match(path=Path(file_path), line_num=int(line_num), text=line))
            except OSError:
                continue


    return matches


def notification_on_fail(filename: str, counts: int):
    subprocess.run([
        "notify-send", "-a", "tigo", "-i", "dialog-warning", "-u", "normal", "Deletion blocked", f"{filename} is still references in {counts} files. Run tigo blocked for details.", "-t", "0"
    ], capture_output=False)
