use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("contacts", |table| {
            // A contact can now be in many lists, through contact_contact_list.
            table.drop_constrained_foreign_id("contact_list_id");

            table.string("phone").length(64).nullable();
            table.string("website").nullable();
            table.string("industry").nullable();
            table.string("city").nullable();
            table.string("country").length(64).nullable();
            table.string("source").nullable();
            table.string("lawful_basis").length(32).default("legitimate_interest");
            table.string("subscriber_type").length(16).default("corporate");
            table.string("verification_status").length(16).default("unverified");
            table.string("verification_reason").nullable();
            table.timestamp("verified_at").nullable();
            table.big_integer("import_id").unsigned().nullable();
            table.timestamp("last_activity_at").nullable();

            table.index(["organization_id", "status"]);
            table.index(["organization_id", "verification_status"]);
            table.index(["organization_id", "last_activity_at"]);
        })
        .await
}
