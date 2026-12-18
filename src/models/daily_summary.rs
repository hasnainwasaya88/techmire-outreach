use laravel::model::model;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::support::tenancy::TenantOwned;

/// The short end-of-day message about what one member did in the app, ready to paste into WhatsApp...
#[model]
pub struct DailySummary {
    pub id: u64,
    pub organization_id: u64,
    pub user_id: u64,
    pub date: Date,
    pub stats: serde_json::Value,
    pub seen_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TenantOwned for DailySummary {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}
