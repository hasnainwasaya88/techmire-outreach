use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("messages", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("conversation_id").nullable().constrained().null_on_delete();
            table.foreign_id("enrollment_id").nullable().constrained().null_on_delete();
            table.foreign_id("mailbox_id").nullable().constrained().null_on_delete();
            table.string("direction").length(16);
            table.string("message_id").nullable().index();
            table.string("in_reply_to").nullable();
            table.string("subject").nullable();
            table.long_text("body").nullable();
            table.string("status").length(32).default("queued");
            table.timestamp("sent_at").nullable();
            table.timestamps();
        })
        .await
}
