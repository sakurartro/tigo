import typer
import os
import tigo.file_parsing as fp #for simplicity
from pathlib import Path

app = typer.Typer()


@app.callback()
def main():
    """Tigo"""

@app.command()
def cwd():
    cwd_files: list[str] | None = fp.get_root_files(Path.cwd())
    if cwd_files:
        for file in cwd_files:
            print(file)
    else:
        typer.echo("There're no files in the current working directory")

if __name__ == "__main__":
    app()
