use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("domains", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("dkim_selector").length(63).default("google");
            table.integer("daily_limit").default(200);
            table.string("spf_status").length(16).default("pending");
            table.string("dkim_status").length(16).default("pending");
            table.string("dmarc_status").length(16).default("pending");
            table.string("mx_status").length(16).default("pending");
            table.text("spf_record").nullable();
            table.text("dkim_record").nullable();
            table.text("dmarc_record").nullable();
            table.json("mx_records").nullable();
            table.json("recommendations").nullable();
            table.timestamp("checked_at").nullable();
            table.timestamp("verified_at").nullable();
            table.timestamps();

            table.unique(["organization_id", "name"]);
        })
        .await
}
