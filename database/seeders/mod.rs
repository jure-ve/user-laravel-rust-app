use laravel::db::seeder;
use laravel::model::create;

use crate::models::{User, UserRole};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    User::first_or_create(
        User::username.eq("admin"),
        create!(User {
            email: "admin@example.com",
            password: "admin123",
            role: UserRole::Admin,
            ..
        }),
    )
    .await?;

    Ok(())
}
