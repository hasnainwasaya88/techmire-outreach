use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Ability, Organization, User};
use crate::support::tenancy::{self, TenantOwned};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ContactStatus {
    #[default]
    Active,
    Unsubscribed,
    Bounced,
    DoNotContact,
}

impl ContactStatus {
    pub const ALL: [ContactStatus; 4] = [
        ContactStatus::Active,
        ContactStatus::Unsubscribed,
        ContactStatus::Bounced,
        ContactStatus::DoNotContact,
    ];
}

/// The UK GDPR / PECR basis for emailing the contact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LawfulBasis {
    #[default]
    LegitimateInterest,
    Consent,
}

/// PECR treats corporate subscribers (staff at a school's own domain) differently from
/// individual subscribers, who need consent for marketing email.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubscriberType {
    #[default]
    Corporate,
    Individual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    #[default]
    Unverified,
    Valid,
    Risky,
    Invalid,
}

impl VerificationStatus {
    pub const ALL: [VerificationStatus; 4] = [
        VerificationStatus::Unverified,
        VerificationStatus::Valid,
        VerificationStatus::Risky,
        VerificationStatus::Invalid,
    ];
}

#[model]
pub struct Contact {
    pub id: u64,
    pub organization_id: u64,
    pub email: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub company: Option<String>,
    pub job_title: Option<String>,
    pub phone: Option<String>,
    pub website: Option<String>,
    pub industry: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub source: Option<String>,
    #[default]
    pub lawful_basis: LawfulBasis,
    #[default]
    pub subscriber_type: SubscriberType,
    #[default]
    pub status: ContactStatus,
    #[default]
    pub verification_status: VerificationStatus,
    pub verification_reason: Option<String>,
    pub verified_at: Option<Timestamp>,
    pub custom_fields: Option<serde_json::Value>,
    pub import_id: Option<u64>,
    pub last_activity_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to_many]
    pub tags: BelongsToMany<Tag>,
    #[belongs_to_many]
    pub lists: BelongsToMany<ContactList>,
}

impl Contact {
    pub fn in_organization(organization_id: u64) -> Condition {
        Contact::organization_id.eq(organization_id)
    }

    /// Contacts a campaign may email, before the suppression list is consulted.
    pub fn sendable() -> Condition {
        Contact::status.eq(ContactStatus::Active) & Contact::verification_status.ne(VerificationStatus::Invalid)
    }

    /// Whether the email check allows a campaign to email this address: valid only, or risky
    /// (catch-all) too when the campaign says so. Unverified and invalid never.
    pub fn verification_allows(&self, include_risky: bool) -> bool {
        match self.verification_status {
            VerificationStatus::Valid => true,
            VerificationStatus::Risky => include_risky,
            VerificationStatus::Unverified | VerificationStatus::Invalid => false,
        }
    }

    pub fn domain(&self) -> &str {
        self.email.rsplit_once('@').map_or("", |(_, domain)| domain)
    }
}

impl TenantOwned for Contact {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct ContactPolicy;

#[policy]
impl ContactPolicy {
    pub fn view(user: &User, contact: &Contact) -> Access {
        tenancy::same_organization(user, contact)
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::ContactImport).await
    }

    pub async fn export(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::ContactExport).await
    }

    pub async fn update(user: &User, contact: &Contact) -> laravel::Result<Access> {
        tenancy::access_to(user, contact, Ability::ContactImport).await
    }

    /// Downloading everything held about one person (a subject access request).
    pub async fn export_data(user: &User, contact: &Contact) -> laravel::Result<Access> {
        tenancy::access_to(user, contact, Ability::ContactExport).await
    }

    pub async fn delete(user: &User, contact: &Contact) -> laravel::Result<Access> {
        tenancy::access_to(user, contact, Ability::ContactDelete).await
    }
}

#[factory(Contact)]
pub struct ContactFactory;

impl ContactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Contact> {
        create!(Contact {
            organization: Organization::factory(),
            email: fake.unique().email(),
            first_name: fake.first_name(),
            last_name: fake.last_name(),
            company: fake.company(),
        })
    }
}

#[model]
pub struct Tag {
    pub id: u64,
    pub organization_id: u64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for Tag {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

#[model(table = "contact_lists")]
pub struct ContactList {
    pub id: u64,
    pub organization_id: u64,
    pub name: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub contacts: BelongsToMany<Contact>,
}

impl ContactList {
    pub fn in_organization(organization_id: u64) -> Condition {
        ContactList::organization_id.eq(organization_id)
    }
}

impl TenantOwned for ContactList {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct ContactListPolicy;

#[policy]
impl ContactListPolicy {
    pub fn view(user: &User, list: &ContactList) -> Access {
        tenancy::same_organization(user, list)
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::ContactImport).await
    }

    pub async fn update(user: &User, list: &ContactList) -> laravel::Result<Access> {
        tenancy::access_to(user, list, Ability::ContactImport).await
    }

    pub async fn delete(user: &User, list: &ContactList) -> laravel::Result<Access> {
        tenancy::access_to(user, list, Ability::ContactDelete).await
    }
}

#[model(table = "contact_activities")]
pub struct ContactActivity {
    pub id: u64,
    pub organization_id: u64,
    pub contact_id: u64,
    pub user_id: Option<u64>,
    pub kind: String,
    pub description: String,
    pub meta: Option<serde_json::Value>,
    pub created_at: Timestamp,
}
