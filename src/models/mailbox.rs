use laravel::auth::{Access, policy};
use laravel::crypt::Encrypted;
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Ability, Organization, User};
use crate::support::tenancy::{self, TenantOwned};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Google,
    Microsoft,
    Zoho,
    #[default]
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Security {
    /// Plain connection upgraded with STARTTLS (SMTP 587, IMAP 143).
    #[default]
    Starttls,
    /// TLS from the first byte (SMTPS 465, IMAPS 993).
    Ssl,
    /// No encryption, for local test servers only.
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MailboxStatus {
    /// Saved, but its connection hasn't been tested yet.
    #[default]
    Pending,
    Connected,
    Error,
    /// Stopped automatically after the provider rejected its credentials.
    Paused,
}

/// Connection settings and sending ceiling for a mail provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Preset {
    pub provider: Provider,
    pub label: &'static str,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
    pub smtp_security: Security,
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub imap_security: Security,
    /// The most a mailbox may send per day before the provider throttles or suspends it.
    pub daily_ceiling: i32,
    /// A safe starting volume for a cold-outreach mailbox.
    pub recommended_daily_limit: i32,
    pub help: &'static str,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Google, Provider::Microsoft, Provider::Zoho, Provider::Custom];

    pub fn preset(self) -> Preset {
        match self {
            Provider::Google => Preset {
                provider: self,
                label: "Google Workspace",
                smtp_host: "smtp.gmail.com",
                smtp_port: 587,
                smtp_security: Security::Starttls,
                imap_host: "imap.gmail.com",
                imap_port: 993,
                imap_security: Security::Ssl,
                daily_ceiling: 2000,
                recommended_daily_limit: 30,
                help: "Turn on 2-Step Verification, then create an app password at myaccount.google.com/apppasswords. IMAP must be enabled in Gmail settings.",
            },
            Provider::Microsoft => Preset {
                provider: self,
                label: "Microsoft 365",
                smtp_host: "smtp.office365.com",
                smtp_port: 587,
                smtp_security: Security::Starttls,
                imap_host: "outlook.office365.com",
                imap_port: 993,
                imap_security: Security::Ssl,
                daily_ceiling: 10000,
                recommended_daily_limit: 30,
                help: "An admin must enable Authenticated SMTP for this mailbox. Use an app password if MFA is on.",
            },
            Provider::Zoho => Preset {
                provider: self,
                label: "Zoho Mail",
                smtp_host: "smtp.zoho.eu",
                smtp_port: 587,
                smtp_security: Security::Starttls,
                imap_host: "imap.zoho.eu",
                imap_port: 993,
                imap_security: Security::Ssl,
                daily_ceiling: 500,
                recommended_daily_limit: 30,
                help: "UK/EU accounts use zoho.eu; accounts created on zoho.com use smtp.zoho.com and imap.zoho.com. Enable IMAP access and create an app-specific password.",
            },
            Provider::Custom => Preset {
                provider: self,
                label: "Custom SMTP / IMAP",
                smtp_host: "",
                smtp_port: 587,
                smtp_security: Security::Starttls,
                imap_host: "",
                imap_port: 993,
                imap_security: Security::Ssl,
                daily_ceiling: 2000,
                recommended_daily_limit: 30,
                help: "Use the SMTP and IMAP settings from your email host.",
            },
        }
    }
}

pub fn presets() -> Vec<Preset> {
    Provider::ALL.iter().map(|provider| provider.preset()).collect()
}

#[model(table = "mailboxes")]
pub struct Mailbox {
    pub id: u64,
    pub organization_id: u64,
    pub domain_id: Option<u64>,
    pub email: String,
    pub from_name: Option<String>,
    pub reply_to: Option<String>,
    pub signature: Option<String>,
    #[default]
    pub provider: Provider,
    #[default]
    pub auth_type: String,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i32>,
    #[default]
    pub smtp_security: Security,
    pub smtp_username: Option<String>,
    #[serde(skip)]
    pub smtp_password: Option<Encrypted<String>>,
    pub imap_host: Option<String>,
    pub imap_port: Option<i32>,
    #[default]
    pub imap_security: Security,
    pub imap_username: Option<String>,
    #[serde(skip)]
    pub imap_password: Option<Encrypted<String>>,
    #[default]
    pub daily_limit: i32,
    #[default]
    pub min_gap_seconds: i32,
    #[default]
    pub is_active: bool,
    #[default]
    pub status: MailboxStatus,
    pub last_error: Option<String>,
    pub last_checked_at: Option<Timestamp>,
    pub paused_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

impl Mailbox {
    pub fn in_organization(organization_id: u64) -> Condition {
        Mailbox::organization_id.eq(organization_id)
    }

    /// Mailboxes a campaign may send from.
    pub fn eligible() -> Condition {
        Mailbox::is_active.eq(true) & Mailbox::status.eq(MailboxStatus::Connected)
    }

    pub fn is_eligible(&self) -> bool {
        self.is_active && self.status == MailboxStatus::Connected
    }

    pub fn has_smtp_password(&self) -> bool {
        self.smtp_password.is_some()
    }

    pub fn has_imap_password(&self) -> bool {
        self.imap_password.is_some()
    }
}

impl TenantOwned for Mailbox {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct MailboxPolicy;

#[policy]
impl MailboxPolicy {
    pub fn view(user: &User, mailbox: &Mailbox) -> Access {
        tenancy::same_organization(user, mailbox)
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::MailboxConnect).await
    }

    pub async fn update(user: &User, mailbox: &Mailbox) -> laravel::Result<Access> {
        tenancy::access_to(user, mailbox, Ability::MailboxManage).await
    }

    /// Testing a connection or sending a test email.
    pub async fn connect(user: &User, mailbox: &Mailbox) -> laravel::Result<Access> {
        tenancy::access_to(user, mailbox, Ability::MailboxConnect).await
    }

    pub async fn delete(user: &User, mailbox: &Mailbox) -> laravel::Result<Access> {
        tenancy::access_to(user, mailbox, Ability::MailboxManage).await
    }
}

#[factory(Mailbox)]
pub struct MailboxFactory;

impl MailboxFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Mailbox> {
        create!(Mailbox {
            organization: Organization::factory(),
            email: fake.unique().email(),
            from_name: fake.name(),
            provider: Provider::Google,
            smtp_host: "smtp.gmail.com",
            smtp_port: 587,
            imap_host: "imap.gmail.com",
            imap_port: 993,
            imap_security: Security::Ssl,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EventLevel {
    Info,
    Error,
}

#[model(table = "mailbox_events")]
pub struct MailboxEvent {
    pub id: u64,
    pub organization_id: u64,
    pub mailbox_id: u64,
    pub kind: String,
    pub level: EventLevel,
    pub message: String,
    pub created_at: Timestamp,
}

#[model(table = "mailbox_usage")]
pub struct MailboxUsage {
    pub id: u64,
    pub organization_id: u64,
    pub mailbox_id: u64,
    pub date: Date,
    #[default]
    pub sent: i32,
    #[default]
    pub bounced: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
