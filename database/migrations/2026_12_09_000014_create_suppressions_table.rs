use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("suppressions", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("value");
            table.string("kind").length(16).default("email");
            table.string("reason").length(32);
            table.timestamps();

            table.unique(["organization_id", "kind", "value"]);
        })
        .await
}
