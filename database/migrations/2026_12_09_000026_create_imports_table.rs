use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("imports", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.foreign_id("contact_list_id").nullable().constrained().null_on_delete();
            table.string("file_name");
            table.string("path");
            table.string("source");
            table.string("lawful_basis").length(32);
            table.string("subscriber_type").length(16);
            table.string("duplicates").length(16).default("skip");
            table.json("tags").nullable();
            table.json("headers").nullable();
            table.json("mapping").nullable();
            table.string("status").length(16).default("uploaded");
            table.integer("total_rows").default(0);
            table.integer("valid_rows").default(0);
            table.integer("invalid_rows").default(0);
            table.integer("created_count").default(0);
            table.integer("updated_count").default(0);
            table.integer("skipped_count").default(0);
            table.integer("suppressed_count").default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await
}
