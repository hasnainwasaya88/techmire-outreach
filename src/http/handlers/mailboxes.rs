use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::actions::audit::{self, Entry};
use crate::models::{
    Domain, Mailbox, MailboxEvent, MailboxPolicy, MailboxStatus, MailboxUsage, Provider, Security, User, presets,
};
use crate::support::tenancy;

#[laravel::input]
#[validate(authorize(MailboxPolicy::create))]
pub struct NewMailbox {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(max_length(255))]
    from_name: Option<String>,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    reply_to: Option<String>,
    #[validate(max_length(5000))]
    signature: Option<String>,
    #[validate(required)]
    provider: Provider,
    #[validate(required, max_length(255))]
    smtp_host: String,
    #[validate(required, min_value(1), max_value(65535))]
    smtp_port: i32,
    #[validate(required)]
    smtp_security: Security,
    #[validate(max_length(255))]
    smtp_username: Option<String>,
    #[validate(required, max_length(1024))]
    smtp_password: String,
    #[validate(required, max_length(255))]
    imap_host: String,
    #[validate(required, min_value(1), max_value(65535))]
    imap_port: i32,
    #[validate(required)]
    imap_security: Security,
    #[validate(max_length(255))]
    imap_username: Option<String>,
    #[validate(max_length(1024))]
    imap_password: Option<String>,
    #[validate(required, min_value(1))]
    daily_limit: i32,
    #[validate(required, min_value(0), max_value(86400))]
    min_gap_seconds: i32,
}

#[laravel::input]
#[validate(authorize(MailboxPolicy::update, route("mailbox")))]
pub struct EditMailbox {
    #[validate(max_length(255))]
    from_name: Option<String>,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    reply_to: Option<String>,
    #[validate(max_length(5000))]
    signature: Option<String>,
    #[validate(required)]
    provider: Provider,
    #[validate(required, max_length(255))]
    smtp_host: String,
    #[validate(required, min_value(1), max_value(65535))]
    smtp_port: i32,
    #[validate(required)]
    smtp_security: Security,
    #[validate(max_length(255))]
    smtp_username: Option<String>,
    /// Left blank to keep the saved password.
    #[validate(max_length(1024))]
    smtp_password: Option<String>,
    #[validate(required, max_length(255))]
    imap_host: String,
    #[validate(required, min_value(1), max_value(65535))]
    imap_port: i32,
    #[validate(required)]
    imap_security: Security,
    #[validate(max_length(255))]
    imap_username: Option<String>,
    #[validate(max_length(1024))]
    imap_password: Option<String>,
    #[validate(required, min_value(1))]
    daily_limit: i32,
    #[validate(required, min_value(0), max_value(86400))]
    min_gap_seconds: i32,
}

fn blank_to_none(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Rejects a daily limit above what the provider allows a single mailbox.
fn check_daily_limit(provider: Provider, daily_limit: i32) -> laravel::Result<()> {
    let ceiling = provider.preset().daily_ceiling;

    if daily_limit > ceiling {
        invalid!(daily_limit => format!("{} allows at most {ceiling} emails a day per mailbox.", provider.preset().label));
    }

    Ok(())
}

/// The mailbox as the browser sees it: never its passwords, only whether they're set.
fn present(mailbox: &Mailbox) -> Value {
    let mut value = json!(mailbox);
    value["has_smtp_password"] = json!(mailbox.has_smtp_password());
    value["has_imap_password"] = json!(mailbox.has_imap_password());
    value["eligible"] = json!(mailbox.is_eligible());
    value
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let mailboxes = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id))
        .order_by(Mailbox::email.asc())
        .get()
        .await?;

    let ids: Vec<u64> = mailboxes.iter().map(|mailbox| mailbox.id).collect();
    let today = MailboxUsage::query()
        .filter(MailboxUsage::mailbox_id.is_in(ids) & MailboxUsage::date.eq(laravel::time::today()))
        .get()
        .await?;

    let mailboxes: Vec<Value> = mailboxes
        .iter()
        .map(|mailbox| {
            let mut value = present(mailbox);
            value["sent_today"] = json!(
                today
                    .iter()
                    .find(|usage| usage.mailbox_id == mailbox.id)
                    .map_or(0, |usage| usage.sent)
            );
            value
        })
        .collect();

    let can_create = user.can(MailboxPolicy::create, ()).await?;

    Ok(inertia::render(
        "Mailboxes/Index",
        props! { mailboxes, "canCreate" => can_create },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(MailboxPolicy::create, ()).await?;

    Ok(inertia::render("Mailboxes/Create", props! { "presets" => presets() }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewMailbox>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;
    check_daily_limit(form.provider, form.daily_limit)?;

    let domain = Domain::for_email(organization_id, &form.email).await?;

    let created = create!(Mailbox {
        organization_id,
        domain_id: domain.as_ref().map(|domain| domain.id),
        email: &form.email,
        from_name: blank_to_none(&form.from_name),
        reply_to: blank_to_none(&form.reply_to),
        signature: blank_to_none(&form.signature),
        provider: form.provider,
        smtp_host: form.smtp_host.trim(),
        smtp_port: form.smtp_port,
        smtp_security: form.smtp_security,
        smtp_username: blank_to_none(&form.smtp_username),
        smtp_password: form.smtp_password.clone(),
        imap_host: form.imap_host.trim(),
        imap_port: form.imap_port,
        imap_security: form.imap_security,
        imap_username: blank_to_none(&form.imap_username),
        // Most providers use one app password for both protocols.
        imap_password: blank_to_none(&form.imap_password).unwrap_or_else(|| form.smtp_password.clone()),
        daily_limit: form.daily_limit,
        min_gap_seconds: form.min_gap_seconds,
    })
    .await;

    let mailbox = match created {
        Ok(mailbox) => mailbox,
        Err(error) if db::is_unique_violation(&error) => invalid!(email => "This mailbox is already connected."),
        Err(error) => return Err(error),
    };

    audit::record(
        form.request(),
        Entry::new("mailbox.created", &user)
            .on("mailbox", mailbox.id)
            .changes(json!({
                "email": mailbox.email,
                "provider": mailbox.provider,
                "daily_limit": mailbox.daily_limit,
            })),
    )
    .await?;

    Ok(redirect!(show, &mailbox).with("status", "Mailbox saved. Test the connection to start using it."))
}

pub async fn show(Authenticated(user): Authenticated<User>, mailbox: Mailbox) -> laravel::Result<Page> {
    user.authorize(MailboxPolicy::view, &mailbox).await?;

    let events = MailboxEvent::query()
        .filter(MailboxEvent::mailbox_id.eq(mailbox.id))
        .order_by(MailboxEvent::id.desc())
        .limit(50)
        .get()
        .await?;

    let today = laravel::time::today();
    let since = today.checked_sub(laravel::time::Span::new().days(29)).unwrap_or(today);
    let usage = MailboxUsage::query()
        .filter(MailboxUsage::mailbox_id.eq(mailbox.id) & MailboxUsage::date.ge(since))
        .order_by(MailboxUsage::date.desc())
        .get()
        .await?;

    let month_start = today.first_of_month();
    let month_rows = MailboxUsage::query()
        .filter(MailboxUsage::mailbox_id.eq(mailbox.id) & MailboxUsage::date.ge(month_start))
        .get()
        .await?;
    let sent_this_month: i64 = month_rows.iter().map(|row| i64::from(row.sent)).sum();
    let sent_today = usage.iter().find(|row| row.date == today).map_or(0, |row| row.sent);

    let domain = match mailbox.domain_id {
        Some(id) => Domain::find(id).await?,
        None => None,
    };

    let can_manage = user.can(MailboxPolicy::update, &mailbox).await?;
    let can_connect = user.can(MailboxPolicy::connect, &mailbox).await?;

    Ok(inertia::render(
        "Mailboxes/Show",
        props! {
            "mailbox" => present(&mailbox),
            "preset" => mailbox.provider.preset(),
            domain,
            events,
            usage,
            "sentToday" => sent_today,
            "sentThisMonth" => sent_this_month,
            "canManage" => can_manage,
            "canConnect" => can_connect,
        },
    ))
}

pub async fn edit(Authenticated(user): Authenticated<User>, mailbox: Mailbox) -> laravel::Result<Page> {
    user.authorize(MailboxPolicy::update, &mailbox).await?;

    Ok(inertia::render(
        "Mailboxes/Edit",
        props! { "mailbox" => present(&mailbox), "presets" => presets() },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut mailbox: Mailbox,
    form: ValidRequest<EditMailbox>,
) -> laravel::Result<Redirect> {
    check_daily_limit(form.provider, form.daily_limit)?;

    let before = json!({
        "provider": mailbox.provider,
        "smtp_host": mailbox.smtp_host,
        "imap_host": mailbox.imap_host,
        "daily_limit": mailbox.daily_limit,
        "min_gap_seconds": mailbox.min_gap_seconds,
    });

    let smtp_password = blank_to_none(&form.smtp_password);
    let imap_password = blank_to_none(&form.imap_password);
    let credentials_changed = smtp_password.is_some()
        || imap_password.is_some()
        || mailbox.smtp_host.as_deref() != Some(form.smtp_host.as_str())
        || mailbox.imap_host.as_deref() != Some(form.imap_host.as_str());

    update!(mailbox {
        from_name: blank_to_none(&form.from_name),
        reply_to: blank_to_none(&form.reply_to),
        signature: blank_to_none(&form.signature),
        provider: form.provider,
        smtp_host: form.smtp_host.trim(),
        smtp_port: form.smtp_port,
        smtp_security: form.smtp_security,
        smtp_username: blank_to_none(&form.smtp_username),
        imap_host: form.imap_host.trim(),
        imap_port: form.imap_port,
        imap_security: form.imap_security,
        imap_username: blank_to_none(&form.imap_username),
        daily_limit: form.daily_limit,
        min_gap_seconds: form.min_gap_seconds,
    })
    .await?;

    if let Some(password) = smtp_password {
        update!(mailbox {
            smtp_password: password
        })
        .await?;
    }
    if let Some(password) = imap_password {
        update!(mailbox {
            imap_password: password
        })
        .await?;
    }

    // New settings must prove themselves before campaigns use them again.
    if credentials_changed && mailbox.status != MailboxStatus::Pending {
        update!(mailbox {
            status: MailboxStatus::Pending
        })
        .await?;
    }

    audit::record(
        form.request(),
        Entry::new("mailbox.updated", &user)
            .on("mailbox", mailbox.id)
            .changes(json!({
                "before": before,
                "after": {
                    "provider": mailbox.provider,
                    "smtp_host": mailbox.smtp_host,
                    "imap_host": mailbox.imap_host,
                    "daily_limit": mailbox.daily_limit,
                    "min_gap_seconds": mailbox.min_gap_seconds,
                },
                "password_changed": credentials_changed,
            })),
    )
    .await?;

    Ok(redirect!(show, &mailbox).with("status", "Mailbox updated."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mailbox: Mailbox,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(MailboxPolicy::delete, &mailbox).await?;

    let id = mailbox.id;
    let email = mailbox.email.clone();

    mailbox.delete().await?;

    audit::record(
        &request,
        Entry::new("mailbox.deleted", &user)
            .on("mailbox", id)
            .changes(json!({ "email": email })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Mailbox removed."))
}
