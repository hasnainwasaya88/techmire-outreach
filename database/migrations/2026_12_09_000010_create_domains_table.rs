use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("domains", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.boolean("spf_valid").default(false);
            table.boolean("dkim_valid").default(false);
            table.boolean("dmarc_valid").default(false);
            table.timestamp("verified_at").nullable();
            table.timestamps();

            table.unique(["organization_id", "name"]);
        })
        .await
}
