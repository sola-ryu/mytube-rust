use laravel::db::Transaction;

/// Users are CLI-managed (decision #3): `user:add` / password reset from
/// the console, admin/user roles, no registration page, no mail.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.enumeration("role", ["user", "admin"]).default("user");
        })
        .await
}
