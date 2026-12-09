# Architecture

## Stack

- **Laravel for Rust 0.3** (beta) with Axum underneath. The app compiles to one binary that serves HTTP and also runs `migrate`, `queue:work` and `schedule:run`.
- **MySQL / MariaDB** via the `database-mysql` feature. The connection scheme (`mariadb://` or `mysql://`) selects the SQL dialect. Local dev runs MariaDB 10.4 (XAMPP binaries) on port 3307 with the `mysql://` dialect, because the `mariadb://` dialect emits `INSERT ... RETURNING`, which needs 10.5+. Sessions use the `file` driver and the cache uses `memory`, because the framework's `database` session/cache stores upsert with MySQL 8.0.19+ `AS excluded` syntax, which 10.4 rejects. Moving to MySQL 8 later lets both go back to `database`.
- **Inertia v3 + React 19 + TypeScript + Tailwind 4** with Vite Plus. Pages live in `resources/js/pages`.

## Tenancy

```
organizations 1-* workspaces             (one default workspace per org for now)
organizations 1-* organization_user *-1 users   (role per membership)
organizations 1-* role_permissions       (role -> ability grants, per org)
users.current_organization_id            (the org the user is working in)
```

- Every tenant-owned table has `organization_id` with a foreign key and `ON DELETE CASCADE`.
- `src/support/tenancy.rs` is the single place that decides tenancy:
  - `organization_id(user)` gives the current org, or a 403 when the user has none.
  - The `TenantOwned` trait, implemented by tenant models, is used by `same_organization(user, record)`. That function returns `Access::deny_as_not_found()` across orgs, so another org's IDs give a **404**, not a 403.
  - `allows(user, ability)`, `access(..)` and `access_to(user, record, ability)` look up the membership role and `role_permissions`.
- List queries are filtered with model scopes such as `Contact::in_organization(id)`.
- Policies (`ContactPolicy`, `AuditLogPolicy`) live beside their models and call the tenancy helpers. Handlers call `user.authorize(..)`, or the input struct authorizes with `#[validate(authorize(Policy::ability, route("contact")))]`, so cross-tenant requests are rejected before validation runs.

## Roles and permissions

Roles: `super_admin`, `org_admin`, `campaign_manager`, `sales_rep`, `analyst`.

Abilities: `mailbox.connect`, `mailbox.manage`, `domain.manage`, `contact.import`, `contact.export`, `contact.delete`, `campaign.create`, `campaign.launch`, `inbox.reply`, `suppression.manage`, `settings.manage`, `user.manage`, `audit.view`.

`onboarding::grant_default_permissions` seeds every org's `role_permissions` from `Ability::defaults_for(role)`:

| Role | Default abilities |
| --- | --- |
| super_admin | everything (bypasses the lookup) |
| org_admin | everything |
| campaign_manager | mailbox.*, domain.manage, contact.import/export, campaign.*, inbox.reply, suppression.manage |
| sales_rep | contact.import, inbox.reply |
| analyst | contact.export, audit.view |

Orgs can edit their grants later; the Settings screen comes in a later milestone. Shared Inertia props expose `auth.role` and `auth.abilities` so the UI can hide actions, but every handler still authorizes on the server.

## Authentication

This uses the built-in session guard with bcrypt, `Authenticatable` and `MustVerifyEmail`.

- **Registration** (`actions::onboarding::register`) runs in one transaction. It creates the user, the organization, the default workspace, the default permissions and an `org_admin` membership, then sets the user's current org. Finally it queues a verification email.
- **Login** is throttled to 5 failed attempts per minute per email+IP; a successful login clears the counter. "Remember me" uses a 400-day encrypted cookie.
- **Email verification** is required for every app route (`RequireVerifiedEmail`). Password resets use `Passwords<User>` (single-use, 60-minute tokens). Registration, reset and verification routes are throttled.
- **Sessions** are stored in the database, the session ID is regenerated on login and logout, and Inertia history encryption is on, so the back button can't show pages after logout.

## Audit log

`audit_logs(organization_id, user_id, action, subject_type, subject_id, changes JSON, ip, user_agent, created_at)`.

`actions::audit::record(&request, Entry::new("contact.updated", &user).on("contact", id).changes(json!(..)))` writes an entry. It's currently called for `auth.register`, `auth.login`, `auth.logout`, and contact create/update/delete. Every later module must call it from each create, update and delete. The **Audit log** page (`/audit-logs`) requires `audit.view` and shows only the current org.

## Secrets

`mailboxes.smtp_password` and `imap_password` are `Encrypted<String>` columns, encrypted with the app key using `APP_CIPHER=AES-256-GCM`. They're stored as text ciphertext, marked `#[serde(skip)]` so they can't reach a page or JSON response, and redacted in `Debug` output.

## Domains (milestone 2)

`src/support/dns.rs` splits the work in two: `lookup` queries TXT at the apex, `<selector>._domainkey` and `_dmarc`, plus MX, through `hickory-resolver` (system resolver config); `evaluate` is a pure function from that `Snapshot` to a `Report`, so every rule is unit-tested with fixtures and no network.

- **SPF:** exactly one `v=spf1` record; `+all` fails, `?all`/missing `all` warns, more than 10 DNS-lookup mechanisms warns.
- **DKIM:** TXT at the domain's configurable selector (default `google`); TXT strings are joined; an empty `p=` (revoked key) fails.
- **DMARC:** exactly one `v=DMARC1`; `p=quarantine`/`reject` pass, `p=none` warns.
- **MX:** at least one record, otherwise replies bounce.

Each record stores `pending|pass|warn|fail`, the raw record and a recommendation text. A domain is "ready to send" (`verified_at`) when nothing fails. Re-checks are manual (`POST /domains/{id}/checks`, throttled) and audited. Adding a domain links the organization's mailboxes on that domain; `daily_limit` caps sending across all of them (enforced by the sending milestone).

## Mailboxes (milestone 2)

- **Presets** (`Provider::preset`): Google Workspace (smtp.gmail.com:587 STARTTLS, imap.gmail.com:993 SSL, ceiling 2000/day), Microsoft 365 (smtp.office365.com / outlook.office365.com, 10000), Zoho EU (smtp/imap.zoho.eu, 500) and custom. A mailbox's `daily_limit` can't exceed its provider's ceiling; `min_gap_seconds` spaces sends.
- **`MailProvider` trait** (`src/support/mail_provider.rs`): `test_smtp`, `test_imap`, `send`. `SmtpImap` implements it with `lettre` (rustls/ring) and `async-imap` (login + `SELECT INBOX`, with SSL or STARTTLS). OAuth providers (Gmail API, Microsoft Graph) slot in as further implementations.
- **Errors are classified:** SMTP 530/534/535 and IMAP `NO`/`BAD` on LOGIN are auth failures. An auth failure (from Test connection or Send test email) sets the mailbox to `paused`, writes `auth_failure` and `paused` events, and emails the organization's admins (`MailboxPaused`). Network/TLS errors set `error` without pausing.
- **Eligibility for campaigns:** `is_active && status = connected` (`Mailbox::eligible()` condition). Changing hosts or passwords puts a mailbox back to `pending` until it's tested again.
- **History and usage:** `mailbox_events` (kind, level, message) is the per-mailbox error history; `mailbox_usage` holds one row per mailbox per day (`sent`, `bounced`), from which the page shows today, this month and the last 30 days.
- **Secrets:** passwords are only ever written, never read back to the browser. Pages get `has_smtp_password`/`has_imap_password`; a blank password field on edit keeps the saved one; audit entries never include them.

## Schema in place for later P0 modules

`contact_lists`, `suppressions`, `campaigns`, `sequence_steps`, `enrollments`, `conversations`, `messages`. All carry `organization_id`.

## Next milestones (P0)

- **Sending.** A queued `SendStep` job driven by `enrollments.next_send_at`, sending through `MailProvider` from eligible mailboxes within their daily limit, minimum gap and the domain's limit, and recording `mailbox_usage`.
- **IMAP sync** with `async-imap`: a scheduled job per mailbox that threads replies into `conversations`/`messages` and stops sequences on reply.
- **Bounces and suppression.** DSN parsing, unsubscribe links (PECR), and a suppression check before every send.
- **Contacts and campaigns:** CSV import/export, the campaign builder, the unified inbox UI, and a dashboard with send/reply metrics.
