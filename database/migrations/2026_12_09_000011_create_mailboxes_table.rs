use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mailboxes", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("domain_id").nullable().constrained().null_on_delete();
            table.string("email");
            table.string("from_name").nullable();
            table.string("reply_to").nullable();
            table.text("signature").nullable();
            table.string("provider").length(32).default("custom");
            table.string("auth_type").length(32).default("app_password");
            table.string("smtp_host").nullable();
            table.integer("smtp_port").nullable();
            table.string("smtp_security").length(16).default("starttls");
            table.string("smtp_username").nullable();
            table.text("smtp_password").nullable();
            table.string("imap_host").nullable();
            table.integer("imap_port").nullable();
            table.string("imap_security").length(16).default("ssl");
            table.string("imap_username").nullable();
            table.text("imap_password").nullable();
            table.integer("daily_limit").default(30);
            table.integer("min_gap_seconds").default(120);
            table.boolean("is_active").default(true);
            table.string("status").length(32).default("pending");
            table.text("last_error").nullable();
            table.timestamp("last_checked_at").nullable();
            table.timestamp("paused_at").nullable();
            table.timestamps();

            table.unique(["organization_id", "email"]);
        })
        .await
}
