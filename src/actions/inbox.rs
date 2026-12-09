//! The reply inbox: reading new mail from each mailbox, matching it to the outreach it
//! answers, deciding what it is, and acting on it.

use laravel::db::{col, values};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use mail_parser::MessageParser;
use serde_json::json;

use crate::actions::{contacts, enrollments, mailboxes, suppression};
use crate::models::{
    Contact, Conversation, Direction, EnrollmentStatus, EventLevel, InboxCategory, InboxMessage, Mailbox,
    MailboxStatus, MailboxSync, MessageStatus, SuppressionKind, SuppressionReason,
};
use crate::support::mail_provider::inbox::{self as imap, Cursor};

/// Emails read from one mailbox per sync; the rest wait for the next run.
const BATCH: usize = 200;
/// How far back the first sync of a mailbox looks.
const FIRST_SYNC_DAYS: i64 = 30;
/// A sync that started longer ago than this is assumed to have crashed.
const SYNC_LOCK_MINUTES: i64 = 10;

/// An email as read from the server, before it is matched to anything.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Incoming {
    pub message_id: Option<String>,
    pub from_email: Option<String>,
    pub from_name: Option<String>,
    pub subject: Option<String>,
    pub body: String,
    pub sent_at: Option<i64>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub category: InboxCategory,
    /// For a bounce: the address that couldn't be delivered to.
    pub failed_recipient: Option<String>,
    /// For a bounce: the Message-IDs quoted from the email that bounced.
    pub bounced_ids: Vec<String>,
}

impl Incoming {
    /// Every Message-ID this email points back to, most specific first.
    pub fn thread_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.in_reply_to.iter().cloned().collect();
        ids.extend(self.references.iter().rev().cloned());
        ids.extend(self.bounced_ids.iter().cloned());
        ids.dedup();
        ids
    }
}

pub fn read(raw: &[u8]) -> Option<Incoming> {
    let message = MessageParser::default().parse(raw)?;
    let header = |name: &str| {
        message
            .headers()
            .get(name)
            .map(|header| String::from_utf8_lossy(header.raw_value()).trim().to_owned())
    };

    let from = message.from().and_then(|list| list.first());
    let from_email = from
        .and_then(|from| from.address())
        .map(|email| email.trim().to_lowercase());
    let subject = message.subject().map(|subject| subject.trim().to_owned());
    let body = message
        .body_text(0)
        .map(|text| text.replace("\r\n", "\n").trim().to_owned())
        .unwrap_or_default();
    let raw_text = String::from_utf8_lossy(raw);

    let is_report = message.content_type().is_some_and(|ct| {
        ct.ctype().eq_ignore_ascii_case("multipart") && ct.subtype().is_some_and(|s| s.eq_ignore_ascii_case("report"))
    });
    let category = classify(
        from_email.as_deref(),
        subject.as_deref().unwrap_or(""),
        &body,
        &raw_text,
        is_report,
        &header,
    );

    let own_id = message.message_id().map(normalize_id);
    let (failed_recipient, bounced_ids) = if matches!(category, InboxCategory::Bounce | InboxCategory::SoftBounce) {
        let recipient = header("X-Failed-Recipients")
            .and_then(|value| value.split(',').next().map(str::to_owned))
            .or_else(|| field_value(&raw_text, "Final-Recipient"))
            .or_else(|| field_value(&raw_text, "Original-Recipient"))
            .map(|value| {
                value
                    .rsplit(';')
                    .next()
                    .unwrap_or(&value)
                    .trim()
                    .trim_matches(['<', '>'])
                    .to_lowercase()
            })
            .filter(|email| email.contains('@'));
        let ids = quoted_message_ids(&raw_text)
            .into_iter()
            .filter(|id| Some(id) != own_id.as_ref())
            .collect();
        (recipient, ids)
    } else {
        (None, Vec::new())
    };

    Some(Incoming {
        message_id: own_id,
        from_email,
        from_name: from
            .and_then(|from| from.name())
            .map(|name| name.trim().to_owned())
            .filter(|n| !n.is_empty()),
        subject,
        body,
        sent_at: message.date().map(|date| date.to_timestamp()),
        in_reply_to: message.in_reply_to().and_then(|ids| ids.last()).map(normalize_id),
        references: message
            .references()
            .map(|ids| ids.iter().map(normalize_id).collect())
            .unwrap_or_default(),
        category,
        failed_recipient,
        bounced_ids,
    })
}

pub fn normalize_id(id: &str) -> String {
    id.trim().trim_matches(['<', '>']).trim().to_owned()
}

fn classify(
    from: Option<&str>,
    subject: &str,
    body: &str,
    raw: &str,
    is_report: bool,
    header: &dyn Fn(&str) -> Option<String>,
) -> InboxCategory {
    let subject = subject.to_lowercase();
    let local = from.and_then(|from| from.split('@').next()).unwrap_or("");

    let from_daemon = ["mailer-daemon", "postmaster", "mail-daemon"].contains(&local);
    let bounce_subject = [
        "undeliverable",
        "delivery status notification",
        "undelivered mail",
        "mail delivery failed",
        "returned mail",
        "delivery failure",
        "failure notice",
        "message not delivered",
    ]
    .iter()
    .any(|phrase| subject.contains(phrase));

    if is_report || from_daemon || (bounce_subject && local.contains("daemon")) {
        let lower = raw.to_lowercase();
        let permanent = lower.contains("status: 5.") || lower.contains("action: failed");
        let temporary = lower.contains("status: 4.") || lower.contains("action: delayed") || subject.contains("delay");
        return if temporary && !permanent {
            InboxCategory::SoftBounce
        } else {
            InboxCategory::Bounce
        };
    }

    let auto_submitted = header("Auto-Submitted").is_some_and(|value| !value.eq_ignore_ascii_case("no"));
    let auto_header = header("X-Autoreply").is_some()
        || header("X-Autorespond").is_some()
        || header("Precedence").is_some_and(|value| value.eq_ignore_ascii_case("auto_reply"));
    let auto_subject = [
        "out of office",
        "out of the office",
        "automatic reply",
        "auto-reply",
        "autoreply",
        "auto reply",
        "away from the office",
        "annual leave",
        "on leave",
    ]
    .iter()
    .any(|phrase| subject.contains(phrase));
    if auto_submitted || auto_header || auto_subject {
        return InboxCategory::AutoReply;
    }

    let fresh = fresh_text(body).to_lowercase();
    let unsubscribe = [
        "unsubscribe",
        "remove me",
        "remove us",
        "remove my email",
        "remove our email",
        "take me off",
        "take us off",
        "stop emailing",
        "stop sending",
        "do not contact",
        "don't contact",
        "do not email",
        "don't email",
        "opt out",
        "opt-out",
    ]
    .iter()
    .any(|phrase| fresh.contains(phrase));
    if unsubscribe {
        return InboxCategory::Unsubscribe;
    }

    InboxCategory::Reply
}

/// The part of a reply the person wrote, without the quoted email below it.
pub fn fresh_text(body: &str) -> &str {
    let lines: Vec<&str> = body.lines().collect();
    let mut offset = 0;

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let next = lines.get(index + 1).map_or("", |next| next.trim());
        let wrote = trimmed.ends_with("wrote:")
            || (trimmed.starts_with("On ") && next.ends_with("wrote:") && !trimmed.ends_with("wrote:"));
        let header_block = trimmed.starts_with("From:")
            && (next.starts_with("Sent:") || next.starts_with("Date:") || next.starts_with("To:"));
        let separator = trimmed.starts_with("-----Original Message")
            || trimmed.starts_with("________________________________")
            || trimmed.starts_with('>');

        if wrote || header_block || separator {
            return body[..offset].trim_end();
        }
        offset += line.len() + 1;
        offset = offset.min(body.len());
    }

    body.trim_end()
}

/// The value of the first `Name: value` line anywhere in the text (delivery reports).
fn field_value(raw: &str, name: &str) -> Option<String> {
    let prefix = format!("{}:", name.to_lowercase());
    raw.lines()
        .find(|line| line.to_lowercase().starts_with(&prefix))
        .map(|line| line[prefix.len()..].trim().to_owned())
}

fn quoted_message_ids(raw: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for line in raw.lines() {
        let lower = line.to_lowercase();
        if lower.starts_with("message-id:") || lower.starts_with("references:") || lower.starts_with("in-reply-to:") {
            for part in line.split(['<', '>']).skip(1).step_by(2) {
                let id = normalize_id(part);
                if id.contains('@') && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids
}

pub enum Ingested {
    Stored(Box<InboxMessage>),
    /// Already in the inbox (seen in an earlier sync).
    Duplicate,
    /// Not about our outreach: neither a reply to something we sent nor from a contact.
    Ignored,
}

/// Matches an email to the conversation it belongs to, stores it and acts on it.
pub async fn ingest(mailbox: &Mailbox, uid: Option<u32>, raw: &[u8]) -> laravel::Result<Ingested> {
    let Some(incoming) = read(raw) else {
        return Ok(Ingested::Ignored);
    };
    let organization_id = mailbox.organization_id;

    if incoming.from_email.as_deref() == Some(mailbox.email.to_lowercase().as_str()) {
        return Ok(Ingested::Ignored);
    }

    let message_id = incoming
        .message_id
        .clone()
        .unwrap_or_else(|| format!("imap-{}-{}@inbox.local", mailbox.id, uid.unwrap_or(0)));
    let seen = InboxMessage::query()
        .filter(
            InboxMessage::in_organization(organization_id)
                & InboxMessage::mailbox_id.eq(mailbox.id)
                & InboxMessage::direction.eq(Direction::Inbound)
                & InboxMessage::message_id.eq(message_id.as_str()),
        )
        .exists()
        .await?;
    if seen {
        return Ok(Ingested::Duplicate);
    }

    let thread_ids = incoming.thread_ids();
    let original = if thread_ids.is_empty() {
        None
    } else {
        InboxMessage::query()
            .filter(
                InboxMessage::in_organization(organization_id)
                    & InboxMessage::direction.eq(Direction::Outbound)
                    & InboxMessage::message_id.is_in(thread_ids),
            )
            .order_by(InboxMessage::id.desc())
            .first()
            .await?
    };

    let is_bounce = matches!(incoming.category, InboxCategory::Bounce | InboxCategory::SoftBounce);
    let contact_email = if is_bounce {
        incoming.failed_recipient.clone()
    } else {
        incoming.from_email.clone()
    };
    let contact = match original.as_ref().and_then(|original| original.contact_id) {
        Some(id) => Contact::find(id).await?,
        None => match &contact_email {
            Some(email) => {
                Contact::query()
                    .filter(Contact::in_organization(organization_id) & Contact::email.eq(email.as_str()))
                    .first()
                    .await?
            }
            None => None,
        },
    };
    let Some(contact) = contact else {
        return Ok(Ingested::Ignored);
    };
    // A bounce we can't tie to anything we sent may be about mail sent from Gmail itself.
    if is_bounce && original.is_none() && incoming.failed_recipient.is_none() {
        return Ok(Ingested::Ignored);
    }

    let campaign_id = original.as_ref().and_then(|original| original.campaign_id);
    let conversation = match original.as_ref().and_then(|original| original.conversation_id) {
        Some(id) => match Conversation::find(id).await? {
            Some(conversation) => conversation,
            None => {
                conversation_for(
                    organization_id,
                    mailbox.id,
                    contact.id,
                    campaign_id,
                    subject_of(&incoming),
                )
                .await?
            }
        },
        None => {
            conversation_for(
                organization_id,
                mailbox.id,
                contact.id,
                campaign_id,
                subject_of(&incoming),
            )
            .await?
        }
    };

    // Sends made before the inbox existed have no conversation yet.
    InboxMessage::query()
        .filter(
            InboxMessage::in_organization(organization_id)
                & InboxMessage::contact_id.eq(contact.id)
                & InboxMessage::mailbox_id.eq(mailbox.id)
                & InboxMessage::conversation_id.is_null(),
        )
        .update()
        .conversation_id(Some(conversation.id))
        .await?;

    let now = laravel::now().timestamp();
    let sent_at = incoming
        .sent_at
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .filter(|sent| *sent <= now)
        .unwrap_or(now);

    let stored = create!(InboxMessage {
        organization_id,
        conversation_id: Some(conversation.id),
        enrollment_id: original.as_ref().and_then(|original| original.enrollment_id),
        campaign_id,
        contact_id: Some(contact.id),
        mailbox_id: Some(mailbox.id),
        direction: Direction::Inbound,
        message_id: Some(message_id),
        in_reply_to: incoming.in_reply_to.clone(),
        references_header: Some(incoming.references.join(" ")).filter(|refs| !refs.is_empty()),
        from_email: incoming.from_email.clone(),
        from_name: incoming.from_name.clone(),
        to_email: Some(mailbox.email.clone()),
        subject: incoming.subject.clone(),
        body: Some(incoming.body.clone()),
        category: Some(incoming.category),
        status: MessageStatus::Received,
        imap_uid: uid.map(u64::from),
        received_at: Some(now),
        sent_at: Some(sent_at),
    })
    .await?;

    let mut conversation = conversation;
    let category = match conversation.category {
        // An out-of-office doesn't hide that the person already answered.
        Some(existing) if incoming.category == InboxCategory::AutoReply && existing != InboxCategory::AutoReply => {
            Some(existing)
        }
        _ => Some(incoming.category),
    };
    update!(conversation {
        category,
        is_unread: true,
        campaign_id: conversation.campaign_id.or(campaign_id),
        last_message_at: Some(sent_at.max(conversation.last_message_at.unwrap_or(sent_at))),
        last_inbound_at: Some(sent_at),
        status: "open".to_owned(),
    })
    .await?;

    if let Some(original) = original.as_ref().filter(|_| incoming.category == InboxCategory::Bounce) {
        laravel::db::table("messages")
            .filter(col("id").eq(original.id))
            .update(values! { status: MessageStatus::Bounced, updated_at: now })
            .await?;
    }

    act_on(&contact, incoming.category, &stored, None).await?;

    Ok(Ingested::Stored(Box::new(stored)))
}

fn subject_of(incoming: &Incoming) -> &str {
    incoming.subject.as_deref().unwrap_or("")
}

/// The one conversation per contact and mailbox, created on first use.
pub async fn conversation_for(
    organization_id: u64,
    mailbox_id: u64,
    contact_id: u64,
    campaign_id: Option<u64>,
    subject: &str,
) -> laravel::Result<Conversation> {
    let existing = Conversation::query()
        .filter(
            Conversation::in_organization(organization_id)
                & Conversation::mailbox_id.eq(mailbox_id)
                & Conversation::contact_id.eq(contact_id),
        )
        .order_by(Conversation::id.asc())
        .first()
        .await?;
    if let Some(conversation) = existing {
        return Ok(conversation);
    }

    let subject = strip_reply_prefix(subject);
    create!(Conversation {
        organization_id,
        mailbox_id: Some(mailbox_id),
        contact_id: Some(contact_id),
        campaign_id,
        subject: Some(subject.to_owned()).filter(|subject| !subject.is_empty()),
        last_message_at: Some(laravel::now().timestamp()),
    })
    .await
}

pub fn strip_reply_prefix(subject: &str) -> &str {
    let mut subject = subject.trim();
    loop {
        let lower = subject.to_lowercase();
        let Some(prefix) = ["re:", "fw:", "fwd:", "aw:"]
            .iter()
            .find(|prefix| lower.starts_with(**prefix))
        else {
            return subject;
        };
        subject = subject[prefix.len()..].trim_start();
    }
}

/// What a category means for the contact: sequences stop on any human answer, and an
/// unsubscribe or hard bounce also suppresses the address.
pub async fn act_on(
    contact: &Contact,
    category: InboxCategory,
    message: &InboxMessage,
    user_id: Option<u64>,
) -> laravel::Result<()> {
    let meta = Some(json!({ "message_id": message.id, "conversation_id": message.conversation_id }));

    match category {
        InboxCategory::Reply | InboxCategory::Interested | InboxCategory::NotInterested => {
            enrollments::stop_for_contact(contact.id, EnrollmentStatus::Replied, "The contact replied.").await?;
            let description = match category {
                InboxCategory::Interested => "Replied: interested.",
                InboxCategory::NotInterested => "Replied: not interested.",
                _ => "Replied.",
            };
            contacts::log_activity(contact, user_id, "replied", description.to_owned(), meta).await?;
        }
        InboxCategory::Unsubscribe => {
            suppression::add(
                contact.organization_id,
                SuppressionKind::Email,
                &contact.email.to_lowercase(),
                SuppressionReason::Unsubscribed,
                Some("Asked to be removed in a reply.".to_owned()),
                user_id,
            )
            .await?;
            enrollments::stop_for_contact(contact.id, EnrollmentStatus::Unsubscribed, "Asked to be removed.").await?;
            contacts::log_activity(
                contact,
                user_id,
                "unsubscribed",
                "Asked to be removed in a reply.".to_owned(),
                meta,
            )
            .await?;
        }
        InboxCategory::Bounce => {
            suppression::add(
                contact.organization_id,
                SuppressionKind::Email,
                &contact.email.to_lowercase(),
                SuppressionReason::Bounced,
                Some("Hard bounce.".to_owned()),
                user_id,
            )
            .await?;
            enrollments::stop_for_contact(contact.id, EnrollmentStatus::Bounced, "The address bounced.").await?;
            contacts::log_activity(
                contact,
                user_id,
                "bounced",
                "An email to this address bounced.".to_owned(),
                meta,
            )
            .await?;
        }
        InboxCategory::AutoReply | InboxCategory::SoftBounce => {}
    }

    Ok(())
}

#[derive(Debug, Default, PartialEq)]
pub struct SyncReport {
    pub stored: usize,
    pub ignored: usize,
    pub skipped: bool,
    pub error: Option<String>,
}

/// Reads a mailbox's new mail. Only one sync of a mailbox runs at a time, across processes.
pub async fn sync_mailbox(mailbox: &Mailbox) -> laravel::Result<SyncReport> {
    let now = laravel::now().timestamp();
    let stale = laravel::now().minus(SYNC_LOCK_MINUTES.minutes()).timestamp();
    let claimed = MailboxSync::query()
        .filter(
            MailboxSync::id.eq(mailbox.id)
                & (MailboxSync::sync_started_at.is_null() | MailboxSync::sync_started_at.lt(stale)),
        )
        .update()
        .sync_started_at(Some(now))
        .await?;
    if claimed == 0 {
        return Ok(SyncReport {
            skipped: true,
            ..SyncReport::default()
        });
    }

    let result = run_sync(mailbox).await;

    let mut state = MailboxSync::find_or_fail(mailbox.id).await?;
    match &result {
        Ok(report) => {
            update!(state {
                sync_started_at: None,
                last_synced_at: Some(laravel::now().timestamp()),
                sync_error: report.error.clone(),
            })
            .await?;
        }
        Err(error) => {
            update!(state {
                sync_started_at: None,
                sync_error: Some(error.to_string()),
            })
            .await?;
        }
    }

    result
}

async fn run_sync(mailbox: &Mailbox) -> laravel::Result<SyncReport> {
    let state = MailboxSync::find_or_fail(mailbox.id).await?;
    let since = laravel::now()
        .minus(FIRST_SYNC_DAYS.days())
        .format("%d-%b-%Y")
        .to_string();
    let cursor = Cursor {
        uid_validity: state.imap_uid_validity.and_then(|value| u32::try_from(value).ok()),
        last_uid: state.last_imap_uid.and_then(|value| u32::try_from(value).ok()),
        since,
    };

    let fetched = match imap::fetch_from(mailbox, &cursor, BATCH).await {
        Ok(fetched) => fetched,
        Err(error) => {
            let had_error = state.sync_error.is_some();
            if !had_error {
                mailboxes::record_event(
                    mailbox,
                    "inbox_sync",
                    EventLevel::Error,
                    format!("Reading replies failed: {error}"),
                )
                .await?;
            }
            return Ok(SyncReport {
                error: Some(error.to_string()),
                ..SyncReport::default()
            });
        }
    };

    let mut report = SyncReport::default();
    let mut state = state;
    let validity_changed = cursor.uid_validity != Some(fetched.uid_validity);
    if validity_changed {
        update!(state {
            imap_uid_validity: Some(u64::from(fetched.uid_validity)),
            last_imap_uid: None,
        })
        .await?;
    }

    for message in &fetched.messages {
        match ingest(mailbox, Some(message.uid), &message.raw).await? {
            Ingested::Stored(_) => report.stored += 1,
            Ingested::Duplicate | Ingested::Ignored => report.ignored += 1,
        }
        update!(state {
            last_imap_uid: Some(u64::from(message.uid)),
        })
        .await?;
    }

    if let Some(last) = fetched.last_uid {
        update!(state {
            last_imap_uid: Some(u64::from(last)),
        })
        .await?;
    }

    if report.stored > 0 {
        mailboxes::record_event(
            mailbox,
            "inbox_sync",
            EventLevel::Info,
            format!(
                "{} new repl{} in the inbox.",
                report.stored,
                if report.stored == 1 { "y" } else { "ies" }
            ),
        )
        .await?;
    }

    Ok(report)
}

/// Mailboxes the inbox reads: connected, with an IMAP password.
async fn readable(organization_id: Option<u64>) -> laravel::Result<Vec<Mailbox>> {
    let mut condition = Mailbox::status.eq(MailboxStatus::Connected);
    if let Some(organization_id) = organization_id {
        condition &= Mailbox::in_organization(organization_id);
    }

    Ok(Mailbox::query()
        .filter(condition)
        .order_by(Mailbox::id.asc())
        .get()
        .await?
        .into_iter()
        .filter(|mailbox| mailbox.has_imap_password())
        .collect())
}

/// Syncs every readable mailbox, of one organization or of all.
pub async fn sync_all(organization_id: Option<u64>) -> laravel::Result<SyncReport> {
    let mut total = SyncReport::default();
    for mailbox in readable(organization_id).await? {
        let report = sync_mailbox(&mailbox).await?;
        total.stored += report.stored;
        total.ignored += report.ignored;
        if let Some(error) = report.error {
            total.error = Some(format!("{}: {error}", mailbox.email));
        }
    }
    Ok(total)
}
