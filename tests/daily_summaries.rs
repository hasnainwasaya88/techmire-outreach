mod common;

use app::actions::daily_summaries::{self, Activity};
use app::models::{
    AuditLog, Campaign, DailySummary, Direction, InboxCategory, InboxMessage, Message, MessageStatus, Organization,
    Role, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;

// 9:30 PM in Karachi on Fri 18 Dec 2026...
const SEND_TIME: &str = "2026-12-18T16:30:00Z";

fn at(time: &str) -> Timestamp {
    time.parse().unwrap()
}

async fn campaign_for(organization: &Organization, owner: &User) -> laravel::Result<Campaign> {
    create!(Campaign {
        organization_id: organization.id,
        name: "Independent schools",
        owner_id: Some(owner.id),
    })
    .await
}

async fn sent(campaign: &Campaign, status: MessageStatus, sent_at: &str) -> laravel::Result<Message> {
    create!(Message {
        organization_id: campaign.organization_id,
        campaign_id: Some(campaign.id),
        direction: Direction::Outbound,
        status: status,
        sent_at: Some(at(sent_at)),
    })
    .await
}

async fn audited(user: &User, action: &str, created_at: &str) -> laravel::Result<AuditLog> {
    create!(AuditLog {
        organization_id: user.current_organization_id,
        user_id: Some(user.id),
        action: action,
        created_at: at(created_at),
    })
    .await
}

#[laravel::test]
async fn each_member_gets_one_summary_of_their_own_pakistan_day(app: Application) -> laravel::Result<()> {
    app.travel_to(at(SEND_TIME));
    let school = common::organization("Techmire").await?;
    let hassan = common::member(&school, Role::CampaignManager).await?;
    let mohib = common::member(&school, Role::CampaignManager).await?;
    let campaign = campaign_for(&school, &hassan).await?;

    sent(&campaign, MessageStatus::Sent, "2026-12-18T05:00:00Z").await?;
    sent(&campaign, MessageStatus::Sent, "2026-12-18T09:00:00Z").await?;
    // 11 PM on the 17th in Karachi: yesterday's work...
    sent(&campaign, MessageStatus::Sent, "2026-12-17T18:00:00Z").await?;
    create!(InboxMessage {
        organization_id: school.id,
        campaign_id: Some(campaign.id),
        direction: Direction::Inbound,
        category: Some(InboxCategory::Interested),
        status: MessageStatus::Received,
        received_at: Some(at("2026-12-18T10:00:00Z")),
    })
    .await?;
    audited(&hassan, "campaign.reviewed", "2026-12-18T05:05:00Z").await?;
    audited(&hassan, "auth.logout", "2026-12-18T13:40:00Z").await?;

    assert_eq!(daily_summaries::send_all().await?, 2);
    assert_eq!(daily_summaries::send_all().await?, 0);

    let summary = DailySummary::query()
        .filter(DailySummary::user_id.eq(hassan.id))
        .first()
        .await?
        .unwrap();
    let activity: Activity = serde_json::from_value(summary.stats)?;
    assert_eq!(summary.date, date(2026, 12, 18));
    assert_eq!(activity.sent, 2);
    assert_eq!((activity.replies, activity.interested), (1, 1));
    assert_eq!(activity.actions.get("Campaigns reviewed"), Some(&1));
    assert_eq!(activity.actions.len(), 1);

    let message = daily_summaries::message(&hassan.name, summary.date, &activity);
    assert!(message.contains("📤 Emails sent: 2"));
    assert!(message.contains("💬 Replies received: 1 (1 interested)"));
    assert!(message.contains("🕘 Active 10:05 AM to 6:40 PM"));

    let quiet = DailySummary::query()
        .filter(DailySummary::user_id.eq(mohib.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(serde_json::from_value::<Activity>(quiet.stats)?, Activity::default());

    Ok(())
}

#[test]
fn a_quiet_day_says_so() {
    let message = daily_summaries::message("Mohib", date(2026, 12, 18), &Activity::default());

    assert_eq!(
        message,
        "*Daily summary: Mohib*\nFri 18 Dec 2026\n\nNo work recorded in Techmire Outreach today."
    );
}

#[laravel::test]
async fn members_read_their_own_summaries_and_admins_see_the_team(app: Application) -> laravel::Result<()> {
    app.travel_to(at(SEND_TIME));
    let school = common::organization("Techmire").await?;
    let admin = common::member(&school, Role::OrgAdmin).await?;
    let intern = common::member(&school, Role::CampaignManager).await?;
    daily_summaries::send_all().await?;

    app.get("/summary").await.assert_redirect_to("/login");

    app.get("/dashboard")
        .acting_as(&intern)
        .await
        .assert_inertia()
        .equals("auth.summary_unseen", 1);

    app.get("/summary")
        .acting_as(&intern)
        .await
        .assert_inertia()
        .component("Summary/Index")
        .has_count("summaries", 1)
        .equals("summaries.0.name", intern.name.as_str())
        .equals("today_so_far", serde_json::Value::Null)
        .equals("team", serde_json::Value::Null);

    app.get("/dashboard")
        .acting_as(&intern)
        .await
        .assert_inertia()
        .equals("auth.summary_unseen", 0);

    app.get("/summary")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("summaries", 1)
        .has_count("team", 2);

    Ok(())
}

#[laravel::test]
async fn before_9_30_pm_members_see_today_so_far(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-18T07:00:00Z"));
    let school = common::organization("Techmire").await?;
    let intern = common::member(&school, Role::CampaignManager).await?;
    audited(&intern, "list.created", "2026-12-18T06:00:00Z").await?;

    app.get("/summary")
        .acting_as(&intern)
        .await
        .assert_inertia()
        .has_count("summaries", 0)
        .satisfies("today_so_far", |text: String| text.contains("✅ Lists created: 1"));

    Ok(())
}
