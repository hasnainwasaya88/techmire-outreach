use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("templates", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("subject");
            table.text("body");
            table.timestamps();

            table.unique(["organization_id", "name"]);
        })
        .await
}
