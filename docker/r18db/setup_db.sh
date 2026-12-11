#!/bin/bash
# Download the latest r18.dev PostgreSQL dump (CC0) and import it into `$R18_DB`.
#
# Runs as the compose one-shot service `r18db-sync`, or inside the running
# database container to refresh on demand:
#
#   docker compose run --rm r18db-sync
#   docker exec -it r18db /setup_db.sh
#
# The download is kept on the `r18db-dump` volume (`/dump/latest`), so an
# unchanged weekly dump is not imported again. `wget -N` keeps the file (and its
# mtime) when the server reports no change.
set -euo pipefail

DB_USER="${POSTGRES_USER:-postgres}"
ADMIN_DB="${POSTGRES_DB:-postgres}"
DB_NAME="${R18_DB:-r18}"
DUMP_DIR="${R18_DUMP_DIR:-/dump}"
DUMP_FILE="${DUMP_DIR}/latest"

mkdir -p "$DUMP_DIR"
cd "$DUMP_DIR"

echo "waiting for PostgreSQL at ${PGHOST:-localhost} ..."
until pg_isready -q -U "$DB_USER" -d "$ADMIN_DB"; do
    sleep 2
done

OLD=0
if [ -e "$DUMP_FILE" ]; then
    OLD=$(date -r "$DUMP_FILE" +%s 2>/dev/null || echo 0)
fi

echo "downloading https://r18.dev/dumps/latest ..."
wget -N -nv "https://r18.dev/dumps/latest"

NEW=$(date -r "$DUMP_FILE" +%s 2>/dev/null || echo 0)
DB_EXISTS=$(psql -tA -U "$DB_USER" -d "$ADMIN_DB" \
    -c "SELECT 1 FROM pg_database WHERE datname = '${DB_NAME}'" 2>/dev/null \
    | tr -d '[:space:]' || true)

if [ "$NEW" = "$OLD" ] && [ "$DB_EXISTS" = "1" ]; then
    echo "R18.dev dump unchanged and ${DB_NAME} already present; nothing imported."
    exit 0
fi

# Drop any live connections so DROP DATABASE can proceed (the API reconnects on
# its next query).
psql -U "$DB_USER" -d "$ADMIN_DB" -v ON_ERROR_STOP=1 -q -c \
    "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
     WHERE datname = '${DB_NAME}' AND pid <> pg_backend_pid()" >/dev/null
psql -U "$DB_USER" -d "$ADMIN_DB" -v ON_ERROR_STOP=1 -q \
    -c "DROP DATABASE IF EXISTS \"${DB_NAME}\""
psql -U "$DB_USER" -d "$ADMIN_DB" -v ON_ERROR_STOP=1 -q \
    -c "CREATE DATABASE \"${DB_NAME}\""

echo "importing ${DUMP_FILE} into ${DB_NAME} (this can take several minutes) ..."
zcat "$DUMP_FILE" | psql -U "$DB_USER" -d "$DB_NAME" -v ON_ERROR_STOP=1 -q

# Trigram indexes let the `r18dev` source's title substring search (title_ja/
# title_en ILIKE '%…%') use an index instead of a full scan. They live in the
# database, so they must be rebuilt after the dump re-creates it.
echo "building pg_trgm title indexes ..."
psql -U "$DB_USER" -d "$DB_NAME" -v ON_ERROR_STOP=1 -q \
    -c "CREATE EXTENSION IF NOT EXISTS pg_trgm" \
    -c "CREATE INDEX IF NOT EXISTS derived_video_title_ja_trgm_idx ON derived_video USING gin (title_ja gin_trgm_ops)" \
    -c "CREATE INDEX IF NOT EXISTS derived_video_title_en_trgm_idx ON derived_video USING gin (title_en gin_trgm_ops)"

echo "R18.dev Database Refresh Completed"
