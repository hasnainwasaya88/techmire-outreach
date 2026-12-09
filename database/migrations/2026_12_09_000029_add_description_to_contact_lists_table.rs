use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("contact_lists", |table| {
            table.string("description").nullable();

            table.unique(["organization_id", "name"]);
        })
        .await
}
