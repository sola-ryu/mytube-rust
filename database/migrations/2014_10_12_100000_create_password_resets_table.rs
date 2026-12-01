use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("password_resets", |table| {
            table.string("email").index();
            table.string("token");
            table.timestamp("created_at").nullable();
        })
        .await
}
