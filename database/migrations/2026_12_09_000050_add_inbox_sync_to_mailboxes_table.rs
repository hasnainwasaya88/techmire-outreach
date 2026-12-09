use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("mailboxes", |table| {
            table.big_integer("imap_uid_validity").nullable();
            table.big_integer("last_imap_uid").nullable();
            table.timestamp("last_synced_at").nullable();
            table.timestamp("sync_started_at").nullable();
            table.text("sync_error").nullable();
        })
        .await
}
