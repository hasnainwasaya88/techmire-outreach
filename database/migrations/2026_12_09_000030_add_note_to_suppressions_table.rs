use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("suppressions", |table| {
            table.string("note").nullable();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
        })
        .await
}
