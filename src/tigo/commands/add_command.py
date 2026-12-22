import typer
from tigo.database import Database
from tigo import file_parsing
from tigo.type_names import Item
from pathlib import Path
import questionary
from datetime import datetime
from tigo.background_checker import db


add_schedule_app = typer.Typer(help="add files to remove on schedule")
status_app = typer.Typer(help="status of the app")

cwd_path = Path.cwd()

#----------------------------------------------
#------------HELPERS---------------------------
# ---------------------------------------------

def parse_datetime(datetime_str: str) -> datetime | None:
    try:
        dt: datetime = datetime.strptime(datetime_str, "%Y-%m-%d %H:%M")
        return dt
    except ValueError:
        return None

def insert_into_database(paths: list[Path], dt: datetime, test_db: Database | None = None): #test_db is used for testing the database
    data_for_db: list[Item] = []
    for path in paths:
        items_inside = None
        if path.is_dir():
            items_inside = file_parsing.get_folder_items(path) or None
        data_for_db.append(Item(item_path=path, exp_date=dt, items_inside=items_inside))
    target_db = db if test_db is None else test_db
    target_db.insert_items_into_db(data_for_db)


#----------------------------------------------
#----------------------------------------------
# ---------------------------------------------



@add_schedule_app.callback(invoke_without_command=True)
def schedule_app_default(ctx: typer.Context) -> None:
    if ctx.invoked_subcommand is None:
        typer.echo(ctx.get_help())
        return

@add_schedule_app.command(".")
def add_current_dir() -> None:
    interactive_mode(cwd_path)

@status_app.callback(invoke_without_command=True)
def app_status(ctx: typer.Context) -> None:
    if ctx.invoked_subcommand is None:
        blocked = db.list_blocked_items()
        scheduled = db.list_scheduled_items()
        typer.echo(f"Scheduled: {len(scheduled)}")
        typer.echo(f"Blocked: {len(blocked)}")

@add_schedule_app.command("file")
def add_file_command(
    paths: list[Path] = typer.Argument(..., help="Files or folders to schedule"),
    date: str | None = typer.Option(
        None, "--date", "-d", help="Expiration date (YYYY-MM-DD HH:MM)"
    ),
) -> None:
    if date is None:
        date = typer.prompt(
            "Enter date and time (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30)"
    )
    dt = parse_datetime(date)
    if dt is None:
        typer.echo("Wrong exp. date format, the correct format: YYYY-MM-DD HH:MM")
        raise typer.Exit(1)
    insert_into_database(paths=paths, dt=dt)

def interactive_mode(root) -> None:
    root_items = file_parsing.get_root_items(root)
    if not root_items:
        typer.echo("Root is empty")
        return
    selected: list = questionary.checkbox(
        "Select items to schedule for deletion", choices=[str(item) for item in root_items]
    ).ask()
    if not selected:
        typer.echo("Nothing was selected")
        return
    exp_date: str = typer.prompt(
        "Enter date and time for (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30):"
    )
    dt: datetime | None = parse_datetime(datetime_str=exp_date)
    if dt is None:
        typer.echo("Wrong exp. date format, the correct format: YYYY-MM-DD HH:MM")
        return
    insert_into_database(paths=list(map(Path, selected)), dt=dt)
