# Deploying to a Linux VPS

Files for running Techmire Outreach on the existing Contabo VPS (Ubuntu 24.04, aaPanel) at outreach.techmiresolutions.com.
The server is NOT reinstalled; aaPanel's Nginx handles ports 80/443 and SSL; the existing MariaDB 10.11 holds the `techmire_outreach` database; SSH (port 11092) and the firewall are not touched.
The full step-by-step plan (server prep, data move, cutover) is in the "Move Techmire Outreach to the Contabo VPS" doc.

| File | Goes to |
|---|---|
| `nginx-aapanel.conf` | reverse-proxy block for the site in aaPanel (Hasnain sets it up, with SSL) |
| `systemd/*.service`, `systemd/*.timer` | `/etc/systemd/system/`, then `systemctl enable --now techmire-web techmire-worker techmire-scheduler.timer` |
| `env.production.example` | `/opt/techmire/shared/.env` with real values |
| `deploy.sh` | run on the VPS to build and swap in the latest `main` |
| `backup.sh` | nightly cron at 02:00 |

Layout: `/opt/techmire/{src,releases,current,shared/{.env,storage},backups}`.
Everything runs as root (Hasnain's choice). Database: `sql_outreach_techmiresolutions_com`; backup login in `/root/.my.cnf`.
