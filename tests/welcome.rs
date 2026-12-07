use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see("Welcome to User App")
        .assert_see("Log in");
}

#[laravel::test]
async fn unknown_route_returns_not_found(app: Application) {
    app.get("/nonexistent-route").await.assert_not_found();
}
