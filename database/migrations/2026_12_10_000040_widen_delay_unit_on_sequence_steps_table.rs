use laravel::db::Transaction;

/// "working_days" doesn't fit the original eight characters.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE sequence_steps MODIFY delay_unit VARCHAR(16) NOT NULL DEFAULT 'days'")
        .statement()
        .await?;
    Ok(())
}
