# PostgreSQL for the r18.dev dump (used by the `r18dev` source).
#
# Built as `r18db:local` and used by two compose services:
#   - r18db:       runs PostgreSQL (default CMD below)
#   - r18db-sync:  one-shot `/setup_db.sh` that downloads and imports the dump
#
# The only additions over the official image are wget/gzip so the same image can
# fetch and unpack the gzipped dump. wget also lets you refresh by hand with
# `docker exec r18db /setup_db.sh`.
# Pin to 17.11 so a data directory seeded from an older 17.x cluster (e.g. the
# previous `postgres:17-bookworm` volume) can be mounted without a major/minor
# incompatibility error.
FROM postgres:17.11-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends wget ca-certificates gzip \
    && rm -rf /var/lib/apt/lists/*

COPY setup_db.sh /setup_db.sh
RUN chmod +x /setup_db.sh

EXPOSE 5432
CMD ["postgres"]
