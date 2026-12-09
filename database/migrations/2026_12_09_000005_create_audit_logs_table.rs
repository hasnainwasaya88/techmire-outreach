use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("action").length(64);
            table.string("subject_type").length(64).nullable();
            table.big_integer("subject_id").unsigned().nullable();
            table.json("changes").nullable();
            table.string("ip").length(45).nullable();
            table.text("user_agent").nullable();
            table.timestamp("created_at");

            table.index(["organization_id", "created_at"]);
            table.index(["subject_type", "subject_id"]);
        })
        .await
}
