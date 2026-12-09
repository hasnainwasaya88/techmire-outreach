use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Ability, User};
use crate::support::tenancy::{self, TenantOwned};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionKind {
    #[default]
    Email,
    /// Every address at the domain, for a school that asked not to be contacted.
    Domain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionReason {
    Unsubscribed,
    Bounced,
    Complaint,
    #[default]
    DoNotContact,
    Manual,
    /// Left behind when a person's data is erased, so they're never emailed again.
    DataDeletion,
}

impl SuppressionReason {
    pub const ALL: [SuppressionReason; 6] = [
        SuppressionReason::Unsubscribed,
        SuppressionReason::Bounced,
        SuppressionReason::Complaint,
        SuppressionReason::DoNotContact,
        SuppressionReason::Manual,
        SuppressionReason::DataDeletion,
    ];
}

#[model]
pub struct Suppression {
    pub id: u64,
    pub organization_id: u64,
    pub value: String,
    #[default]
    pub kind: SuppressionKind,
    pub reason: SuppressionReason,
    pub note: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Suppression {
    pub fn in_organization(organization_id: u64) -> Condition {
        Suppression::organization_id.eq(organization_id)
    }
}

impl TenantOwned for Suppression {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct SuppressionPolicy;

#[policy]
impl SuppressionPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::SuppressionManage).await
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::SuppressionManage).await
    }

    pub async fn delete(user: &User, suppression: &Suppression) -> laravel::Result<Access> {
        tenancy::access_to(user, suppression, Ability::SuppressionManage).await
    }
}
