from pathlib import Path
from tigo.type_names import Items, File, Files, Folder, Folders
from datetime import datetime
import signal
import time
from tigo.database import Database
import subprocess

class Daemon:
    def __init__(self):
        pass

    def check_items(self):
        items = db.list_scheduled_items()
        items = items.files.files + items.folders.folders
        now = datetime.now()
        for item in items:
            if now > item.exp_date:
                if isinstance(item, Folder):
                    db.remove_item_from_folders(item.folder_path)
                    command = ["rm", "-rf", item.folder_path]
                    subprocess.run(command, check=False)

                elif isinstance(item, File):
                    db.remove_item_from_files(item.file_path)
                    command = ["rm", "-rf", item.file_path]
                    subprocess.run(command, check=False)

daemon = Daemon()
db = Database()
db.init_db()


running = True

def handle_sigterm(signum, frame):
    global running
    running = False

signal.signal(signal.SIGTERM, handle_sigterm)
signal.signal(signal.SIGINT, handle_sigterm)


def main():
    while running:
        daemon.check_items()
        time.sleep(2)

if __name__ == "__main__":
    main()
