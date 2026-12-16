import typer
from tigo import file_parsing
from pathlib import Path
import questionary
from datetime import datetime
from tigo.database import Database

app = typer.Typer()
db = Database()
db.init_db()
cwd_path: Path = Path.cwd()


@app.callback()
def main():
    """Tigo"""


@app.command()
def cwd():
    cwd_files: list[str] | None = file_parsing.get_root_files(cwd_path)
    if cwd_files:
        selected: list = questionary.checkbox(
            "Select files to schedule for deletion", choices=cwd_files
        ).ask()
        if not selected:
            typer.echo("Nothing was selected")
            return
        date_mode: str = questionary.select(
            "Apply one date for all files or specific date for every file?",
            choices=["Apply to all", "Choose specific date for every file"],
        ).ask()
        if date_mode == "Apply to all":
            exp_date: str = typer.prompt(
                f"Enter date and time (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30):"
            )
            dt: datetime = datetime.strptime(exp_date, "%Y-%m-%d %H:%M")
            data_for_db: list[tuple[Path, datetime]] = []
            for file in selected:
                data_for_db.append(
                    (
                        cwd_path / file,
                        dt,
                    )  # NOTE: cwd_path / file is equal to Path.joinpath(cwd_path, file)
                )

            db.insert_into_db(data_for_db)
        else:
            data_for_db: list[tuple[Path, datetime]] = []
            for file in selected:
                exp_date: str = typer.prompt(
                    f"Enter date and time for {file} (YYYY-MM-DD HH:MM, e.g. 2026-12-16 14:30):"
                )
                dt: datetime = datetime.strptime(exp_date, "%Y-%m-%d %H:%M")
                data_for_db.append(
                    (
                        cwd_path / file,
                        dt,
                    )  # NOTE: cwd_path / file is equal to Path.joinpath(cwd_path, file)
                )
            db.insert_into_db(data_for_db)

    else:
        typer.echo("There're no files in the current working directory")


if __name__ == "__main__":
    app()
