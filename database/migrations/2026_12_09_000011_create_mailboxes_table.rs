use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mailboxes", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("domain_id").nullable().constrained().null_on_delete();
            table.string("email");
            table.string("from_name").nullable();
            table.string("provider").length(32).default("smtp");
            table.string("smtp_host").nullable();
            table.integer("smtp_port").nullable();
            table.string("smtp_username").nullable();
            table.text("smtp_password").nullable();
            table.string("imap_host").nullable();
            table.integer("imap_port").nullable();
            table.string("imap_username").nullable();
            table.text("imap_password").nullable();
            table.integer("daily_limit").default(30);
            table.string("status").length(32).default("active");
            table.timestamps();

            table.unique(["organization_id", "email"]);
        })
        .await
}
