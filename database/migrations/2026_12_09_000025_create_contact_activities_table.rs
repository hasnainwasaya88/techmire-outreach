use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contact_activities", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("kind").length(32);
            table.string("description");
            table.json("meta").nullable();
            table.timestamp("created_at");

            table.index(["contact_id", "created_at"]);
        })
        .await
}
