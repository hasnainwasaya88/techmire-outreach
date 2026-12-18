mod check_inbox;
mod inspire;
mod refresh_unsubscribe_links;
mod test_reply;

use laravel::schedule::{self, Schedule};

use laravel::time::ToSpan;

use crate::actions::{daily_summaries, inbox, privacy, sending};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(purge_inactive_contacts).daily_at("03:00");
    schedule
        .call(check_for_replies)
        .name("check-for-replies")
        .every_two_minutes();
    schedule
        .call(send_campaigns)
        .name("send-campaigns")
        .every_minute()
        .without_overlapping_for(15.minutes());
    // 16:30 UTC is 9:30 PM in Pakistan, which has no daylight saving...
    schedule
        .call(send_daily_summaries)
        .name("daily-summaries")
        .daily_at("16:30");
}

async fn send_daily_summaries() -> laravel::Result<()> {
    let saved = daily_summaries::send_all().await?;
    tracing::info!(saved, "daily summaries");

    Ok(())
}

async fn send_campaigns() -> laravel::Result<()> {
    let summary = sending::tick().await?;
    if summary != sending::Summary::default() {
        tracing::info!(?summary, "campaign sending");
    }
    Ok(())
}

async fn purge_inactive_contacts() -> laravel::Result<()> {
    privacy::purge_inactive().await?;

    Ok(())
}

async fn check_for_replies() -> laravel::Result<()> {
    inbox::sync_all(None).await?;

    Ok(())
}
