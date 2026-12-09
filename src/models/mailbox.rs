use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

use crate::support::tenancy::TenantOwned;

#[model]
pub struct Mailbox {
    pub id: u64,
    pub organization_id: u64,
    pub domain_id: Option<u64>,
    pub email: String,
    pub from_name: Option<String>,
    #[default]
    pub provider: String,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i32>,
    pub smtp_username: Option<String>,
    #[serde(skip)]
    pub smtp_password: Option<Encrypted<String>>,
    pub imap_host: Option<String>,
    pub imap_port: Option<i32>,
    pub imap_username: Option<String>,
    #[serde(skip)]
    pub imap_password: Option<Encrypted<String>>,
    #[default]
    pub daily_limit: i32,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for Mailbox {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}
