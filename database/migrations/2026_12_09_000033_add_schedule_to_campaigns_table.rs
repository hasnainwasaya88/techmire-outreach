use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("campaigns", |table| {
            table.text("description").nullable();
            table.string("objective").nullable();
            table.string("working_days").length(32).default("1,2,3,4,5");
            table.string("window_start").length(5).default("09:00");
            table.string("window_end").length(5).default("17:00");
            table.date("starts_on").nullable();
            table.date("ends_on").nullable();
            table.integer("daily_limit").default(100);
            table.boolean("stop_on_reply").default(true);
            table.string("paused_reason").nullable();
            table.timestamp("paused_at").nullable();
            table.timestamp("stopped_at").nullable();

            table.index(["organization_id", "status"]);
        })
        .await
}
