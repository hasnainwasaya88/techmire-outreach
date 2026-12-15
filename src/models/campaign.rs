use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::{BelongsToMany, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::models::{Ability, ContactList, Mailbox, Role, User};
use crate::support::tenancy::{self, TenantOwned};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TemplateCategory {
    #[default]
    FirstEmail,
    FollowUp,
    /// Saved answers to paste into inbox replies.
    Reply,
}

#[model]
pub struct Template {
    pub id: u64,
    pub organization_id: u64,
    pub name: String,
    pub subject: String,
    pub body: String,
    #[default]
    pub category: TemplateCategory,
    /// Guidance for whoever uses the template, never sent.
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for Template {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CampaignStatus {
    #[default]
    Draft,
    Active,
    Paused,
    Stopped,
    Completed,
}

#[model]
pub struct Campaign {
    pub id: u64,
    pub organization_id: u64,
    pub workspace_id: Option<u64>,
    pub created_by: Option<u64>,
    pub name: String,
    pub description: Option<String>,
    pub objective: Option<String>,
    #[default]
    pub status: CampaignStatus,
    #[default]
    pub timezone: String,
    /// ISO weekday numbers (1 = Monday), comma separated.
    #[default]
    pub working_days: String,
    #[default]
    pub window_start: String,
    #[default]
    pub window_end: String,
    pub starts_on: Option<civil::Date>,
    pub ends_on: Option<civil::Date>,
    #[default]
    pub daily_limit: i32,
    #[default]
    pub stop_on_reply: bool,
    pub schedule: Option<serde_json::Value>,
    pub paused_reason: Option<String>,
    pub paused_at: Option<Timestamp>,
    pub stopped_at: Option<Timestamp>,
    pub launched_at: Option<Timestamp>,
    /// The intern who runs the campaign and checks it before launch.
    pub owner_id: Option<u64>,
    pub reviewed_by: Option<u64>,
    pub reviewed_at: Option<Timestamp>,
    /// Set by an admin: marking it reviewed launches it, if every other check passes.
    #[default]
    pub launch_when_reviewed: bool,
    /// An admin's choice to also email risky (catch-all) addresses. Off: valid addresses only.
    #[default]
    pub include_risky: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub mailboxes: BelongsToMany<Mailbox>,
    #[belongs_to_many]
    pub lists: BelongsToMany<ContactList>,
}

impl Campaign {
    pub fn in_organization(organization_id: u64) -> Condition {
        Campaign::organization_id.eq(organization_id)
    }

    pub fn days(&self) -> Vec<i8> {
        self.working_days
            .split(',')
            .filter_map(|day| day.trim().parse().ok())
            .filter(|day| (1..=7).contains(day))
            .collect()
    }

    pub fn is_editable(&self) -> bool {
        matches!(self.status, CampaignStatus::Draft | CampaignStatus::Paused)
    }
}

impl TenantOwned for Campaign {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct CampaignPolicy;

#[policy]
impl CampaignPolicy {
    pub fn view(user: &User, campaign: &Campaign) -> Access {
        tenancy::same_organization(user, campaign)
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::CampaignCreate).await
    }

    pub async fn update(user: &User, campaign: &Campaign) -> laravel::Result<Access> {
        tenancy::access_to(user, campaign, Ability::CampaignCreate).await
    }

    /// Launching, pausing, resuming and stopping.
    pub async fn launch(user: &User, campaign: &Campaign) -> laravel::Result<Access> {
        tenancy::access_to(user, campaign, Ability::CampaignLaunch).await
    }

    pub async fn delete(user: &User, campaign: &Campaign) -> laravel::Result<Access> {
        tenancy::access_to(user, campaign, Ability::CampaignCreate).await
    }

    /// The quality check before launch: the campaign's owner, or an organisation admin.
    pub async fn review(user: &User, campaign: &Campaign) -> laravel::Result<Access> {
        let access = tenancy::access_to(user, campaign, Ability::CampaignLaunch).await?;
        if !access.allowed() {
            return Ok(access);
        }
        let is_owner = campaign.owner_id == Some(user.id);
        let is_admin = matches!(tenancy::role(user).await?, Some(Role::OrgAdmin | Role::SuperAdmin));
        Ok(if is_owner || is_admin {
            Access::allow()
        } else {
            Access::deny("Only the campaign's owner or an admin can review it.")
        })
    }
}

pub struct TemplatePolicy;

#[policy]
impl TemplatePolicy {
    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::CampaignCreate).await
    }

    pub async fn update(user: &User, template: &Template) -> laravel::Result<Access> {
        tenancy::access_to(user, template, Ability::CampaignCreate).await
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DelayUnit {
    Hours,
    #[default]
    Days,
    /// Days the campaign sends on (its working days), skipping the rest.
    WorkingDays,
}

#[model]
pub struct SequenceStep {
    pub id: u64,
    pub organization_id: u64,
    pub campaign_id: u64,
    pub position: i32,
    #[default]
    pub delay_days: i32,
    #[default]
    pub delay_amount: i32,
    #[default]
    pub delay_unit: DelayUnit,
    #[default]
    pub reply_in_thread: bool,
    pub subject: String,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl SequenceStep {
    pub fn delay(&self) -> laravel::time::Span {
        use laravel::time::ToSpan;

        let amount = i64::from(self.delay_amount.max(0));
        match self.delay_unit {
            DelayUnit::Hours => amount.hours(),
            // Timestamps only take fixed units, so a day is 24 hours.
            DelayUnit::Days | DelayUnit::WorkingDays => (amount * 24).hours(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EnrollmentStatus {
    #[default]
    Active,
    Paused,
    Completed,
    Replied,
    Unsubscribed,
    Bounced,
    Removed,
    Stopped,
}

impl EnrollmentStatus {
    /// Enrollments that still hold the contact: one per contact across all campaigns.
    pub const OPEN: [EnrollmentStatus; 2] = [EnrollmentStatus::Active, EnrollmentStatus::Paused];
}

#[model]
pub struct Enrollment {
    pub id: u64,
    pub organization_id: u64,
    pub campaign_id: u64,
    pub contact_id: u64,
    pub mailbox_id: Option<u64>,
    /// The position of the next step to send (0 before the first email).
    #[default]
    pub current_step: i32,
    #[default]
    pub status: EnrollmentStatus,
    pub next_send_at: Option<Timestamp>,
    pub thread_message_id: Option<String>,
    pub thread_subject: Option<String>,
    pub ended_reason: Option<String>,
    pub paused_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for Enrollment {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    /// Rendered and waiting for a mailbox and a send slot.
    #[default]
    Scheduled,
    /// A variable had no value and no fallback: a person must look at it.
    Held,
    /// A mailbox and send time are reserved.
    Queued,
    Sending,
    /// The receiving server accepted it.
    Sent,
    /// A temporary (4xx) failure; tried again at `next_attempt_at`.
    Retrying,
    /// A permanent failure, or retries ran out (the dead-letter list).
    Failed,
    Bounced,
    Cancelled,
    /// A reply received from the contact.
    Received,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Outbound,
    Inbound,
}

#[model]
pub struct Message {
    pub id: u64,
    pub organization_id: u64,
    pub conversation_id: Option<u64>,
    pub enrollment_id: Option<u64>,
    pub campaign_id: Option<u64>,
    pub contact_id: Option<u64>,
    pub mailbox_id: Option<u64>,
    pub step: Option<i32>,
    pub direction: Direction,
    pub idempotency_key: Option<String>,
    pub to_email: Option<String>,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references_header: Option<String>,
    pub subject: Option<String>,
    pub body: Option<String>,
    #[serde(skip)]
    pub unsubscribe_token: Option<String>,
    #[default]
    pub status: MessageStatus,
    pub held_reason: Option<String>,
    pub due_at: Option<Timestamp>,
    pub send_at: Option<Timestamp>,
    pub allocated_at: Option<Timestamp>,
    #[default]
    pub attempts: i32,
    pub next_attempt_at: Option<Timestamp>,
    pub last_error: Option<String>,
    pub smtp_response: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub failed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for Message {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}
