# Architecture: milestone 1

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

## Schema in place for later P0 modules

`domains`, `mailboxes`, `contact_lists`, `contacts`, `suppressions`, `campaigns`, `sequence_steps`, `enrollments`, `conversations`, `messages`. All carry `organization_id`. Only `contacts` and `mailboxes` have models so far.

## Next milestones (P0)

- **Sending.** Laravel Rust has no raw SMTP transport, so this adds a `MailProvider` trait with an SMTP implementation on the `lettre` crate, per-mailbox daily limits and send windows, and a queued `SendStep` job driven by `enrollments.next_send_at`.
- **IMAP sync** with `async-imap`: a scheduled job per mailbox that threads replies into `conversations`/`messages` and stops sequences on reply.
- **Bounces and suppression.** DSN parsing, unsubscribe links (PECR), and a suppression check before every send.
- **Domains** with SPF/DKIM/DMARC checks, CSV contact import/export, the campaign builder, the unified inbox UI, and a dashboard with send/reply metrics.
