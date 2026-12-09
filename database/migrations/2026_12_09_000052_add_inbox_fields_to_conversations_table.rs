use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("conversations", |table| {
            table.string("category").length(32).nullable();
            table.boolean("is_unread").default(false);
            table.timestamp("last_inbound_at").nullable();

            table.index(["organization_id", "last_inbound_at"]);
            table.index(["organization_id", "mailbox_id", "contact_id"]);
        })
        .await
}
