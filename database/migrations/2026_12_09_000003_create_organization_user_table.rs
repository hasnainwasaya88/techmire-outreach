use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organization_user", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(32);
            table.timestamps();

            table.unique(["organization_id", "user_id"]);
        })
        .await
}
