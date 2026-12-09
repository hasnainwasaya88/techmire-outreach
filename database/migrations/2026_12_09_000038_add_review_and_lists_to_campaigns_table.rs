use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("campaigns", |table| {
            table.foreign_id("owner_id").nullable().references("users").null_on_delete();
            table.foreign_id("reviewed_by").nullable().references("users").null_on_delete();
            table.timestamp("reviewed_at").nullable();
        })
        .await?;

    tx.schema()
        .create("campaign_contact_list", |table| {
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.foreign_id("contact_list_id").constrained().cascade_on_delete();

            table.unique(["campaign_id", "contact_list_id"]);
        })
        .await
}
