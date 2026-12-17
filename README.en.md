# User Laravel Rust App

[Español](README.md) | **English**

Full-stack web application built solely with **Laravel for Rust** (`laravel-rust 0.4.0`, beta), implementing session-cookie authentication, user CRUD on SQLite, typed validation, atomic transactions, and real server-side authorization via policies.

> **Version note:** `laravel-rust 0.4.0` is currently in **beta** and requires **Rust 1.99 or newer**.

## Features

- **Session Authentication** — `username` login and `logout` with session ID rotation, `HttpOnly` / `SameSite=Lax` cookies (`Secure` automatically enabled with `https://`), bcrypt-hashed passwords, and per-user/IP rate limiting.
- **User CRUD & Typed Validation** — List, create, edit, and delete users with CSRF protection (`403` with `TokenMismatch` and `X-CSRF-Error: token-mismatch` on requests without a valid token), method spoofing (`PUT` / `DELETE`), a **12-character** minimum when creating or updating passwords (keeping login compatible with existing accounts), and *mass assignment* prevention.
- **Policy-Based Authorization (`#[policy]`)** — Role-based permissions matrix (`admin` and `user`) enforced on the server via `UserPolicy` before every action.
- **SQLite & Atomic Transactions** — Migrations compiled into the binary (`laravel::db::migrations!`), an idempotent seeder, and user deletion + session cleanup wrapped in `db::transaction`.
- **MiniJinja Views + Static CSS** — Server-rendered HTML with no additional JavaScript frameworks.
- **HTTP Integration Tests** — 33 tests using `#[laravel::test]` covering authorization, validation, CSRF, rate limiting, transactional rollback, session rotation, and view rendering.

## Project Structure

```text
├── database/
│   ├── migrations/
│   │   ├── 0001_01_01_000000_create_users_table.rs
│   │   ├── 0001_01_01_000001_create_cache_table.rs
│   │   └── 0001_01_01_000002_create_jobs_table.rs
│   └── seeders/
│       └── mod.rs              # Demo seeder (default admin)
├── public/
│   └── css/
│       └── app.css             # Stylesheet (dark theme)
├── resources/
│   └── views/
│       ├── layouts/app.html    # Base layout and navigation bar
│       ├── auth/login.html     # Login form
│       ├── users/              # index, create, and edit views
│       ├── errors/             # 403 and 404 pages
│       └── welcome.html        # Home page
├── src/
│   ├── app.rs                  # Main configuration and migration registration (migrations!)
│   ├── config/                 # Configuration (database, cors, services)
│   ├── http/
│   │   ├── handlers/           # Resource-oriented handlers (welcome, sessions, users)
│   │   └── middleware/         # Web middleware (share_auth_user)
│   ├── models/
│   │   └── user.rs             # UserRole, User, UserPolicy, and UserFactory
│   ├── routes/
│   │   ├── web.rs              # Web routes with Authenticate / RedirectIfAuthenticated
│   │   └── api.rs              # API routes
│   ├── main.rs                 # Entry point and mimalloc global allocator
│   └── testing.rs              # Test setup (.refresh_database())
└── tests/
    ├── api.rs                  # 1 test
    ├── authorization.rs        # 30 tests for policies, roles, CSRF, rate limiting, rollback, and sessions
    └── welcome.rs              # 2 tests
```

## Quick Start

### Prerequisites

- **Rust 1.99+** (`rustc --version`)

### Setup, Migrations, and Seeders

```bash
git clone https://github.com/jure-ve/user-laravel-rust-app.git
cd user-laravel-rust-app
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate:fresh --seed
```

*(You can also use the global `laravel` CLI instead of `cargo run --`, for example `laravel migrate:fresh --seed`.)*

### Start the Server

```bash
cargo run
```

Open **http://127.0.0.1:8000** in your browser.

### Default Credentials (Development / Demo Only)

| Username | Password | Role |
|----------|----------|------|
| `admin` | `admin123` | `admin` |

> **Security warning:** This initial account with a hardcoded password is generated strictly for local testing and demonstration. **Never use default credentials or this seeder in production**; provision the initial administrator account through a secure, controlled setup process.

## Routes & Authorization

The UI hides buttons or disables fields based on role solely for user experience; **every security decision lives on the server** via the `Authenticate` middleware, `UserPolicy`, and `#[laravel::input]` structs with declarative validation and authorization.

| Method & Route | Anonymous (Web / JSON) | User (`user`) | Administrator (`admin`) |
|----------------|------------------------|---------------|-------------------------|
| `GET /` | 200 | 200 | 200 |
| `GET /login`, `POST /login` | 200 | 302 to `/users` | 302 to `/users` |
| `POST /logout` | 302 / 401 | ✅ | ✅ |
| `GET /users` | 302 / 401 | ✅ (read-only) | ✅ |
| `GET /users/create`, `POST /users` | 302 / 401 | 403 | ✅ |
| `GET /users/{user}/edit`, `PUT /users/{user}` | 302 / 401 | 403 | ✅ (cannot remove own `admin` role) |
| `DELETE /users/{user}` | 302 / 401 | 403 | ✅ (cannot delete own account) |

Example of direct server verification without going through the web UI:

```bash
curl -i -H "Accept: application/json" http://127.0.0.1:8000/users
# HTTP/1.1 401 Unauthorized
```

## Useful Commands

```bash
# Run all tests (33 tests: api=1, authorization=30, welcome=2)
cargo test

# Lint and formatting
cargo clippy --all-targets -- -D warnings
cargo fmt --check

# List registered routes
cargo run -- route:list
```

## Blog Articles

- [Full-Stack Web Development in Rust with Laravel for Rust: Architecture, Sessions, and Real Authorization](https://juredev.com/en/blog/2026/full-stack-rust-laravel-sessions-authorization/) — Part 1: architecture, sessions, policies, and transactions in this application.
- [Testing in Laravel for Rust: HTTP, Security, Factories, and Time Travel Inside `cargo test`](https://juredev.com/en/blog/2026/testing-in-laravel-for-rust-http-factories-time-travel/) — Part 2: HTTP integration tests, authorization, CSRF, factories, and time travel.

## Resources & Documentation

- [Laravel for Rust](https://laravel.com/rust) — official framework website.
- [`laravel-rust 0.4.0` Documentation](https://docs.rs/laravel-rust/0.4.0) — API reference on docs.rs.
- [Official `laravel/rust-framework` Repository](https://github.com/laravel/rust-framework) — framework source code and guides bundled in the crate.

## License

MIT License — see [LICENSE.md](LICENSE.md).
