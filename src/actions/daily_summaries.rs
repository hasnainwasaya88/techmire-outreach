use std::collections::BTreeMap;

use laravel::model::create;
use laravel::time::civil::{Date, Time};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{
    AuditLog, Campaign, DailySummary, Direction, InboxCategory, InboxMessage, Membership, Message, MessageStatus,
};

/// The team works from Karachi, so a "day" and the 9:30 PM send time follow Pakistan time...
pub const TIMEZONE: &str = "Asia/Karachi";

/// What one member did in the app on one day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    pub sent: u64,
    pub bounced: u64,
    pub replies: u64,
    pub interested: u64,
    pub actions: BTreeMap<String, u64>,
    pub first_at: Option<Timestamp>,
    pub last_at: Option<Timestamp>,
}

impl Activity {
    pub fn is_empty(&self) -> bool {
        self.sent == 0 && self.bounced == 0 && self.replies == 0 && self.first_at.is_none()
    }
}

/// Today's date in Pakistan.
pub fn today() -> laravel::Result<Date> {
    Ok(laravel::now().in_tz(TIMEZONE)?.date())
}

/// Saves today's summary for every member of every organization, once per member per day.
pub async fn send_all() -> laravel::Result<usize> {
    let date = today()?;
    let mut saved = 0;

    for membership in Membership::query().get().await? {
        let exists = DailySummary::query()
            .filter(
                DailySummary::organization_id.eq(membership.organization_id)
                    & DailySummary::user_id.eq(membership.user_id)
                    & DailySummary::date.eq(date),
            )
            .exists()
            .await?;
        if exists {
            continue;
        }

        let activity = collect(membership.organization_id, membership.user_id, date).await?;
        create!(DailySummary {
            organization_id: membership.organization_id,
            user_id: membership.user_id,
            date,
            stats: serde_json::to_value(&activity)?,
            seen_at: None::<Timestamp>,
        })
        .await?;
        saved += 1;
    }

    Ok(saved)
}

/// Counts a member's work on `date`: emails and replies on the campaigns they own, and what they did in the app.
pub async fn collect(organization_id: u64, user_id: u64, date: Date) -> laravel::Result<Activity> {
    let (start, end) = day_bounds(date)?;
    let mut activity = Activity::default();

    let campaign_ids: Vec<u64> = Campaign::query()
        .filter(Campaign::organization_id.eq(organization_id) & Campaign::owner_id.eq(user_id))
        .pluck(Campaign::id)
        .await?;

    if !campaign_ids.is_empty() {
        activity.sent = Message::query()
            .filter(
                Message::campaign_id.is_in(campaign_ids.clone())
                    & Message::direction.eq(Direction::Outbound)
                    & Message::sent_at.ge(start)
                    & Message::sent_at.lt(end),
            )
            .count()
            .await?;

        activity.bounced = Message::query()
            .filter(
                Message::campaign_id.is_in(campaign_ids.clone())
                    & Message::direction.eq(Direction::Outbound)
                    & Message::status.eq(MessageStatus::Bounced)
                    & Message::updated_at.ge(start)
                    & Message::updated_at.lt(end),
            )
            .count()
            .await?;

        let replies = InboxMessage::query()
            .filter(
                InboxMessage::campaign_id.is_in(campaign_ids)
                    & InboxMessage::direction.eq(Direction::Inbound)
                    & InboxMessage::received_at.ge(start)
                    & InboxMessage::received_at.lt(end),
            )
            .get()
            .await?;
        for reply in replies
            .iter()
            .filter(|reply| reply.category.is_some_and(InboxCategory::is_human))
        {
            activity.replies += 1;
            if reply.category == Some(InboxCategory::Interested) {
                activity.interested += 1;
            }
        }
    }

    let logs = AuditLog::query()
        .filter(
            AuditLog::organization_id.eq(organization_id)
                & AuditLog::user_id.eq(user_id)
                & AuditLog::created_at.ge(start)
                & AuditLog::created_at.lt(end),
        )
        .order_by(AuditLog::id.asc())
        .get()
        .await?;
    activity.first_at = logs.first().map(|log| log.created_at);
    activity.last_at = logs.last().map(|log| log.created_at);
    for log in &logs {
        if let Some(label) = action_label(&log.action) {
            *activity.actions.entry(label.to_owned()).or_default() += 1;
        }
    }

    Ok(activity)
}

/// The summary as a short WhatsApp message (`*bold*` works there).
pub fn message(name: &str, date: Date, activity: &Activity) -> String {
    let mut lines = vec![
        format!("*Daily summary: {name}*"),
        date.strftime("%a %-d %b %Y").to_string(),
        String::new(),
    ];

    if activity.is_empty() {
        lines.push("No work recorded in Techmire Outreach today.".to_owned());
        return lines.join("\n");
    }

    if activity.sent > 0 {
        lines.push(format!("📤 Emails sent: {}", activity.sent));
    }
    if activity.replies > 0 {
        let interested = match activity.interested {
            0 => String::new(),
            n => format!(" ({n} interested)"),
        };
        lines.push(format!("💬 Replies received: {}{interested}", activity.replies));
    }
    if activity.bounced > 0 {
        lines.push(format!("⚠️ Bounced: {}", activity.bounced));
    }
    for (label, count) in &activity.actions {
        lines.push(format!("✅ {label}: {count}"));
    }
    if let (Some(first), Some(last)) = (activity.first_at, activity.last_at) {
        let (first, last) = (clock(first), clock(last));
        lines.push(if first == last {
            format!("🕘 Active at {first}")
        } else {
            format!("🕘 Active {first} to {last}")
        });
    }

    lines.join("\n")
}

fn day_bounds(date: Date) -> laravel::Result<(Timestamp, Timestamp)> {
    let start = date.to_datetime(Time::midnight()).in_tz(TIMEZONE)?.timestamp();
    Ok((start, start + 24.hours()))
}

fn clock(at: Timestamp) -> String {
    at.in_tz(TIMEZONE)
        .map(|local| local.strftime("%-I:%M %p").to_string())
        .unwrap_or_default()
}

fn action_label(action: &str) -> Option<&'static str> {
    Some(match action {
        "auth.login" => "Logins",
        "campaign.created" => "Campaigns created",
        "campaign.updated" => "Campaign edits",
        "campaign.reviewed" => "Campaigns reviewed",
        "campaign.launched" | "campaign.launch_when_reviewed" => "Campaigns launched",
        "campaign.paused" | "campaign.stopped" => "Campaigns paused",
        "campaign.resumed" => "Campaigns resumed",
        "campaign.deleted" => "Campaigns deleted",
        "import.completed" => "Lead files imported",
        "list.created" => "Lists created",
        "list.contacts_added" => "Contacts added to lists",
        "contact.created" => "Contacts added",
        "contact.updated" => "Contacts edited",
        "contacts.verification_started" | "contacts.verification_imported" => "Email checks run",
        "inbox.replied" => "Replies sent",
        "inbox.reclassified" => "Replies sorted",
        "suppression.added" | "contact.opted_out" => "Added to do-not-contact",
        "mailbox.created"
        | "mailbox.updated"
        | "mailbox.activated"
        | "mailbox.deactivated"
        | "mailbox.connection_tested"
        | "mailbox.test_email_sent" => "Mailbox checks",
        "auth.logout" | "import.uploaded" | "import.mapped" => return None,
        _ => "Other actions",
    })
}
