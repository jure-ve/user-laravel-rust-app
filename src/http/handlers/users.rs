use laravel::auth::Authenticated;
use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::http::{Created, NoContent};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel::view::View;

use crate::models::{User, UserPolicy, UserRole};

#[laravel::input(fills = User)]
#[validate(authorize(UserPolicy::create))]
pub struct StoreUser {
    #[validate(
        required,
        min_length(3).message("Username must be at least 3 characters"),
        unique(User::username).message("Username already exists")
    )]
    pub username: String,
    #[transform(lowercase)]
    #[validate(
        required,
        email.message("Invalid email address"),
        unique(User::email).message("Email already exists")
    )]
    pub email: String,
    #[validate(
        required,
        password(min = 12).message("Password must be at least 12 characters")
    )]
    pub password: Password,
}

#[laravel::input]
#[validate(authorize(UserPolicy::update, route("user")))]
pub struct UpdateUser {
    #[validate(
        required,
        min_length(3).message("Username must be at least 3 characters"),
        unique(User::username, ignore = route("user")).message("Username already exists")
    )]
    pub username: String,
    #[transform(lowercase)]
    #[validate(
        required,
        email.message("Invalid email address"),
        unique(User::email, ignore = route("user")).message("Email already exists")
    )]
    pub email: String,
    #[validate(password(min = 12).message("Password must be at least 12 characters"))]
    pub password: Option<Password>,
    pub role: Option<UserRole>,
}

#[laravel::auth::page(home)]
pub async fn index(actor: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    actor.authorize(UserPolicy::view_any, ()).await?;

    let users = User::query().order_by(User::id).get().await?;

    if request.expects_json() {
        return Ok(Json(users).into_response());
    }

    let can_manage = actor.can(UserPolicy::create, ()).await?;

    Ok(view(
        "users.index",
        data! {
            users,
            can_manage,
            current_user_id => actor.id,
        },
    )
    .into_response())
}

pub async fn create(actor: Authenticated<User>) -> laravel::Result<View> {
    actor.authorize(UserPolicy::create, ()).await?;

    Ok(view("users.create", ()))
}

pub async fn store(input: ValidRequest<StoreUser>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let user = create!(User { ..form }).await?;

    if request.expects_json() {
        Ok(Created(user).into_response())
    } else {
        Ok(redirect!(index)
            .with("status", "User created successfully")
            .into_response())
    }
}

pub async fn edit(actor: Authenticated<User>, target: User) -> laravel::Result<View> {
    actor.authorize(UserPolicy::update, &target).await?;

    let editing_self = actor.id == target.id;

    Ok(view("users.edit", data! { target, editing_self }))
}

pub async fn update(
    actor: Authenticated<User>,
    mut target: User,
    input: ValidRequest<UpdateUser>,
) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();

    if let Some(new_role) = form.role {
        actor.authorize(UserPolicy::set_role, (&target, &new_role)).await?;
    }

    let mut query = target.update().username(&form.username).email(&form.email);

    if let Some(password) = &form.password {
        query = query.password(password);
    }

    if let Some(role) = form.role {
        query = query.role(role);
    }

    query.await?;

    if request.expects_json() {
        Ok(Json(target).into_response())
    } else {
        Ok(redirect!(index)
            .with("status", "User updated successfully")
            .into_response())
    }
}

pub async fn destroy(actor: Authenticated<User>, target: User, request: Request) -> laravel::Result<Response> {
    actor.authorize(UserPolicy::delete, &target).await?;

    let deleted_id = target.id;
    db::transaction(async |_tx| {
        target.delete().await?;
        db::table("sessions")
            .filter(col("user_id").eq(deleted_id))
            .delete()
            .await?;
        Ok(())
    })
    .await?;

    if request.expects_json() {
        Ok(NoContent.into_response())
    } else {
        Ok(redirect!(index)
            .with("status", "User deleted successfully")
            .into_response())
    }
}
