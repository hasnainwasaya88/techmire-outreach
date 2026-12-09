use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("enrollments", |table| {
            table.string("thread_message_id").nullable();
            table.string("thread_subject").nullable();
            table.string("ended_reason").nullable();
            table.timestamp("paused_at").nullable();
            table.timestamp("ended_at").nullable();

            table.index(["contact_id", "status"]);
        })
        .await
}
