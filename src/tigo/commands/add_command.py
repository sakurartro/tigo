import typer
from tigo.database import Database
from tigo import file_parsing
from pathlib import Path
import questionary
from datetime import datetime
from tigo.background_checker import db


add_schedule_app = typer.Typer(help="add files to remove on schedule")

cwd_path = Path.cwd()

#----------------------------------------------
#------------HELPERS---------------------------
# ----------------------------------------------

def parse_datetime(datetime_str: str) -> datetime | None:
    try:
        dt: datetime = datetime.strptime(datetime_str, "%Y-%m-%d %H:%M")
        return dt
    except ValueError:
        return None



def insert_into_db(data_for_db: list[dict]) -> None:
    files_to_insert: list[tuple[Path, datetime]] = []
    folders_to_insert: list[tuple[Path, datetime, list[str]]] = []
    for element in data_for_db:
        is_folder: bool = True if element.get("items", None) is not None else False

        if is_folder:
            folders_to_insert.append(
                (element["path"], element["exp_date"], element["items"])
            )
        else:
            files_to_insert.append((element["path"], element["exp_date"]))

    db.insert_files_into_db(files_to_insert)
    db.insert_folders_into_db(folders_to_insert)


@add_schedule_app.callback(invoke_without_command=True)
def schedule_app_default(ctx: typer.Context) -> None:
    if ctx.invoked_subcommand is None:
        typer.echo(ctx.get_help())
        return

@add_schedule_app.command(".")
def add_current_dir() -> None:
    interactive_mode(cwd_path)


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

    data_for_db: list[dict] = []
    for item in paths:
        path = Path(item)
        if not path.exists():
            typer.echo(f"File: {path} doesn't exist")
            continue

        if path.is_file():
            data_for_db.append(
                {
                    "type": "file",
                    "path": path,
                    "exp_date": dt
                }
            )

        elif path.is_dir():
            data_for_db.append(
                {
                    "type": "folder",
                    "path": path,
                    "exp_date": dt,
                    "items": file_parsing.get_folder_files(path)
                }
            )
    insert_into_db(data_for_db=data_for_db)


def interactive_mode(root) -> None:
    root_files: list[str] | None = file_parsing.get_root_files(root)
    root_folders: list[str] | None = file_parsing.get_root_folders(root)
    print(root_files, root_folders, sep="\n")
    if root_files or root_folders:
        choices = []
        if root_files and root_folders:
            choices = root_files + root_folders
        elif root_files:
            choices = root_files
        elif root_folders:
            choices = root_folders
        selected: list = questionary.checkbox(
            "Select items to schedule for deletion", choices=choices
        ).ask()
        if not selected:
            typer.echo("Nothing was selected")
            return
        data_for_db: list[dict] = []
        exp_date: str = typer.prompt(
            "Enter date and time for (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30):"
        )
        dt: datetime | None = parse_datetime(datetime_str=exp_date)
        if dt is None:
            typer.echo("Wrong exp. date format, the correct format: YYYY-MM-DD HH:MM")
            return

        for item in selected:
            full_path = (root / item).resolve()
            if not full_path.exists():
                typer.echo(f"File: {full_path} doesn't exist")
                return
            item_type = "file" if Path(root / item).is_file() else "folder"
            if item_type == "file":
                data_for_db.append(
                    {"type": item_type, "path": root / item, "exp_date": dt}
                )

            elif item_type == "folder" and root_folders is not None:
                data_for_db.append(
                    {
                        "type": item_type,
                        "path": root / item,
                        "exp_date": dt,
                        "items": file_parsing.get_folder_files(root / item),
                    }
                )

        insert_into_db(data_for_db=data_for_db)


    else:
        typer.echo("There're no files in the current working directory")
