use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mailbox_usage", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("mailbox_id").constrained().cascade_on_delete();
            table.date("date");
            table.integer("sent").default(0);
            table.integer("bounced").default(0);
            table.timestamps();

            table.unique(["mailbox_id", "date"]);
        })
        .await
}
