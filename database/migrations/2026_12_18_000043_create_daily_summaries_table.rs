use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("daily_summaries", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.date("date");
            table.json("stats");
            table.timestamp("seen_at").nullable();
            table.timestamps();

            table.unique(["organization_id", "user_id", "date"]);
        })
        .await
}
