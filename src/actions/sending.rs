//! The sending engine, run every minute by the scheduler.
//!
//! `plan` turns due enrollments into rendered messages (one per enrollment and step, guarded by
//! the idempotency key `enrollment:{id}:step:{n}`). `deliver` claims due messages under a row
//! lock on their mailbox, checks every limit and the contact again, then sends through SMTP.

use std::collections::BTreeMap;

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::str;
use laravel::time::{Timestamp, ToSpan};
use laravel::url;

use crate::actions::{campaigns, enrollments, inbox, mailboxes, suppression};
use crate::models::{
    Campaign, CampaignStatus, Contact, DelayUnit, Direction, Enrollment, EnrollmentStatus, EventLevel, Mailbox,
    MailboxStatus, Message, MessageStatus, Organization, SequenceStep, SuppressionKind, SuppressionReason,
};
use crate::support::mail_provider::{self, OutgoingEmail, ProviderError};
use crate::support::template;

/// Waits before each retry of a temporary (4xx) failure; after the last, the message fails.
const RETRY_DELAYS_MINUTES: [i64; 4] = [5, 20, 60, 240];
/// Failed sends from one mailbox within an hour that trip its circuit breaker.
const CIRCUIT_BREAKER_FAILURES: u64 = 5;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub planned: usize,
    pub held: usize,
    pub sent: usize,
    pub failed: usize,
}

pub async fn tick() -> laravel::Result<Summary> {
    let mut summary = plan().await?;
    deliver(&mut summary).await?;
    Ok(summary)
}

/// Renders the next step for every enrollment that is due.
pub async fn plan() -> laravel::Result<Summary> {
    let mut summary = Summary::default();
    let now = laravel::now().timestamp();

    let campaigns = Campaign::query()
        .filter(Campaign::status.eq(CampaignStatus::Active))
        .get()
        .await?;

    for mut campaign in campaigns {
        if campaign.ends_on.is_some_and(|ends| ends < laravel::time::today()) {
            campaigns::stop(&mut campaign).await?;
            update!(campaign {
                status: CampaignStatus::Completed
            })
            .await?;
            continue;
        }

        let steps = campaigns::steps(&campaign).await?;
        let mailboxes: Vec<Mailbox> = campaigns::mailboxes(&campaign).await?;
        let organization = Organization::find_or_fail(campaign.organization_id).await?;

        let due = Enrollment::query()
            .filter(
                Enrollment::campaign_id.eq(campaign.id)
                    & Enrollment::status.eq(EnrollmentStatus::Active)
                    & Enrollment::next_send_at.le(now),
            )
            .order_by(Enrollment::next_send_at.asc())
            .limit(500)
            .get()
            .await?;

        for mut enrollment in due {
            let position = enrollment.current_step + 1;
            let Some(step) = steps.iter().find(|step| step.position == position) else {
                enrollments::end(&mut enrollment, EnrollmentStatus::Completed, "Every step was sent.").await?;
                continue;
            };

            let Some(mailbox) = sticky_mailbox(&mut enrollment, &mailboxes).await? else {
                continue;
            };
            let Some(contact) = Contact::find(enrollment.contact_id).await? else {
                enrollments::end(&mut enrollment, EnrollmentStatus::Removed, "The contact was deleted.").await?;
                continue;
            };

            match create_message(&campaign, &organization, &enrollment, step, &mailbox, &contact).await? {
                Some(message) if message.status == MessageStatus::Held => summary.held += 1,
                Some(_) => summary.planned += 1,
                None => {}
            }

            update!(enrollment {
                current_step: position,
                next_send_at: None,
            })
            .await?;
        }
    }

    Ok(summary)
}

/// The mailbox this contact hears from, kept for the whole sequence so replies stay in one thread.
async fn sticky_mailbox(enrollment: &mut Enrollment, mailboxes: &[Mailbox]) -> laravel::Result<Option<Mailbox>> {
    if let Some(id) = enrollment.mailbox_id {
        return Ok(mailboxes.iter().find(|mailbox| mailbox.id == id).cloned());
    }

    let mut best: Option<(&Mailbox, u64)> = None;
    for mailbox in mailboxes.iter().filter(|mailbox| mailbox.is_eligible()) {
        let load = Enrollment::query()
            .filter(Enrollment::campaign_id.eq(enrollment.campaign_id) & Enrollment::mailbox_id.eq(mailbox.id))
            .count()
            .await?;
        if best.is_none_or(|(_, least)| load < least) {
            best = Some((mailbox, load));
        }
    }

    let Some((mailbox, _)) = best else { return Ok(None) };
    update!(enrollment {
        mailbox_id: Some(mailbox.id)
    })
    .await?;
    Ok(Some(mailbox.clone()))
}

pub fn values_for(contact: &Contact, mailbox: &Mailbox, organization: &Organization) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    let mut put = |name: &str, value: Option<&str>| {
        if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
            values.insert(name.to_owned(), value.to_owned());
        }
    };

    put("first_name", contact.first_name.as_deref());
    put("last_name", contact.last_name.as_deref());
    let full_name = [contact.first_name.as_deref(), contact.last_name.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    put("full_name", Some(&full_name));
    put("email", Some(&contact.email));
    put("company", contact.company.as_deref());
    put("job_title", contact.job_title.as_deref());
    put("phone", contact.phone.as_deref());
    put("website", contact.website.as_deref());
    put("industry", contact.industry.as_deref());
    put("city", contact.city.as_deref());
    put("country", contact.country.as_deref());

    let sender = mailbox
        .from_name
        .as_deref()
        .or(organization.sender_name.as_deref())
        .unwrap_or(&organization.name);
    put("sender_name", Some(sender));
    put("sender_first_name", sender.split_whitespace().next());
    put("sender_email", Some(&mailbox.email));

    if let Some(serde_json::Value::Object(fields)) = &contact.custom_fields {
        for (name, value) in fields {
            let text = match value {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Null => continue,
                other => other.to_string(),
            };
            values
                .entry(name.trim().to_lowercase().replace(' ', "_"))
                .or_insert(text);
        }
    }

    values
}

pub fn footer(organization: &Organization, mailbox: &Mailbox, unsubscribe_url: &str) -> String {
    let mut footer = String::new();
    if let Some(signature) = mailbox.signature.as_deref().filter(|text| !text.trim().is_empty()) {
        footer.push_str("\n\n");
        footer.push_str(signature.trim_end());
    }
    footer.push_str("\n\n--\nTechmire Solutions");
    if let Some(address) = organization
        .postal_address
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        footer.push_str(" · ");
        footer.push_str(address.trim());
    }
    footer.push_str("\nNot the right person, or rather not hear from us? Unsubscribe: ");
    footer.push_str(unsubscribe_url);
    footer
}

pub fn unsubscribe_url(token: &str) -> laravel::Result<String> {
    url::signed_route(crate::http::handlers::unsubscribe::show, token.to_owned())
}

fn domain_of(email: &str) -> &str {
    email.rsplit_once('@').map_or("localhost", |(_, domain)| domain)
}

/// Renders one step for one contact. Returns `None` if this step was already planned.
async fn create_message(
    campaign: &Campaign,
    organization: &Organization,
    enrollment: &Enrollment,
    step: &SequenceStep,
    mailbox: &Mailbox,
    contact: &Contact,
) -> laravel::Result<Option<Message>> {
    let values = values_for(contact, mailbox, organization);
    let threaded = step.reply_in_thread && enrollment.thread_message_id.is_some();

    let subject = if threaded {
        let original = enrollment.thread_subject.clone().unwrap_or_default();
        template::Rendered {
            text: if original.to_lowercase().starts_with("re:") {
                original
            } else {
                format!("Re: {original}")
            },
            missing: Vec::new(),
        }
    } else {
        template::render(&step.subject, &values)
    };
    let body = template::render(&step.body, &values);

    let mut missing = subject.missing.clone();
    missing.extend(
        body.missing
            .iter()
            .filter(|name| !subject.missing.contains(name))
            .cloned(),
    );

    let token = str::random(48);
    let text = format!(
        "{}{}",
        body.text.trim_end(),
        footer(organization, mailbox, &unsubscribe_url(&token)?)
    );
    let message_id = format!("{}@{}", str::uuid7(), domain_of(&mailbox.email));
    let (in_reply_to, references) = if threaded {
        (
            enrollment.thread_message_id.clone(),
            enrollment.thread_message_id.clone(),
        )
    } else {
        (None, None)
    };

    let (status, held_reason) = if missing.is_empty() {
        (MessageStatus::Scheduled, None)
    } else {
        (
            MessageStatus::Held,
            Some(format!(
                "No value or fallback for {}.",
                missing
                    .iter()
                    .map(|name| format!("{{{{{name}}}}}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        )
    };

    let created = create!(Message {
        organization_id: campaign.organization_id,
        enrollment_id: Some(enrollment.id),
        campaign_id: Some(campaign.id),
        contact_id: Some(contact.id),
        mailbox_id: Some(mailbox.id),
        step: Some(step.position),
        direction: Direction::Outbound,
        idempotency_key: Some(format!("enrollment:{}:step:{}", enrollment.id, step.position)),
        to_email: Some(contact.email.clone()),
        message_id: Some(message_id),
        in_reply_to,
        references_header: references,
        subject: Some(subject.text),
        body: Some(text),
        unsubscribe_token: Some(token),
        status,
        held_reason,
        due_at: enrollment.next_send_at,
    })
    .await;

    match created {
        Ok(message) => Ok(Some(message)),
        Err(error) if db::is_unique_violation(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

enum Claim {
    Send(Box<Prepared>),
    /// Not now (a limit, the window or a pause); try again next minute.
    Later,
    /// The contact or enrollment can no longer be emailed.
    Cancel(&'static str),
}

struct Prepared {
    message: Message,
    mailbox: Mailbox,
}

/// Sends every message that is due and allowed to go now.
pub async fn deliver(summary: &mut Summary) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    let due = Message::query()
        .filter(
            Message::direction.eq(Direction::Outbound)
                & ((Message::status.eq(MessageStatus::Scheduled) & Message::due_at.le(now))
                    | (Message::status.eq(MessageStatus::Retrying) & Message::next_attempt_at.le(now))),
        )
        .order_by(Message::due_at.asc())
        .limit(200)
        .get()
        .await?;

    for message in due {
        match claim(message.id).await? {
            Claim::Send(prepared) => {
                let Prepared { message, mailbox } = *prepared;
                if send(message, mailbox).await? {
                    summary.sent += 1;
                } else {
                    summary.failed += 1;
                }
            }
            Claim::Later => {}
            Claim::Cancel(reason) => {
                if let Some(mut message) = Message::find(message.id).await? {
                    update!(message {
                        status: MessageStatus::Cancelled,
                        last_error: Some(reason.to_owned()),
                    })
                    .await?;
                }
            }
        }
    }

    Ok(())
}

/// Locks the message's mailbox, rechecks everything, and reserves the send. Holding the
/// mailbox row lock while counting means two workers can't both take its last slot.
async fn claim(message_id: u64) -> laravel::Result<Claim> {
    let Some(mailbox_id) = Message::find(message_id).await?.and_then(|message| message.mailbox_id) else {
        return Ok(Claim::Cancel("No mailbox."));
    };

    db::transaction(async |_| {
        // The lock comes first: InnoDB takes the transaction's snapshot at its first plain read,
        // so everything counted below already sees the sends the previous lock holder committed.
        db::table("mailboxes")
            .filter(col("id").eq(mailbox_id))
            .lock_for_update()
            .value::<u64>("id")
            .await?;

        let Some(mut message) = Message::find(message_id).await? else {
            return Ok(Claim::Later);
        };
        if !matches!(message.status, MessageStatus::Scheduled | MessageStatus::Retrying) {
            return Ok(Claim::Later);
        }
        let Some(mailbox) = Mailbox::find(mailbox_id).await? else {
            return Ok(Claim::Cancel("The mailbox was removed."));
        };

        let organization = Organization::find_or_fail(message.organization_id).await?;
        if organization.sending_paused_at.is_some() || !mailbox.is_eligible() {
            return Ok(Claim::Later);
        }

        let Some(campaign) = Campaign::find(message.campaign_id.unwrap_or_default()).await? else {
            return Ok(Claim::Cancel("The campaign was deleted."));
        };
        match campaign.status {
            CampaignStatus::Active => {}
            CampaignStatus::Stopped | CampaignStatus::Completed => {
                return Ok(Claim::Cancel("The campaign ended."));
            }
            _ => return Ok(Claim::Later),
        }

        if let Some(enrollment) = Enrollment::find(message.enrollment_id.unwrap_or_default()).await? {
            match enrollment.status {
                EnrollmentStatus::Active => {}
                EnrollmentStatus::Paused => return Ok(Claim::Later),
                _ => return Ok(Claim::Cancel("The contact left the campaign.")),
            }
        }

        let Some(contact) = Contact::find(message.contact_id.unwrap_or_default()).await? else {
            return Ok(Claim::Cancel("The contact was deleted."));
        };
        if !suppression::can_contact(&contact).await? {
            return Ok(Claim::Cancel("The contact is suppressed or unsubscribed."));
        }
        if !contact.verification_allows(campaign.include_risky) {
            return Ok(Claim::Cancel("Email check is not valid."));
        }

        let now = laravel::now().timestamp();
        let window = campaigns::window(&campaign);
        if !window.is_open(now) {
            return Ok(Claim::Later);
        }

        let today = window.day_start(now);
        let reserved = |scope: db::Condition| {
            db::table("messages")
                .filter(
                    scope
                        & col("allocated_at").ge(today)
                        & col("status").is_in([MessageStatus::Sending, MessageStatus::Sent]),
                )
                .count()
        };
        if reserved(col("mailbox_id").eq(mailbox.id)).await? >= mailbox.daily_limit.max(0) as u64
            || reserved(col("campaign_id").eq(campaign.id)).await? >= campaign.daily_limit.max(0) as u64
            || reserved(col("organization_id").eq(organization.id)).await?
                >= organization.daily_send_limit.max(0) as u64
        {
            return Ok(Claim::Later);
        }

        let last: Option<Timestamp> = db::table("messages")
            .filter(col("mailbox_id").eq(mailbox.id) & col("allocated_at").is_not_null())
            .order_by(col("allocated_at").desc())
            .value("allocated_at")
            .await?;
        if let Some(last) = last {
            let gap = i64::from(mailbox.min_gap_seconds.max(0));
            // Up to a third more, varying per message, so sends don't land on a fixed beat.
            let jitter = (message.id as i64 * 7919) % (gap / 3 + 1);
            if now < last + (gap + jitter).seconds() {
                return Ok(Claim::Later);
            }
        }

        update!(message {
            status: MessageStatus::Sending,
            allocated_at: Some(now),
            send_at: Some(now),
        })
        .await?;

        Ok(Claim::Send(Box::new(Prepared { message, mailbox })))
    })
    .await
}

/// Sends a claimed message and records the outcome. Returns whether it was accepted.
async fn send(mut message: Message, mut mailbox: Mailbox) -> laravel::Result<bool> {
    let email = OutgoingEmail {
        to: message.to_email.clone().unwrap_or_default(),
        subject: message.subject.clone().unwrap_or_default(),
        text: message.body.clone().unwrap_or_default(),
        message_id: message.message_id.clone(),
        in_reply_to: message.in_reply_to.clone(),
        references: message.references_header.clone(),
        unsubscribe_url: match &message.unsubscribe_token {
            Some(token) => Some(unsubscribe_url(token)?),
            None => None,
        },
    };

    match mail_provider::send_from(&mailbox, &email).await {
        Ok(response) => {
            let now = laravel::now().timestamp();
            let conversation = inbox::conversation_for(
                message.organization_id,
                mailbox.id,
                message.contact_id.unwrap_or_default(),
                message.campaign_id,
                message.subject.as_deref().unwrap_or_default(),
            )
            .await?;
            update!(message {
                conversation_id: Some(conversation.id),
                status: MessageStatus::Sent,
                sent_at: Some(now),
                attempts: message.attempts + 1,
                smtp_response: Some(response),
                last_error: None,
            })
            .await?;
            mailboxes::record_sent(&mailbox).await?;
            advance(&message, now).await?;
            Ok(true)
        }
        Err(error) => {
            fail(&mut message, &mut mailbox, &error).await?;
            Ok(false)
        }
    }
}

/// After a send: remember the thread, and schedule the next step (or finish).
async fn advance(message: &Message, sent_at: Timestamp) -> laravel::Result<()> {
    let Some(mut enrollment) = Enrollment::find(message.enrollment_id.unwrap_or_default()).await? else {
        return Ok(());
    };
    if enrollment.thread_message_id.is_none() {
        update!(enrollment {
            thread_message_id: message.message_id.clone(),
            thread_subject: message.subject.clone(),
        })
        .await?;
    }
    if enrollment.status != EnrollmentStatus::Active {
        return Ok(());
    }

    let campaign = Campaign::find_or_fail(enrollment.campaign_id).await?;
    let next = SequenceStep::query()
        .filter(SequenceStep::campaign_id.eq(campaign.id) & SequenceStep::position.eq(enrollment.current_step + 1))
        .first()
        .await?;

    match next {
        Some(step) => {
            let window = campaigns::window(&campaign);
            let due = match step.delay_unit {
                DelayUnit::WorkingDays => window.add_working_days(sent_at, step.delay_amount),
                _ => sent_at + step.delay(),
            };
            let at = window.next_open(due);
            update!(enrollment { next_send_at: Some(at) }).await
        }
        None => enrollments::end(&mut enrollment, EnrollmentStatus::Completed, "Every step was sent.").await,
    }
}

async fn fail(message: &mut Message, mailbox: &mut Mailbox, error: &ProviderError) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let attempts = message.attempts + 1;
    let detail = match error.code {
        Some(code) => format!("{code} {}", error.message),
        None => error.message.clone(),
    };

    if error.is_auth() {
        // Not the message's fault: put it back and stop the mailbox until someone fixes it.
        update!(message {
            status: MessageStatus::Scheduled,
            allocated_at: None,
            last_error: Some(detail.clone()),
        })
        .await?;
        return mailboxes::pause_for_auth_failure(mailbox, &detail).await;
    }

    if error.is_temporary() && (attempts as usize) <= RETRY_DELAYS_MINUTES.len() {
        let wait = RETRY_DELAYS_MINUTES[attempts as usize - 1];
        update!(message {
            status: MessageStatus::Retrying,
            attempts,
            next_attempt_at: Some(now + wait.minutes()),
            last_error: Some(detail),
        })
        .await?;
    } else if error.code.is_some_and(|code| (500..600).contains(&code)) {
        update!(message {
            status: MessageStatus::Bounced,
            attempts,
            failed_at: Some(now),
            last_error: Some(detail.clone()),
        })
        .await?;
        if let Some(contact) = Contact::find(message.contact_id.unwrap_or_default()).await? {
            suppression::add(
                contact.organization_id,
                SuppressionKind::Email,
                &contact.email,
                SuppressionReason::Bounced,
                Some(format!("Hard bounce: {detail}")),
                None,
            )
            .await?;
        }
    } else {
        update!(message {
            status: MessageStatus::Failed,
            attempts,
            failed_at: Some(now),
            last_error: Some(detail),
        })
        .await?;
    }

    trip_circuit_breaker(mailbox).await
}

/// Pauses a mailbox that keeps failing, so a broken server or a block doesn't burn the list.
async fn trip_circuit_breaker(mailbox: &mut Mailbox) -> laravel::Result<()> {
    let since = laravel::now().timestamp() - 1.hours();
    let failures = Message::query()
        .filter(
            Message::mailbox_id.eq(mailbox.id)
                & Message::updated_at.ge(since)
                & Message::status.is_in([MessageStatus::Retrying, MessageStatus::Failed, MessageStatus::Bounced]),
        )
        .count()
        .await?;

    if failures >= CIRCUIT_BREAKER_FAILURES && mailbox.status != MailboxStatus::Paused {
        let reason = format!("Paused automatically: {failures} failed sends in the last hour.");
        update!(mailbox {
            status: MailboxStatus::Paused,
            last_error: Some(reason.clone()),
            paused_at: Some(laravel::now().timestamp()),
        })
        .await?;
        mailboxes::record_event(mailbox, "circuit_breaker", EventLevel::Error, &reason).await?;
    }
    Ok(())
}
