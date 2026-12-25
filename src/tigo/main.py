import argparse
from tigo.commands.add_command import add_schedule_app
from tigo.commands.status_command import status_app


def app() -> None:
    parser = argparse.ArgumentParser(description="Tigo")
    commands = parser.add_subparsers(dest="command")
    add_schedule_app(commands.add_parser("add", help="add files to remove on schedule"))
    status_app(commands.add_parser("status", help="status of the app"))

    args = parser.parse_args()
    if args.command is None:
        parser.error("Missing command.")
    args.run(args)


if __name__ == "__main__":
    app()
