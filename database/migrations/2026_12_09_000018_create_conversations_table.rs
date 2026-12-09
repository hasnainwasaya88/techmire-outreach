use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("conversations", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("mailbox_id").nullable().constrained().null_on_delete();
            table.foreign_id("contact_id").nullable().constrained().null_on_delete();
            table.foreign_id("campaign_id").nullable().constrained().null_on_delete();
            table.string("subject").nullable();
            table.string("status").length(32).default("open");
            table.timestamp("last_message_at").nullable();
            table.timestamps();
        })
        .await
}
