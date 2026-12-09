use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("campaigns", |table| {
            table.boolean("launch_when_reviewed").default(false);
        })
        .await
}
