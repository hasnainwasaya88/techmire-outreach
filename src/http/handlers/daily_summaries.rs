use std::collections::HashMap;

use laravel::db::{col, values};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::daily_summaries::{self, Activity};
use crate::models::{Ability, DailySummary, User};
use crate::support::tenancy;

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;
    let today = daily_summaries::today()?;

    let summaries = DailySummary::query()
        .filter(DailySummary::organization_id.eq(organization_id) & DailySummary::user_id.eq(user.id))
        .order_by(DailySummary::date.desc())
        .limit(30)
        .get()
        .await?;

    laravel::db::table("daily_summaries")
        .filter(col("organization_id").eq(organization_id) & col("user_id").eq(user.id) & col("seen_at").is_null())
        .update(values! { seen_at: laravel::now().timestamp() })
        .await?;

    let today_so_far = match summaries.first().is_some_and(|summary| summary.date == today) {
        true => None,
        false => {
            let activity = daily_summaries::collect(organization_id, user.id, today).await?;
            Some(daily_summaries::message(&user.name, today, &activity))
        }
    };

    let mine: Vec<_> = summaries.iter().map(|summary| entry(summary, &user.name)).collect();
    let team = match tenancy::allows(&user, Ability::AuditView).await? {
        true => Some(team_summaries(organization_id).await?),
        false => None,
    };

    Ok(inertia::render(
        "Summary/Index",
        props! { summaries => mine, today_so_far, team, send_time => "9:30 PM (Pakistan time)" },
    ))
}

/// Everyone's summaries for the latest day that has any, for people who can see the audit log...
async fn team_summaries(organization_id: u64) -> laravel::Result<Vec<serde_json::Value>> {
    let Some(latest) = DailySummary::query()
        .filter(DailySummary::organization_id.eq(organization_id))
        .order_by(DailySummary::date.desc())
        .first()
        .await?
    else {
        return Ok(Vec::new());
    };

    let summaries = DailySummary::query()
        .filter(DailySummary::organization_id.eq(organization_id) & DailySummary::date.eq(latest.date))
        .order_by(DailySummary::user_id.asc())
        .get()
        .await?;
    let names: HashMap<u64, String> =
        User::find_many(summaries.iter().map(|summary| summary.user_id).collect::<Vec<_>>())
            .await?
            .into_iter()
            .map(|user| (user.id, user.name))
            .collect();

    Ok(summaries
        .iter()
        .map(|summary| entry(summary, names.get(&summary.user_id).map_or("Unknown", String::as_str)))
        .collect())
}

fn entry(summary: &DailySummary, name: &str) -> serde_json::Value {
    let activity: Activity = serde_json::from_value(summary.stats.clone()).unwrap_or_default();

    json!({
        "id": summary.id,
        "date": summary.date.to_string(),
        "name": name,
        "message": daily_summaries::message(name, summary.date, &activity),
    })
}
