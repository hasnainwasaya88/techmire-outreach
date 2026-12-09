use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sequence_steps", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.integer("position");
            table.integer("delay_days").default(0);
            table.string("subject");
            table.long_text("body");
            table.timestamps();

            table.unique(["campaign_id", "position"]);
        })
        .await
}
