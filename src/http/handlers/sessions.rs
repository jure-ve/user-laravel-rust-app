use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use laravel::view::View;

use crate::http::handlers::users;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[validate(
        required,
        min_length(3).message("Username must be at least 3 characters")
    )]
    pub username: String,
    #[validate(required)]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn create() -> View {
    view("auth.login", ())
}

pub async fn store(auth: Auth<User>, input: ValidRequest<LoginInput>) -> laravel::Result<Response> {
    let limit = Limit::per_minute(10);
    let key = format!("login:{}|{}", input.username.to_lowercase(), input.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&input.username, &input.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(username => "Invalid username or password");
    };

    rate_limit::clear(&key).await?;
    auth.login(&user).await?;

    if input.request().expects_json() {
        Ok(Json(user).into_response())
    } else {
        Ok(Redirect::intended(users::index, ()).into_response())
    }
}

pub async fn destroy(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    auth.logout().await?;

    if request.expects_json() {
        Ok(NoContent.into_response())
    } else {
        Ok(Redirect::to("/").into_response())
    }
}
