use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("enrollments", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.foreign_id("mailbox_id").nullable().constrained().null_on_delete();
            table.integer("current_step").default(0);
            table.string("status").length(32).default("active");
            table.timestamp("next_send_at").nullable();
            table.timestamps();

            table.unique(["campaign_id", "contact_id"]);
            table.index(["status", "next_send_at"]);
        })
        .await
}
