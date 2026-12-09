use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("messages", |table| {
            table.string("from_email").nullable();
            table.string("from_name").nullable();
            table.string("category").length(32).nullable();
            table.big_integer("imap_uid").nullable();
            table.timestamp("received_at").nullable();
            table.foreign_id("sent_by").nullable().references("users").null_on_delete();

            table.index(["conversation_id", "created_at"]);
        })
        .await
}
