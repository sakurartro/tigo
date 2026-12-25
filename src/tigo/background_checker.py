from pathlib import Path
from tigo.type_names import Item, Failed
from tigo.file_checker import notification_on_fail, find_matches
from datetime import datetime
import signal
import time
from tigo.database import Database
import subprocess

class Daemon:
    def __init__(self):
        pass

    def check_items(self):
        global db
        if db is None:
            database = Database()
            database.init_db()
            db = database
        items = db.list_scheduled_items()
        failed: list[Failed] = []
        now = datetime.now()
        for item in items:
            if now > item.exp_date:
                matches = find_matches("/home/sakurartro/projects", str(item.item_path.stem))
                if matches:
                        failed.append(Failed(
                            item=item,
                            num_matches=len(matches),
                            matches=matches
                        )
                    )
                else:
                    db.remove_item(item.item_path)
                    subprocess.run(["rm", "-rf", item.item_path], cwd=item.item_path.parent, check=False)
        db.insert_blocked_items_into_db(failed)

daemon = Daemon()
db: Database | None = None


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
