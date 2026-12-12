#!/usr/bin/env bash
# Nightly database backup, kept 14 days. Cron: 0 2 * * * /opt/techmire/current/deploy/backup.sh
set -euo pipefail
dir=/opt/techmire/backups
mkdir -p "$dir"
mariadb-dump --defaults-file=/root/.my.cnf --single-transaction --routines sql_outreach_techmiresolutions_com | gzip > "$dir/techmire-$(date +%F).sql.gz"
find "$dir" -name 'techmire-*.sql.gz' -mtime +14 -delete
