import typer
from tigo.commands.add_command import add_schedule_app, status_app


app = typer.Typer()
app.add_typer(add_schedule_app, name="add")
app.add_typer(status_app, name="status")


@app.callback()
def main():
    """Tigo"""

if __name__ == "__main__":
    app()
