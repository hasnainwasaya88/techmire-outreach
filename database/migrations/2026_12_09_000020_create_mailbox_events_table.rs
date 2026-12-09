use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mailbox_events", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("mailbox_id").constrained().cascade_on_delete();
            table.string("kind").length(32);
            table.string("level").length(16).default("info");
            table.text("message");
            table.timestamp("created_at");

            table.index(["mailbox_id", "created_at"]);
        })
        .await
}
