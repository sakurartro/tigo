import argparse
from contextlib import closing
from pathlib import Path
from tigo.database import Database


def status_app(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--full", action="store_true", help="Show full status")
    parser.set_defaults(run=app_status)

#-----------------------------------------
def status_little(db: Database):
    blocked = db.list_blocked_items()
    scheduled = db.list_scheduled_items()
    print(f"Scheduled: {len(scheduled)}")
    print(f"Blocked: {len(blocked)}")

def get_lines_nearby(path: Path | str, line_num: int, block_size: int = 5) -> list[str]:
    try:
        with open(path, "r", encoding="utf-8", errors="ignore") as f:
            lines = f.readlines()
    except Exception:
        return []

    idx = line_num - 1
    start = max(0, idx - block_size)
    end = min(len(lines), idx + block_size + 1)

    result = []
    for i in range(start, end):
        source_line = lines[i].rstrip("\r\n")
        marker = "X" if i == idx else " "
        line = f"\t{marker} {i + 1} | {source_line}"
        result.append(line)

    return result

def status_full(db: Database):
    blocked = db.list_blocked_items()
    scheduled = db.list_scheduled_items()
    print(f"Scheduled: {len(scheduled)}")
    print(f"Blocked: {len(blocked)}")

    for item in blocked:
        matches = item.matches
        print(item.item.item_path)
        for match in matches:
            print(f"  {match.path}:{match.line_num}")
            res = get_lines_nearby(match.path, match.line_num)
            if not res:
                continue
            else:
                print("\n".join(res))
#-----------------------------------------


def app_status(args: argparse.Namespace) -> None:
    db = Database()
    with closing(db.conn):
        db.init_db()
        if args.full:
            status_full(db)
        else:
            status_little(db)
