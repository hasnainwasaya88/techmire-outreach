# Deploying to a Linux VPS

Files for running Techmire Outreach on Ubuntu 24.04 behind Caddy at outreach.techmiresolutions.com.
The full step-by-step plan (server prep, data move, cutover) is in the "Move Techmire Outreach to the Contabo VPS" doc.

| File | Goes to |
|---|---|
| `Caddyfile` | `/etc/caddy/Caddyfile` (HTTPS is automatic) |
| `systemd/*.service`, `systemd/*.timer` | `/etc/systemd/system/`, then `systemctl enable --now techmire-web techmire-worker techmire-scheduler.timer` |
| `env.production.example` | `/opt/techmire/shared/.env` with real values |
| `deploy.sh` | run on the VPS to build and swap in the latest `main` |
| `backup.sh` | nightly cron at 02:00 |

Layout: `/opt/techmire/{src,releases,current,shared/{.env,storage},backups}`.
The `techmire` user needs passwordless sudo for `systemctl restart techmire-web techmire-worker` only.
