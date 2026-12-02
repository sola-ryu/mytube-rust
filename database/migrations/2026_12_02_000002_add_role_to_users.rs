use laravel::db::AnyTransaction;

/// Users are CLI-managed (decision #3): `user:add` / password reset from
/// the console, admin/user roles, no registration page, no mail.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.enumeration("role", ["user", "admin"]).default("user");
        })
        .await
}
