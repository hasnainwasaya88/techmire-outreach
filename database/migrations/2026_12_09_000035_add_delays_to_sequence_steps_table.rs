use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sequence_steps", |table| {
            table.integer("delay_amount").default(0);
            table.string("delay_unit").length(8).default("days");
            // A follow-up sent as a reply in the first email's thread ("Re: ..."), not a new subject.
            table.boolean("reply_in_thread").default(false);
        })
        .await
}
