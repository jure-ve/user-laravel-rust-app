use app::models::{User, UserPolicy, UserRole};
use laravel::http::middleware::TokenMismatch;
use laravel::model::create;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;

async fn create_admin_and_user() -> laravel::Result<(User, User)> {
    let admin = User::factory().admin().create().await?;
    let regular = User::factory().create().await?;
    Ok((admin, regular))
}

// --- UserPolicy rules (unit tests) -----------------------------------------

#[laravel::test]
async fn regular_users_cannot_manage_users(_app: Application) -> laravel::Result<()> {
    let (admin, actor) = create_admin_and_user().await?;

    assert!(UserPolicy::view_any(&actor));
    assert!(!UserPolicy::create(&actor).allowed());
    assert!(!UserPolicy::update(&actor, &admin).allowed());
    assert!(!UserPolicy::delete(&actor, &admin).allowed());
    assert!(!UserPolicy::set_role(&actor, &admin, &UserRole::User).allowed());
    Ok(())
}

#[laravel::test]
async fn admins_can_manage_other_users_but_not_themselves(_app: Application) -> laravel::Result<()> {
    let (admin, other) = create_admin_and_user().await?;

    assert!(UserPolicy::create(&admin).allowed());
    assert!(UserPolicy::update(&admin, &other).allowed());
    assert!(UserPolicy::delete(&admin, &other).allowed());
    assert!(UserPolicy::set_role(&admin, &other, &UserRole::Admin).allowed());
    assert!(UserPolicy::set_role(&admin, &other, &UserRole::User).allowed());

    assert!(!UserPolicy::delete(&admin, &admin).allowed());
    assert!(UserPolicy::set_role(&admin, &admin, &UserRole::Admin).allowed());
    assert!(!UserPolicy::set_role(&admin, &admin, &UserRole::User).allowed());
    Ok(())
}

// --- Unauthenticated: 302 for web / 401 for JSON --------------------------

#[laravel::test]
async fn anonymous_web_visit_to_users_redirects_to_login(app: Application) {
    app.get("/users").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn anonymous_cannot_list_users(app: Application) {
    app.get("/users")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn anonymous_cannot_create_users(app: Application) -> laravel::Result<()> {
    let (_admin, _regular) = create_admin_and_user().await?;

    app.post("/users")
        .json(json!({
            "username": "mallory",
            "email": "mallory@example.com",
            "password": "password123456"
        }))
        .await
        .assert_unauthorized();

    app.assert_database_count("users", 2).await;
    Ok(())
}

#[laravel::test]
async fn anonymous_cannot_update_users(app: Application) -> laravel::Result<()> {
    let (_admin, regular) = create_admin_and_user().await?;

    app.put(format!("/users/{}", regular.id))
        .json(json!({
            "username": "hacked",
            "email": "hacked@example.com"
        }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn anonymous_cannot_delete_users(app: Application) -> laravel::Result<()> {
    let (_admin, regular) = create_admin_and_user().await?;

    app.delete(format!("/users/{}", regular.id))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.assert_model_exists(&regular).await;
    Ok(())
}

#[laravel::test]
async fn forged_session_cookie_is_rejected(app: Application) {
    app.get("/users")
        .header("accept", "application/json")
        .cookie("laravel_session", "00000000-0000-0000-0000-000000000000")
        .await
        .assert_unauthorized();
}

// --- Regular user: read-only, cannot manage (403) -------------------------

#[laravel::test]
async fn regular_user_can_list_users_in_html_and_json(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.get("/users")
        .acting_as(&regular)
        .await
        .assert_ok()
        .assert_see(&admin.email)
        .assert_see("Read-only")
        .assert_dont_see("+ New User");

    app.get("/users")
        .acting_as(&regular)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_fragment(json!({ "email": admin.email }))
        .assert_json_missing_path("0.password");

    Ok(())
}

#[laravel::test]
async fn regular_user_cannot_access_create_or_edit_pages(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.get("/users/create").acting_as(&regular).await.assert_forbidden();

    app.get(format!("/users/{}/edit", admin.id))
        .acting_as(&regular)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn regular_user_cannot_create_users(app: Application) -> laravel::Result<()> {
    let (_admin, regular) = create_admin_and_user().await?;

    app.post("/users")
        .acting_as(&regular)
        .json(json!({
            "username": "mallory",
            "email": "mallory@example.com",
            "password": "password123456"
        }))
        .await
        .assert_forbidden();

    app.assert_database_count("users", 2).await;
    Ok(())
}

#[laravel::test]
async fn regular_user_cannot_delete_users(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.delete(format!("/users/{}", admin.id))
        .acting_as(&regular)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("message", "Only administrators can manage users");

    app.assert_model_exists(&admin).await;
    Ok(())
}

#[laravel::test]
async fn regular_user_cannot_promote_themselves(app: Application) -> laravel::Result<()> {
    let (_admin, regular) = create_admin_and_user().await?;

    app.put(format!("/users/{}", regular.id))
        .acting_as(&regular)
        .json(json!({
            "username": regular.username,
            "email": regular.email,
            "role": "admin"
        }))
        .await
        .assert_forbidden();

    let reloaded = User::find_or_fail(regular.id).await?;
    assert_eq!(reloaded.role, UserRole::User);
    Ok(())
}

// --- Administrator --------------------------------------------------------

#[laravel::test]
async fn admin_can_create_user_and_role_cannot_be_mass_assigned(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/users")
        .acting_as(&admin)
        .json(json!({
            "username": "carlos",
            "email": "Carlos@Example.com",
            "password": "secret_pass_12",
            "role": "admin"
        }))
        .await
        .assert_created()
        .assert_json_path("username", "carlos")
        .assert_json_path("email", "carlos@example.com")
        .assert_json_path("role", "user");

    app.assert_database_has(
        "users",
        json!({
            "username": "carlos",
            "email": "carlos@example.com",
            "role": "user"
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn admin_can_update_other_user_and_preserve_password_when_blank(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.put(format!("/users/{}", regular.id))
        .acting_as(&admin)
        .form([
            ("username", "alice_updated"),
            ("email", "Alice.New@Example.com"),
            ("password", ""),
            ("role", "admin"),
        ])
        .await
        .assert_redirect_to("/users")
        .assert_session_has("status", "User updated successfully");

    let updated = User::find_or_fail(regular.id).await?;
    assert_eq!(updated.username, "alice_updated");
    assert_eq!(updated.email, "alice.new@example.com");
    assert_eq!(updated.role, UserRole::Admin);

    app.post("/login")
        .form([("username", "alice_updated"), ("password", "password")])
        .await
        .assert_redirect_to("/users")
        .assert_authenticated_as(&updated);

    Ok(())
}

#[laravel::test]
async fn admin_can_delete_other_users(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.delete(format!("/users/{}", regular.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_no_content();

    app.assert_model_missing(&regular).await;
    Ok(())
}

#[laravel::test]
async fn deleting_a_user_revokes_their_sessions(app: Application) -> laravel::Result<()> {
    let _admin = create!(User {
        username: "admin_main",
        email: "admin_main@example.com",
        password: "password",
        role: UserRole::Admin,
    })
    .await?;

    let regular = create!(User {
        username: "alice",
        email: "alice@example.com",
        password: "password",
        role: UserRole::User,
    })
    .await?;

    let alice_login = app
        .post("/login")
        .form([("username", "alice"), ("password", "password")])
        .await;
    alice_login.assert_redirect_to("/users");

    let admin_login = app
        .post("/login")
        .form([("username", "admin_main"), ("password", "password")])
        .await;
    admin_login.assert_redirect_to("/users");

    app.delete(format!("/users/{}", regular.id))
        .with_cookies_from(&admin_login)
        .header("accept", "application/json")
        .await
        .assert_no_content();

    app.get("/users")
        .with_cookies_from(&alice_login)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn admin_cannot_delete_themselves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.delete(format!("/users/{}", admin.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("message", "You cannot delete your own account");

    app.assert_model_exists(&admin).await;
    Ok(())
}

#[laravel::test]
async fn admin_cannot_demote_themselves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put(format!("/users/{}", admin.id))
        .acting_as(&admin)
        .json(json!({
            "username": admin.username,
            "email": admin.email,
            "role": "user"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("message", "You cannot remove your own admin role");

    let reloaded = User::find_or_fail(admin.id).await?;
    assert_eq!(reloaded.role, UserRole::Admin);
    Ok(())
}

#[laravel::test]
async fn duplicate_username_or_email_fails_validation(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.post("/users")
        .acting_as(&admin)
        .json(json!({
            "username": regular.username,
            "email": "other@example.com",
            "password": "secret_pass_12"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"]);

    app.post("/users")
        .acting_as(&admin)
        .json(json!({
            "username": "new_user",
            "email": regular.email,
            "password": "secret_pass_12"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    Ok(())
}

// --- Login and Logout -----------------------------------------------------

#[laravel::test]
async fn wrong_password_and_unknown_user_return_the_same_error(app: Application) -> laravel::Result<()> {
    let _admin = create!(User {
        username: "admin_check",
        email: "admin_check@example.com",
        password: "secret123",
        role: UserRole::Admin,
    })
    .await?;

    let wrong_pass = app
        .post("/login")
        .json(json!({
            "username": "admin_check",
            "password": "wrong_password"
        }))
        .await;
    wrong_pass.assert_unprocessable().assert_guest();

    let unknown_user = app
        .post("/login")
        .json(json!({
            "username": "nonexistent_user",
            "password": "wrong_password"
        }))
        .await;
    unknown_user.assert_unprocessable().assert_guest();

    assert_eq!(
        wrong_pass.text(),
        unknown_user.text(),
        "must not reveal whether the user exists"
    );

    Ok(())
}

#[laravel::test]
async fn authenticated_user_visiting_login_redirects_to_users(app: Application) -> laravel::Result<()> {
    let regular = User::factory().create().await?;

    app.get("/login").acting_as(&regular).await.assert_redirect_to("/users");

    Ok(())
}

#[laravel::test]
async fn logout_invalidates_the_session(app: Application) -> laravel::Result<()> {
    let _regular = create!(User {
        username: "alice",
        email: "alice@example.com",
        password: "password",
        role: UserRole::User,
    })
    .await?;

    let login = app
        .post("/login")
        .form([("username", "alice"), ("password", "password")])
        .await;
    login.assert_redirect_to("/users");

    let logout = app.post("/logout").with_cookies_from(&login).await;
    logout.assert_redirect_to("/").assert_guest();

    app.get("/users")
        .with_cookies_from(&logout)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn login_and_admin_management_views_render(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.get("/login").await.assert_ok().assert_see("Log in");

    app.get("/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("+ New User")
        .assert_see(&regular.email)
        .assert_see("(you)");

    app.get("/users/create")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("New User");

    app.get(format!("/users/{}/edit", regular.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Edit User")
        .assert_dont_see("You cannot change your own role");

    app.get(format!("/users/{}/edit", admin.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("You cannot change your own role");

    Ok(())
}

#[laravel::test]
async fn cross_site_mutation_is_rejected(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    app.delete(format!("/users/{}", regular.id))
        .acting_as(&admin)
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_forbidden()
        .assert_error::<TokenMismatch>();

    app.assert_model_exists(&regular).await;
    Ok(())
}

#[laravel::test]
async fn store_user_rejects_short_password_while_login_allows_existing_accounts(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let _legacy = create!(User {
        username: "legacy_user",
        email: "legacy@example.com",
        password: "admin123",
        role: UserRole::User,
    })
    .await?;

    app.post("/users")
        .acting_as(&admin)
        .json(json!({
            "username": "short_pw_user",
            "email": "short@example.com",
            "password": "short123"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password"]);

    app.post("/login")
        .form([("username", "legacy_user"), ("password", "admin123")])
        .await
        .assert_redirect_to("/users");

    Ok(())
}

#[laravel::test]
async fn deleting_user_rolls_back_when_session_cleanup_fails(app: Application) -> laravel::Result<()> {
    let (admin, regular) = create_admin_and_user().await?;

    laravel::db::query!(
        "INSERT INTO sessions (id, user_id, payload, last_activity) VALUES ('sess-rollback-1', {regular.id}, 'payload', '2026-12-05 00:00:00')"
    )
    .insert()
    .await?;

    laravel::db::query!(
        "CREATE TEMP TRIGGER fail_session_delete BEFORE DELETE ON sessions BEGIN SELECT RAISE(ABORT, 'simulated session delete failure'); END"
    )
    .statement()
    .await?;

    app.delete(format!("/users/{}", regular.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_internal_server_error();

    laravel::db::query!("DROP TRIGGER IF EXISTS temp.fail_session_delete")
        .statement()
        .await?;

    app.assert_model_exists(&regular).await;
    app.assert_database_has("sessions", json!({ "id": "sess-rollback-1", "user_id": regular.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn login_rotates_session_id_and_sets_secure_cookie_attributes(app: Application) -> laravel::Result<()> {
    let _regular = create!(User {
        username: "cookie_user",
        email: "cookie@example.com",
        password: "password123456",
        role: UserRole::User,
    })
    .await?;

    let initial = app.get("/login").await;
    initial.assert_ok();

    let before_cookie = initial
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.contains("HttpOnly"))
        .expect("initial session cookie")
        .to_string();

    let cookie_name = before_cookie.split('=').next().expect("cookie name");
    let before_session_id = initial.cookie(cookie_name).expect("decrypted initial session id");

    let login = app
        .post("/login")
        .with_cookies_from(&initial)
        .form([("username", "cookie_user"), ("password", "password123456")])
        .await;
    login.assert_redirect_to("/users");

    let after_cookie = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.contains("HttpOnly"))
        .expect("rotated session cookie")
        .to_string();
    let after_session_id = login.cookie(cookie_name).expect("decrypted login session id");

    assert_ne!(before_session_id, after_session_id);
    assert!(after_cookie.contains("HttpOnly"));
    assert!(after_cookie.contains("SameSite=Lax"));

    Ok(())
}

fn app_with_database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

#[laravel::test(app = app_with_database_sessions)]
async fn deleting_a_user_removes_their_database_sessions(app: Application) -> laravel::Result<()> {
    let _admin = create!(User {
        username: "admin_db_sess",
        email: "admin_db_sess@example.com",
        password: "password",
        role: UserRole::Admin,
    })
    .await?;

    let regular = create!(User {
        username: "alice_db_sess",
        email: "alice_db_sess@example.com",
        password: "password",
        role: UserRole::User,
    })
    .await?;

    let alice_login = app
        .post("/login")
        .form([("username", "alice_db_sess"), ("password", "password")])
        .await;
    alice_login.assert_redirect_to("/users");

    app.assert_database_has("sessions", json!({ "user_id": regular.id }))
        .await;

    let admin_login = app
        .post("/login")
        .form([("username", "admin_db_sess"), ("password", "password")])
        .await;
    admin_login.assert_redirect_to("/users");

    app.delete(format!("/users/{}", regular.id))
        .with_cookies_from(&admin_login)
        .header("accept", "application/json")
        .await
        .assert_no_content();

    app.assert_database_missing("sessions", json!({ "user_id": regular.id }))
        .await;

    app.get("/users")
        .with_cookies_from(&alice_login)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn login_rate_limits_failed_attempts_and_recovers_after_travel(app: Application) -> laravel::Result<()> {
    let _user = create!(User {
        username: "rate_limited",
        email: "rate_limited@example.com",
        password: "password123456",
        role: UserRole::User,
    })
    .await?;

    app.freeze_time();

    for _ in 0..10 {
        app.post("/login")
            .with_ip([203, 0, 113, 10])
            .json(json!({
                "username": "rate_limited",
                "password": "wrong_password"
            }))
            .await
            .assert_unprocessable();
    }

    app.post("/login")
        .with_ip([203, 0, 113, 10])
        .json(json!({
            "username": "rate_limited",
            "password": "wrong_password"
        }))
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>();

    app.post("/login")
        .with_ip([203, 0, 113, 11])
        .form([("username", "rate_limited"), ("password", "password123456")])
        .await
        .assert_redirect_to("/users");

    app.travel(61.seconds());

    app.post("/login")
        .with_ip([203, 0, 113, 10])
        .form([("username", "rate_limited"), ("password", "password123456")])
        .await
        .assert_redirect_to("/users");

    Ok(())
}
