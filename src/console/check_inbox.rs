use laravel::console::{Console, command};

use crate::actions::inbox;

/// Check every connected mailbox for new replies now...
#[command("inbox:check")]
async fn check(console: &mut Console) -> laravel::Result<()> {
    let report = inbox::sync_all(None).await?;

    console.line(format!(
        "{} new in the inbox, {} skipped (already seen or not about outreach).",
        report.stored, report.ignored
    ));
    if let Some(error) = report.error {
        console.line(format!("Error: {error}"));
    }

    Ok(())
}
