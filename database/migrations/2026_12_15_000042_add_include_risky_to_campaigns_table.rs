use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("campaigns", |table| {
            table.boolean("include_risky").default(false);
        })
        .await
}
