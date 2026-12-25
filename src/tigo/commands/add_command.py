import argparse
from tigo import file_parsing
from pathlib import Path
from datetime import datetime
from tigo.scheduling import insert_into_database


# ---------------------------------------------

def parse_datetime(datetime_str: str) -> datetime | None:
    try:
        dt: datetime = datetime.strptime(datetime_str, "%Y-%m-%d %H:%M")
        return dt
    except ValueError:
        return None


# ---------------------------------------------


def add_schedule_app(parser: argparse.ArgumentParser) -> None:
    def schedule_app_default(args: argparse.Namespace) -> None:
        parser.print_help()

    parser.set_defaults(run=schedule_app_default)
    commands = parser.add_subparsers()
    commands.add_parser(".").set_defaults(run=add_current_dir)

    file_command = commands.add_parser("file")
    file_command.add_argument("paths", nargs="+", type=Path, help="Files or folders to schedule")
    file_command.add_argument("--date", "-d", help="Expiration date (YYYY-MM-DD HH:MM)")
    file_command.set_defaults(run=add_file_command)


def prompt_date(message: str) -> str:
    try:
        return input(message)
    except (EOFError, KeyboardInterrupt):
        print("Aborted.")
        raise SystemExit(1)


def add_current_dir(args: argparse.Namespace) -> None:
    interactive_mode(Path.cwd())


def add_file_command(args: argparse.Namespace) -> None:
    date = args.date
    if date is None:
        date = prompt_date(
            "Enter date and time (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30): "
        )
    dt = parse_datetime(date)
    if dt is None:
        print("Wrong exp. date format, the correct format: YYYY-MM-DD HH:MM")
        raise SystemExit(1)
    insert_into_database(paths=args.paths, dt=dt)

def interactive_mode(root) -> None:
    import questionary
    root_items = file_parsing.get_root_items(root)
    if not root_items:
        print("Root is empty")
        return
    selected: list = questionary.checkbox(
        "Select items to schedule for deletion", choices=[str(item) for item in root_items]
    ).ask()
    if not selected:
        print("Nothing was selected")
        return
    exp_date: str = prompt_date(
        "Enter date and time (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30): "
    )
    dt: datetime | None = parse_datetime(datetime_str=exp_date)
    if dt is None:
        print("Wrong exp. date format, the correct format: YYYY-MM-DD HH:MM")
        return
    insert_into_database(paths=list(map(Path, selected)), dt=dt)
