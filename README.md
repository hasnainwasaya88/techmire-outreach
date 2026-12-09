# Techmire Outreach

Internal cold-email platform for Techmire Solutions' outreach to UK schools, colleges and universities. It's built with [Laravel for Rust](https://laravel.com/rust) (beta, 0.x), MySQL/MariaDB, and Inertia + React + TypeScript + Tailwind.

This is **milestone 1** of the P0 build. It covers multi-tenant auth, roles and permissions, the audit log, the app shell, tenant-scoped contacts, and the schema for the remaining P0 modules. Sending (SMTP via `lettre`) and IMAP sync come in later milestones. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Requirements (Windows)

| Tool | Version | Install |
| --- | --- | --- |
| Rust | 1.99+ | `winget install Rustlang.Rustup`, then `rustup default stable` |
| C++ Build Tools | VS 2022 "Desktop development with C++" | `winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` |
| Node.js | 22.18+ or 24.11+ | <https://nodejs.org> |
| Laravel CLI | 0.5+ (`laravel --version` prints `Laravel CLI ...`) | `powershell -ExecutionPolicy Bypass -c "irm https://laravel.com/install.ps1 \| iex"` |
| MySQL 8 or MariaDB 10.4+ | XAMPP's MariaDB works | XAMPP / Laragon / `winget install Oracle.MySQL` |

If an old Composer `laravel` installer is also on your PATH, move `%USERPROFILE%\.laravel\bin` above it.

## Local setup

1. Start a database. On the main dev PC the app uses its own MariaDB on `127.0.0.1:3307`, which runs XAMPP's binaries against a data directory outside the repo (`..\mariadb-techmire`), so XAMPP's own databases are untouched:

   ```powershell
   .\scripts\start-db.ps1
   ```

   Laravel for Rust's `mariadb://` dialect uses `INSERT ... RETURNING`, which needs MariaDB 10.5+. XAMPP ships 10.4, so connect with the **`mysql://`** scheme, which works with 10.4. On MariaDB 10.5+ either scheme works; on MySQL 8 use `mysql://`.

   On MariaDB 10.4, also keep `SESSION_DRIVER=file` and `CACHE_STORE=memory` (the `.env.example` defaults). The framework's `database` session and cache stores upsert with MySQL 8.0.19+ syntax (`INSERT ... AS excluded ON DUPLICATE KEY UPDATE`), and 10.4 rejects it. Tests can't catch this because they use the in-memory session driver. Once the DB is MySQL 8.0.19+ you can switch both back to `database`.

   Create the database and a user. The test suite creates throwaway copies named `techmire_outreach_*`, so grant on that pattern:

   ```sql
   CREATE DATABASE techmire_outreach CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
   CREATE USER 'techmire'@'localhost' IDENTIFIED BY 'choose-a-password';
   GRANT ALL PRIVILEGES ON `techmire\_outreach%`.* TO 'techmire'@'localhost';
   FLUSH PRIVILEGES;
   ```

2. Configure the environment:

   ```powershell
   Copy-Item .env.example .env
   ```

   Set `DATABASE_URL=mysql://techmire:<password>@127.0.0.1:3307/techmire_outreach`. Then generate a key with `laravel key:generate`. `APP_CIPHER=AES-256-GCM` must be set *before* generating the key.

3. Install, migrate and seed:

   ```powershell
   npm install
   laravel migrate
   laravel db:seed      # optional: "Techmire Solutions" org + test@example.com / password
   ```

4. Run everything (web server, queue worker and Vite) with `laravel dev`, then open <http://127.0.0.1:8000>.

## Queue worker and scheduler

`laravel dev` already runs a queue worker. To run the pieces separately:

```powershell
laravel queue:work            # verification and password reset emails are queued
laravel schedule:work         # runs the scheduler every minute in the foreground
```

In production, run the compiled binary: `techmire-outreach queue:work` under a process supervisor, and `techmire-outreach schedule:run` every minute from cron or Windows Task Scheduler.

## Tests

```powershell
cargo test
```

Tests use the `DATABASE_URL` from `.env` (or `.env.testing`). Each test borrows its own copy of the database, so the DB user needs the wildcard grant above. Key suites:

- `tests/tenancy.rs` proves org A can't list, view, update or delete org B's records (404), and that role permissions are enforced (403).
- `tests/auth.rs` covers registration (org + workspace + org_admin), login, throttling, verification, password reset, logout and audit entries.
- `tests/mailboxes.rs` covers mailbox tenant isolation (every action on another org's mailbox is a 404), password encryption and never sending passwords to the browser, provider ceilings, SMTP auth-code classification, auto-pause with admin email on auth failure, eligibility and daily usage.
- `tests/domains.rs` covers domain tenant isolation, creation (scoping, linking mailboxes, audit), name validation, role checks and storing a DNS report.
- `tests/dns.rs` unit-tests the SPF/DKIM/DMARC/MX rules against fixture records, with no live DNS.

Other checks: `cargo clippy --all-targets`, `npm run types:check`, `npm run check`.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `APP_KEY`, `APP_CIPHER` | Encryption key and cipher (AES-256-GCM) for cookies and encrypted columns |
| `APP_URL` | Base URL used in verification and reset links |
| `DB_CONNECTION`, `DATABASE_URL` | `mariadb` or `mysql` connection |
| `SESSION_DRIVER`, `CACHE_STORE`, `QUEUE_CONNECTION` | `file`, `memory`, `database` (see the MariaDB 10.4 note above) |
| `MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | Transactional mail. `log` writes emails to the log in development |
| `BCRYPT_ROUNDS` | Password hashing cost |

## Compliance notes

The target is UK PECR and UK GDPR for B2B outreach to institutions. Every create, update and delete, and every login and logout, is written to `audit_logs`. There is no warm-up network. Suppression handling lands in a later milestone.
