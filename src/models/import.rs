use laravel::auth::{Access, policy};
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Ability, LawfulBasis, SubscriberType, User};
use crate::support::tenancy::{self, TenantOwned};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Duplicates {
    /// Leave contacts that already exist untouched.
    #[default]
    Skip,
    /// Fill in the mapped fields on contacts that already exist.
    Update,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    /// The file is stored and waiting for its columns to be mapped.
    #[default]
    Uploaded,
    /// Columns are mapped and every row validated; waiting for confirmation.
    Previewed,
    Completed,
}

#[model]
pub struct Import {
    pub id: u64,
    pub organization_id: u64,
    pub user_id: Option<u64>,
    pub contact_list_id: Option<u64>,
    pub file_name: String,
    #[serde(skip)]
    pub path: String,
    pub source: String,
    pub lawful_basis: LawfulBasis,
    pub subscriber_type: SubscriberType,
    #[default]
    pub duplicates: Duplicates,
    pub tags: Option<serde_json::Value>,
    pub headers: Option<serde_json::Value>,
    pub mapping: Option<serde_json::Value>,
    #[default]
    pub status: ImportStatus,
    #[default]
    pub total_rows: i32,
    #[default]
    pub valid_rows: i32,
    #[default]
    pub invalid_rows: i32,
    #[default]
    pub created_count: i32,
    #[default]
    pub updated_count: i32,
    #[default]
    pub skipped_count: i32,
    #[default]
    pub suppressed_count: i32,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for Import {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct ImportPolicy;

#[policy]
impl ImportPolicy {
    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::ContactImport).await
    }

    pub async fn update(user: &User, import: &Import) -> laravel::Result<Access> {
        tenancy::access_to(user, import, Ability::ContactImport).await
    }
}
