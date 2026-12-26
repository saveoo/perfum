"""Create a timestamped zip backup of saja.db and images/ into backups/."""

from datetime import datetime
from pathlib import Path
import sqlite3
import zipfile

BASE_DIR = Path(__file__).resolve().parent
DB_PATH = BASE_DIR / "saja.db"
IMAGES_DIR = BASE_DIR / "images"
BACKUP_DIR = BASE_DIR / "backups"


def main() -> None:
    BACKUP_DIR.mkdir(exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    zip_path = BACKUP_DIR / f"saja-backup-{stamp}.zip"
    snap_db = BACKUP_DIR / f"saja-{stamp}.db"

    if DB_PATH.exists():
        # Safe online SQLite backup even while server is running
        with sqlite3.connect(DB_PATH) as src, sqlite3.connect(snap_db) as dst:
            src.backup(dst)

    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        if snap_db.exists():
            zf.write(snap_db, arcname="saja.db")
        if IMAGES_DIR.exists():
            for file in IMAGES_DIR.rglob("*"):
                if file.is_file():
                    zf.write(file, arcname=str(file.relative_to(BASE_DIR)))

    snap_db.unlink(missing_ok=True)
    print(f"Backup created: {zip_path}")


if __name__ == "__main__":
    main()
