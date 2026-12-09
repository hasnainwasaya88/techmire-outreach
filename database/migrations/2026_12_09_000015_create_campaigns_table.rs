use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("campaigns", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("workspace_id").nullable().constrained().null_on_delete();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.string("name");
            table.string("status").length(32).default("draft");
            table.string("timezone").length(64).default("Europe/London");
            table.json("schedule").nullable();
            table.timestamp("launched_at").nullable();
            table.timestamps();
        })
        .await
}
