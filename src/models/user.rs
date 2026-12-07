use laravel::auth::{Access, Authenticatable, RememberToken, policy};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Admin,
    #[default]
    User,
}

impl UserRole {
    pub fn is_admin(self) -> bool {
        matches!(self, Self::Admin)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::User => "user",
        }
    }
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    #[auth(username)]
    pub username: String,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[default]
    pub role: UserRole,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role.is_admin()
    }
}

pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub fn view_any(_actor: &User) -> bool {
        true
    }

    pub fn create(actor: &User) -> Access {
        Self::require_admin(actor)
    }

    pub fn update(actor: &User, _target: &User) -> Access {
        Self::require_admin(actor)
    }

    pub fn set_role(actor: &User, target: &User, new_role: &UserRole) -> Access {
        let access = Self::require_admin(actor);
        if !access.allowed() {
            return access;
        }
        if actor.id == target.id && *new_role != UserRole::Admin {
            return Access::deny("You cannot remove your own admin role");
        }
        Access::allow()
    }

    pub fn delete(actor: &User, target: &User) -> Access {
        let access = Self::require_admin(actor);
        if !access.allowed() {
            return access;
        }
        if actor.id == target.id {
            return Access::deny("You cannot delete your own account");
        }
        Access::allow()
    }
}

impl UserPolicy {
    fn require_admin(actor: &User) -> Access {
        if actor.is_admin() {
            Access::allow()
        } else {
            Access::deny("Only administrators can manage users")
        }
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            username: fake.unique().user_name(),
            email: fake.unique().email(),
            password: "password",
            role: UserRole::User,
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::Admin))
    }
}
