use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("templates", |table| {
            table.string("category").length(32).default("first_email");
            table.text("notes").nullable();
        })
        .await
}
