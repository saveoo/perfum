#!/usr/bin/env bash
set -Eeuo pipefail

usage() {
  echo "Usage: $0 backup <database-path> <backup-directory> [retention-count]" >&2
  echo "       $0 restore <backup-file> <new-database-path>" >&2
  exit 2
}

command -v sqlite3 >/dev/null || { echo "sqlite3 CLI is required" >&2; exit 1; }
[[ $# -ge 1 ]] || usage
mode="$1"; shift

safe_sqlite_path() {
  case "$1" in *"'"*|*$'\n'*|*$'\r'*) echo "Paths containing quotes or newlines are not supported" >&2; exit 2;; esac
}

integrity_check() {
  local result
  result="$(sqlite3 "$1" 'PRAGMA integrity_check;')"
  [[ "$result" == "ok" ]] || { echo "SQLite integrity_check failed: $result" >&2; return 1; }
}

case "$mode" in
  backup)
    [[ $# -ge 2 && $# -le 3 ]] || usage
    db="$(realpath "$1")"
    backup_dir="$(realpath -m "$2")"
    retention="${3:-14}"
    [[ -f "$db" ]] || { echo "Database file does not exist" >&2; exit 1; }
    [[ "$retention" =~ ^[1-9][0-9]*$ ]] || { echo "Retention must be a positive integer" >&2; exit 2; }
    safe_sqlite_path "$db"; safe_sqlite_path "$backup_dir"
    repo_root="$(git -C "$(dirname "$0")/../.." rev-parse --show-toplevel 2>/dev/null || true)"
    if [[ -n "$repo_root" ]]; then
      case "$backup_dir/" in "$repo_root/"*) echo "Backup directory must be outside the Git working tree" >&2; exit 1;; esac
    fi
    mkdir -p "$backup_dir"
    lock="$backup_dir/.saja-backup.lock"
    mkdir "$lock" 2>/dev/null || { echo "Another backup/retention operation is running" >&2; exit 1; }
    trap 'rmdir "$lock" 2>/dev/null || true' EXIT
    stamp="$(date -u +%Y%m%dT%H%M%SZ)"
    output="$backup_dir/saja-$stamp.sqlite"
    temp="$backup_dir/.saja-$stamp.sqlite.tmp"
    [[ ! -e "$output" && ! -e "$temp" ]] || { echo "Backup filename collision" >&2; exit 1; }
    sqlite3 "$db" ".timeout 10000" ".backup '$temp'"
    integrity_check "$temp"
    chmod 600 "$temp"
    mv "$temp" "$output"
    bytes="$(wc -c < "$output" | tr -d ' ')"
    printf 'created_utc=%s\nsize_bytes=%s\n' "$stamp" "$bytes" > "$output.meta"
    chmod 600 "$output.meta"
    while IFS= read -r old; do
      [[ -n "$old" ]] || continue
      rm -f -- "$old" "$old.meta"
    done < <(find "$backup_dir" -maxdepth 1 -type f -name 'saja-*.sqlite' -printf '%f\n' | sort -r | tail -n "+$((retention + 1))" | sed "s#^#$backup_dir/#")
    printf 'Backup created: %s (%s bytes)\n' "$output" "$bytes"
    ;;
  restore)
    [[ $# -eq 2 ]] || usage
    source="$(realpath "$1")"
    destination="$(realpath -m "$2")"
    safe_sqlite_path "$source"; safe_sqlite_path "$destination"
    [[ -f "$source" ]] || { echo "Backup file does not exist" >&2; exit 1; }
    [[ ! -e "$destination" ]] || { echo "Refusing to overwrite an existing database; choose a new path" >&2; exit 1; }
    integrity_check "$source"
    mkdir -p "$(dirname "$destination")"
    temp="$destination.restore.tmp.$$"
    trap 'rm -f "$temp"' EXIT
    sqlite3 "$source" ".timeout 10000" ".backup '$temp'"
    integrity_check "$temp"
    chmod 600 "$temp"
    # Hard-link creation is atomic and fails if another process created the destination.
    ln "$temp" "$destination"
    rm -f "$temp"
    trap - EXIT
    printf 'Restored verified backup to new path: %s\n' "$destination"
    ;;
  *) usage ;;
esac
