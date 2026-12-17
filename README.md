# User Laravel Rust App

**Español** | [English](README.en.md)

Aplicación web full-stack construida únicamente con **Laravel for Rust** (`laravel-rust 0.4.0`, en beta), que implementa autenticación basada en cookies de sesión, CRUD de usuarios sobre SQLite, validación tipada, transacciones atómicas y autorización real en el servidor mediante políticas.

> **Nota sobre la versión:** `laravel-rust 0.4.0` se encuentra actualmente en **beta** y requiere **Rust 1.99 o superior**.

## Características

- **Autenticación con sesión** — Login por `username` y `logout` con rotación del identificador de sesión, cookies `HttpOnly` / `SameSite=Lax` (`Secure` automático con `https://`), contraseñas hasheadas con bcrypt y rate limiting por usuario e IP.
- **CRUD de Usuarios y validación tipada** — Listar, crear, editar y eliminar usuarios con protección CSRF (`403` con `TokenMismatch` y `X-CSRF-Error: token-mismatch` ante peticiones sin token válido), method spoofing (`PUT` / `DELETE`), mínimo de **12 caracteres** al crear o actualizar contraseñas (manteniendo el login compatible con cuentas existentes) y prevención de *mass assignment*.
- **Autorización con Políticas (`#[policy]`)** — Matriz de permisos por rol (`admin` y `user`) verificada en el servidor mediante `UserPolicy` antes de cada acción.
- **SQLite y transacciones atómicas** — Migraciones compiladas en el binario (`laravel::db::migrations!`), seeder idempotente y eliminación de usuarios + limpieza de sesiones dentro de `db::transaction`.
- **Vistas MiniJinja + CSS estático** — HTML renderizado en el servidor sin frameworks de JavaScript adicionales.
- **Tests HTTP de integración** — 33 pruebas con `#[laravel::test]` que verifican autorización, validación, CSRF, rate limiting, rollback transaccional, rotación de sesión y renderizado de vistas.

## Estructura del Proyecto

```text
├── database/
│   ├── migrations/
│   │   ├── 0001_01_01_000000_create_users_table.rs
│   │   ├── 0001_01_01_000001_create_cache_table.rs
│   │   └── 0001_01_01_000002_create_jobs_table.rs
│   └── seeders/
│       └── mod.rs              # Seeder de demostración (admin por defecto)
├── public/
│   └── css/
│       └── app.css             # Hoja de estilos (tema oscuro)
├── resources/
│   └── views/
│       ├── layouts/app.html    # Layout base y barra de navegación
│       ├── auth/login.html     # Formulario de inicio de sesión
│       ├── users/              # Vistas index, create y edit
│       ├── errors/             # Páginas 403 y 404
│       └── welcome.html        # Página de inicio
├── src/
│   ├── app.rs                  # Configuración principal y registro de migraciones (migrations!)
│   ├── config/                 # Configuración (database, cors, services)
│   ├── http/
│   │   ├── handlers/           # Controladores resource-oriented (welcome, sessions, users)
│   │   └── middleware/         # Middleware web (share_auth_user)
│   ├── models/
│   │   └── user.rs             # UserRole, User, UserPolicy y UserFactory
│   ├── routes/
│   │   ├── web.rs              # Rutas web con Authenticate / RedirectIfAuthenticated
│   │   └── api.rs              # Rutas API
│   ├── main.rs                 # Punto de entrada y asignador global mimalloc
│   └── testing.rs              # Configuración de tests (.refresh_database())
└── tests/
    ├── api.rs                  # 1 test
    ├── authorization.rs        # 30 tests de políticas, roles, CSRF, rate limiting, rollback y sesiones
    └── welcome.rs              # 2 tests
```

## Inicio Rápido

### Prerrequisitos

- **Rust 1.99+** (`rustc --version`)

### Preparar entorno, migraciones y seeders

```bash
git clone https://github.com/jure-ve/user-laravel-rust-app.git
cd user-laravel-rust-app
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate:fresh --seed
```

*(También puedes usar el CLI global `laravel` en lugar de `cargo run --`, por ejemplo `laravel migrate:fresh --seed`.)*

### Iniciar el servidor

```bash
cargo run
```

Abre **http://127.0.0.1:8000** en tu navegador.

### Credenciales por Defecto (Solo Desarrollo / Demostración)

| Usuario | Contraseña | Rol |
|---------|------------|-----|
| `admin` | `admin123` | `admin` |

> **Advertencia de seguridad:** Esta cuenta inicial con contraseña fija se genera únicamente para pruebas locales y demostración. **Nunca utilices credenciales predeterminadas ni este seeder en producción**; aprovisiona la cuenta administrativa inicial mediante un proceso seguro y controlado.

## Rutas y Autorización

La UI oculta botones o deshabilita campos según el rol únicamente por experiencia de usuario; **toda decisión de seguridad vive en el servidor** mediante el middleware `Authenticate`, `UserPolicy` y structs `#[laravel::input]` con validación y autorización declarativa.

| Método y Ruta | Anónimo (Web / JSON) | Usuario (`user`) | Administrador (`admin`) |
|---------------|----------------------|------------------|-------------------------|
| `GET /` | 200 | 200 | 200 |
| `GET /login`, `POST /login` | 200 | 302 a `/users` | 302 a `/users` |
| `POST /logout` | 302 / 401 | ✅ | ✅ |
| `GET /users` | 302 / 401 | ✅ (solo lectura) | ✅ |
| `GET /users/create`, `POST /users` | 302 / 401 | 403 | ✅ |
| `GET /users/{user}/edit`, `PUT /users/{user}` | 302 / 401 | 403 | ✅ (no puede quitarse su propio rol `admin`) |
| `DELETE /users/{user}` | 302 / 401 | 403 | ✅ (no puede eliminarse a sí mismo) |

Ejemplo de verificación directa contra el servidor sin pasar por la interfaz web:

```bash
curl -i -H "Accept: application/json" http://127.0.0.1:8000/users
# HTTP/1.1 401 Unauthorized
```

## Comandos Útiles

```bash
# Ejecutar todos los tests (33 pruebas: api=1, authorization=30, welcome=2)
cargo test

# Lint y formato
cargo clippy --all-targets -- -D warnings
cargo fmt --check

# Listar rutas registradas
cargo run -- route:list
```

## Artículos del Blog

- [Desarrollo Full-Stack en Rust con Laravel for Rust: arquitectura, sesiones y autorización real](https://juredev.com/blog/2026/12/laravel-for-rust-arquitectura-sesiones-autorizacion-real/) — Parte 1: arquitectura, sesiones, políticas y transacciones en esta aplicación.
- [Testing en Laravel for Rust: HTTP, seguridad, factories y time travel sin salir de `cargo test`](https://juredev.com/blog/2026/12/testing-laravel-rust-http-seguridad-factories-time-travel-cargo-test/) — Parte 2: pruebas de integración HTTP, autorización, CSRF, factories y *time travel*.

## Recursos y Documentación

- [Laravel for Rust](https://laravel.com/rust)
- [Documentación de `laravel-rust 0.4.0`](https://docs.rs/laravel-rust/0.4.0)
- [Repositorio oficial `laravel/rust-framework`](https://github.com/laravel/rust-framework)

## Licencia

MIT License — ver [LICENSE.md](LICENSE.md).
