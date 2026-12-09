use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{AuditLog, AuditLogPolicy, User};
use crate::support::tenancy;

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AuditLogPolicy::view_any, ()).await?;

    let organization_id = tenancy::organization_id(&user)?;

    let logs = AuditLog::query()
        .filter(AuditLog::organization_id.eq(organization_id))
        .order_by(AuditLog::id.desc())
        .limit(200)
        .get()
        .await?;

    let user_ids: Vec<u64> = logs.iter().filter_map(|log| log.user_id).collect();
    let names: HashMap<u64, String> = User::find_many(user_ids)
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect();

    let entries: Vec<_> = logs
        .iter()
        .map(|log| {
            json!({
                "id": log.id,
                "action": log.action,
                "user": log.user_id.and_then(|id| names.get(&id)),
                "subject_type": log.subject_type,
                "subject_id": log.subject_id,
                "changes": log.changes,
                "ip": log.ip,
                "created_at": log.created_at,
            })
        })
        .collect();

    Ok(inertia::render("AuditLogs/Index", props! { entries }))
}
