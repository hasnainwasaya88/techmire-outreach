use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Ability, Organization, User};
use crate::support::dns;
use crate::support::tenancy::{self, TenantOwned};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    #[default]
    Pending,
    Pass,
    Warn,
    Fail,
}

impl From<dns::Status> for RecordStatus {
    fn from(status: dns::Status) -> Self {
        match status {
            dns::Status::Pass => RecordStatus::Pass,
            dns::Status::Warn => RecordStatus::Warn,
            dns::Status::Fail => RecordStatus::Fail,
        }
    }
}

#[model]
pub struct Domain {
    pub id: u64,
    pub organization_id: u64,
    pub name: String,
    #[default]
    pub dkim_selector: String,
    #[default]
    pub daily_limit: i32,
    #[default]
    pub spf_status: RecordStatus,
    #[default]
    pub dkim_status: RecordStatus,
    #[default]
    pub dmarc_status: RecordStatus,
    #[default]
    pub mx_status: RecordStatus,
    pub spf_record: Option<String>,
    pub dkim_record: Option<String>,
    pub dmarc_record: Option<String>,
    pub mx_records: Option<serde_json::Value>,
    pub recommendations: Option<serde_json::Value>,
    pub checked_at: Option<Timestamp>,
    pub verified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

impl Domain {
    pub fn in_organization(organization_id: u64) -> Condition {
        Domain::organization_id.eq(organization_id)
    }

    /// The domain part of an email address, lowercased.
    pub fn of_email(email: &str) -> Option<String> {
        email
            .rsplit_once('@')
            .map(|(_, domain)| domain.trim().to_ascii_lowercase())
            .filter(|domain| !domain.is_empty())
    }

    pub async fn for_email(organization_id: u64, email: &str) -> laravel::Result<Option<Domain>> {
        let Some(name) = Self::of_email(email) else {
            return Ok(None);
        };

        Domain::query()
            .filter(Domain::in_organization(organization_id) & Domain::name.eq(name))
            .first()
            .await
    }
}

impl TenantOwned for Domain {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct DomainPolicy;

#[policy]
impl DomainPolicy {
    pub fn view(user: &User, domain: &Domain) -> Access {
        tenancy::same_organization(user, domain)
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::DomainManage).await
    }

    pub async fn update(user: &User, domain: &Domain) -> laravel::Result<Access> {
        tenancy::access_to(user, domain, Ability::DomainManage).await
    }

    pub async fn delete(user: &User, domain: &Domain) -> laravel::Result<Access> {
        tenancy::access_to(user, domain, Ability::DomainManage).await
    }
}

#[factory(Domain)]
pub struct DomainFactory;

impl DomainFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Domain> {
        create!(Domain {
            organization: Organization::factory(),
            name: format!("{}.example", fake.unique().slug()),
        })
    }
}
