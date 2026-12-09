use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::suppression;
use crate::models::{Suppression, SuppressionKind, SuppressionPolicy, SuppressionReason, User};
use crate::support::tenancy;

#[laravel::query]
#[derive(Serialize)]
pub struct SuppressionFilters {
    #[default]
    #[validate(max_length(255))]
    q: String,
    kind: Option<SuppressionKind>,
    reason: Option<SuppressionReason>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
}

#[laravel::input]
#[validate(authorize(SuppressionPolicy::create))]
pub struct NewSuppression {
    /// An email address, or a domain (`school.org.uk` or `@school.org.uk`) to block all of it.
    #[validate(required, max_length(255))]
    value: String,
    reason: Option<SuppressionReason>,
    #[validate(max_length(255))]
    note: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<SuppressionFilters>,
) -> laravel::Result<Page> {
    user.authorize(SuppressionPolicy::view_any, ()).await?;
    let organization_id = tenancy::organization_id(&user)?;

    let mut condition = vec![Suppression::in_organization(organization_id)];
    if !filters.q.trim().is_empty() {
        condition.push(Suppression::value.contains(filters.q.trim().to_lowercase().as_str()));
    }
    if let Some(kind) = filters.kind {
        condition.push(Suppression::kind.eq(kind));
    }
    if let Some(reason) = filters.reason {
        condition.push(Suppression::reason.eq(reason));
    }

    let suppressions = Suppression::query()
        .filter(laravel::db::all(condition))
        .order_by(Suppression::id.desc())
        .paginate(50)
        .await?
        .appends(&filters);

    Ok(inertia::render("Suppressions/Index", props! { suppressions, filters }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewSuppression>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;

    let Some((kind, value)) = suppression::normalize(&form.value) else {
        invalid!(value => "Enter an email address or a domain such as school.sch.uk.");
    };
    let reason = form.reason.unwrap_or(SuppressionReason::DoNotContact);

    let added = suppression::add(
        organization_id,
        kind,
        &value,
        reason,
        form.note.clone().filter(|note| !note.trim().is_empty()),
        Some(user.id),
    )
    .await?;

    if !added.created {
        return Ok(Redirect::back().with("status", format!("{value} is already on the suppression list.")));
    }

    audit::record(
        form.request(),
        Entry::new("suppression.added", &user)
            .on("suppression", added.suppression.id)
            .changes(json!({
                "kind": kind,
                "value": value,
                "reason": reason,
                "contacts_updated": added.contacts_updated,
            })),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!(
            "{value} added. {} matching contact(s) set to do not contact.",
            added.contacts_updated
        ),
    ))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    entry: Suppression,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(SuppressionPolicy::delete, &entry).await?;

    if entry.reason == SuppressionReason::DataDeletion {
        return Ok(Redirect::back().with(
            "error",
            "This entry records a data deletion request and can't be removed: it's what keeps that person from being emailed again.",
        ));
    }

    let id = entry.id;
    let changes = json!({ "kind": entry.kind, "value": entry.value, "reason": entry.reason });
    entry.delete().await?;

    audit::record(
        &request,
        Entry::new("suppression.removed", &user)
            .on("suppression", id)
            .changes(changes),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        "Removed. Matching contacts stay do-not-contact until someone reactivates them on their page.",
    ))
}
