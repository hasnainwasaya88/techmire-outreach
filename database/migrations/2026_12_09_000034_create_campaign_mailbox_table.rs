use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("campaign_mailbox", |table| {
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.foreign_id("mailbox_id").constrained().cascade_on_delete();

            table.unique(["campaign_id", "mailbox_id"]);
        })
        .await
}
