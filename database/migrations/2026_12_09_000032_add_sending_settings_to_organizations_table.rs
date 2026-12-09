use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("organizations", |table| {
            table.string("sender_name").nullable();
            table.string("postal_address").nullable();
            table.integer("daily_send_limit").default(500);
            table.timestamp("sending_paused_at").nullable();
        })
        .await
}
