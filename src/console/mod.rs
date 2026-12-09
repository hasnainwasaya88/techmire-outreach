mod inspire;

use laravel::schedule::{self, Schedule};

use laravel::time::ToSpan;

use crate::actions::{privacy, sending};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(purge_inactive_contacts).daily_at("03:00");
    schedule
        .call(send_campaigns)
        .name("send-campaigns")
        .every_minute()
        .without_overlapping_for(15.minutes());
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
