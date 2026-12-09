use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("messages", |table| {
            table.foreign_id("campaign_id").nullable().constrained().null_on_delete();
            table.foreign_id("contact_id").nullable().constrained().null_on_delete();
            table.integer("step").nullable();
            table.string("idempotency_key").nullable().unique();
            table.string("to_email").nullable();
            table.text("references_header").nullable();
            table.string("unsubscribe_token").length(64).nullable().unique();
            table.string("held_reason").nullable();
            table.timestamp("due_at").nullable();
            table.timestamp("send_at").nullable();
            table.timestamp("allocated_at").nullable();
            table.integer("attempts").default(0);
            table.timestamp("next_attempt_at").nullable();
            table.text("last_error").nullable();
            table.text("smtp_response").nullable();
            table.timestamp("failed_at").nullable();

            table.index(["organization_id", "status"]);
            table.index(["mailbox_id", "allocated_at"]);
            table.index(["status", "send_at"]);
        })
        .await
}
