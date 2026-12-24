mod handlers;
mod models;

use axum::routing::{get, post};
use axum::Router;
use handlers::AppState;
use sqlx::postgres::PgPoolOptions;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;

#[tokio::main]
async fn main() {
    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set (e.g., postgres://orbynotes:pass@localhost:5432/orbynotes_sync)");
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8443".to_string());
    let rate_limit: u32 = std::env::var("ORBY_SYNC_RATE_LIMIT_PER_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(180);

    let pool = PgPoolOptions::new()
        .max_connections(16)
        .connect(&database_url)
        .await
        .expect("failed connecting to PostgreSQL sync database");

    let state = Arc::new(AppState {
        pool,
        rate_limit_per_min: rate_limit,
        rate_buckets: Mutex::new(HashMap::new()),
    });

    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/api/v1/auth/register-device", post(handlers::register_device))
        .route("/api/v1/auth/rotate-token", post(handlers::rotate_token))
        .route("/api/v1/devices", get(handlers::list_devices))
        .route("/api/v1/devices/revoke", post(handlers::revoke_device))
        .route("/api/v1/sync/push", post(handlers::push_changes))
        .route("/api/v1/sync/pull", get(handlers::pull_changes))
        .route("/api/v1/attachments/chunk", post(handlers::upload_chunk))
        .route("/api/v1/attachments/chunk/:file_sha256/:chunk_index", get(handlers::get_chunk))
        .route(
            "/api/v1/recovery/envelope",
            post(handlers::save_recovery_envelope).get(handlers::get_recovery_envelope),
        )
        .layer(RequestBodyLimitLayer::new(8 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .expect("failed binding sync server address");
    println!("OrbyNotes E2EE Sync Server listening on {}", bind_addr);
    axum::serve(listener, app).await.expect("server error");
}
