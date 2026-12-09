use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Ability, Direction, MessageStatus, User};
use crate::support::tenancy::{self, TenantOwned};

/// What an incoming email is, decided by the classifier and changeable by a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InboxCategory {
    /// A person wrote back.
    #[default]
    Reply,
    Interested,
    NotInterested,
    /// Out of office and other automatic answers: the sequence carries on.
    AutoReply,
    /// Asked to be removed: suppressed and every sequence stopped.
    Unsubscribe,
    /// A permanent delivery failure (5.x.x): suppressed and stopped.
    Bounce,
    /// A temporary delivery failure (4.x.x): nothing changes.
    SoftBounce,
}

impl InboxCategory {
    pub const ALL: [InboxCategory; 7] = [
        InboxCategory::Reply,
        InboxCategory::Interested,
        InboxCategory::NotInterested,
        InboxCategory::AutoReply,
        InboxCategory::Unsubscribe,
        InboxCategory::Bounce,
        InboxCategory::SoftBounce,
    ];

    /// A person answered, so their sequences stop.
    pub fn is_human(self) -> bool {
        matches!(
            self,
            InboxCategory::Reply | InboxCategory::Interested | InboxCategory::NotInterested
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            InboxCategory::Reply => "reply",
            InboxCategory::Interested => "interested",
            InboxCategory::NotInterested => "not interested",
            InboxCategory::AutoReply => "auto-reply",
            InboxCategory::Unsubscribe => "unsubscribe",
            InboxCategory::Bounce => "bounce",
            InboxCategory::SoftBounce => "soft bounce",
        }
    }
}

/// One thread with one contact through one mailbox: every send and every reply.
#[model]
pub struct Conversation {
    pub id: u64,
    pub organization_id: u64,
    pub mailbox_id: Option<u64>,
    pub contact_id: Option<u64>,
    pub campaign_id: Option<u64>,
    pub subject: Option<String>,
    #[default]
    pub status: String,
    pub category: Option<InboxCategory>,
    #[default]
    pub is_unread: bool,
    pub last_message_at: Option<Timestamp>,
    pub last_inbound_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Conversation {
    pub fn in_organization(organization_id: u64) -> Condition {
        Conversation::organization_id.eq(organization_id)
    }

    /// Conversations that belong in the inbox: someone wrote to us.
    pub fn with_replies() -> Condition {
        Conversation::last_inbound_at.is_not_null()
    }
}

impl TenantOwned for Conversation {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct ConversationPolicy;

#[policy]
impl ConversationPolicy {
    pub fn view(user: &User, conversation: &Conversation) -> Access {
        tenancy::same_organization(user, conversation)
    }

    /// Replying, and changing what a message was classified as.
    pub async fn reply(user: &User, conversation: &Conversation) -> laravel::Result<Access> {
        tenancy::access_to(user, conversation, Ability::InboxReply).await
    }
}

/// A row of `messages` seen from the inbox: the campaign engine's `Message` holds the
/// sending fields, this one the fields a reader needs.
#[model(table = "messages")]
pub struct InboxMessage {
    pub id: u64,
    pub organization_id: u64,
    pub conversation_id: Option<u64>,
    pub enrollment_id: Option<u64>,
    pub campaign_id: Option<u64>,
    pub contact_id: Option<u64>,
    pub mailbox_id: Option<u64>,
    pub sent_by: Option<u64>,
    pub direction: Direction,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references_header: Option<String>,
    pub from_email: Option<String>,
    pub from_name: Option<String>,
    pub to_email: Option<String>,
    pub subject: Option<String>,
    pub body: Option<String>,
    pub category: Option<InboxCategory>,
    #[default]
    pub status: MessageStatus,
    pub imap_uid: Option<u64>,
    pub received_at: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl InboxMessage {
    pub fn in_organization(organization_id: u64) -> Condition {
        InboxMessage::organization_id.eq(organization_id)
    }
}

impl TenantOwned for InboxMessage {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct InboxMessagePolicy;

#[policy]
impl InboxMessagePolicy {
    /// Changing what an incoming email was classified as.
    pub async fn update(user: &User, message: &InboxMessage) -> laravel::Result<Access> {
        tenancy::access_to(user, message, Ability::InboxReply).await
    }
}

/// The IMAP position of a mailbox: which messages the inbox has already read.
#[model(table = "mailboxes")]
pub struct MailboxSync {
    pub id: u64,
    pub organization_id: u64,
    pub email: String,
    pub imap_uid_validity: Option<u64>,
    pub last_imap_uid: Option<u64>,
    pub last_synced_at: Option<Timestamp>,
    pub sync_started_at: Option<Timestamp>,
    pub sync_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
