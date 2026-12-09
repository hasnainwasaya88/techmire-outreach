use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contacts", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("contact_list_id").nullable().constrained().null_on_delete();
            table.string("email");
            table.string("first_name").nullable();
            table.string("last_name").nullable();
            table.string("company").nullable();
            table.string("job_title").nullable();
            table.string("status").length(32).default("active");
            table.json("custom_fields").nullable();
            table.timestamps();

            table.unique(["organization_id", "email"]);
        })
        .await
}
