use laravel::console::{Console, command};

use crate::actions::unsubscribe_links;

/// Points the unsubscribe link of every email not yet sent at the current APP_URL.
#[command("messages:refresh-unsubscribe-links")]
async fn refresh_unsubscribe_links(
    /// Count what would change without saving anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let result = unsubscribe_links::refresh(dry_run).await?;
    console.line(format!(
        "{} unsent emails checked; {} {}.",
        result.checked,
        result.changed,
        if dry_run {
            "would be updated (dry run, nothing saved)"
        } else {
            "updated"
        }
    ));
    Ok(())
}
