use laravel::auth::{Access, policy};
use laravel::model::model;
use laravel::time::Timestamp;

use crate::models::{Ability, User};
use crate::support::tenancy;

#[model]
pub struct AuditLog {
    pub id: u64,
    pub organization_id: Option<u64>,
    pub user_id: Option<u64>,
    pub action: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<u64>,
    pub changes: Option<serde_json::Value>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
}

pub struct AuditLogPolicy;

#[policy]
impl AuditLogPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::AuditView).await
    }
}
