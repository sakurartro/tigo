import typer
from tigo.type_names import Failed
from tigo.background_checker import db
from pathlib import Path


status_app = typer.Typer(help="status of the app")

#-----------------------------------------
def status_little():
    blocked = db.list_blocked_items()
    scheduled = db.list_scheduled_items()
    typer.echo(f"Scheduled: {len(scheduled)}")
    typer.echo(f"Blocked: {len(blocked)}")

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
        line = f"\t{i + 1} | {source_line}"
        if i == idx:
            line = typer.style(line, fg=typer.colors.RED, bold=True)
        result.append(line)
    return result

def status_full():
    blocked = db.list_blocked_items()
    scheduled = db.list_scheduled_items()
    typer.echo(f"Scheduled: {len(scheduled)}")
    typer.echo(f"Blocked: {len(blocked)}")

    for item in blocked:
        matches = item.matches
        print(item.item.item_path)
        for match in matches:
            print(f"  {match.path}:{match.line_num}")
            res = get_lines_nearby(match.path, match.line_num)
            if not res:
                continue
            else:
                typer.echo("\n".join(res))
#-----------------------------------------


@status_app.callback(invoke_without_command=True)
def app_status(
    ctx: typer.Context,
    full: bool = typer.Option(False, "--full", help="Show full status"),
) -> None:
    if ctx.invoked_subcommand is None:
        if not full:
            status_little()
        else:
            status_full()
