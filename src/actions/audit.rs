use laravel::model::create;
use laravel::prelude::*;
use serde_json::Value;

use crate::models::{AuditLog, User};

/// One audited action: who did what to which record, from where...
pub struct Entry<'a> {
    pub action: &'a str,
    pub user: &'a User,
    pub subject: Option<(&'a str, u64)>,
    pub changes: Option<Value>,
}

impl<'a> Entry<'a> {
    pub fn new(action: &'a str, user: &'a User) -> Self {
        Self {
            action,
            user,
            subject: None,
            changes: None,
        }
    }

    pub fn on(mut self, subject_type: &'a str, subject_id: u64) -> Self {
        self.subject = Some((subject_type, subject_id));
        self
    }

    pub fn changes(mut self, changes: Value) -> Self {
        self.changes = Some(changes);
        self
    }
}

pub async fn record(request: &Request, entry: Entry<'_>) -> laravel::Result<AuditLog> {
    let (subject_type, subject_id) = match entry.subject {
        Some((kind, id)) => (Some(kind.to_owned()), Some(id)),
        None => (None, None),
    };

    create!(AuditLog {
        organization_id: entry.user.current_organization_id,
        user_id: entry.user.id,
        action: entry.action,
        subject_type,
        subject_id,
        changes: entry.changes,
        ip: request.ip().to_string(),
        user_agent: request.header("user-agent").map(str::to_owned),
        created_at: laravel::now(),
    })
    .await
}
