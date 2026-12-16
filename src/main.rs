use axum::{
    Router, middleware,
    routing::{get, post},
};

mod api;
mod database;
mod types;
mod Events;
use crate::api::routes::{
    private::insert_ping::insert_ping,
    public::{pings_latest::pings_latest, pings_with_limit::pings_with_limit, root::root},
};
use database::start_db;
use dotenv::dotenv;
use serde::Deserialize;
use std::fmt::Display;
use std::str::FromStr;
use std::time::Duration;
use tokio::net::TcpListener;
use types::{AppState, Probers};
use std::sync::Arc;
use Events::scheduluer::spawn_loop;
#[tokio::main]
async fn main() {
    // Every environment variable the server reads lives here.
    // The AWS SDK reads its own (AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY,
    // AWS_REGION), so dotenv() has to run before anything else.
    dotenv().ok();
    let database_path: String = env_or("DATABASE_PATH", "pings.db".to_string());

    let config_path: String = env_or("CONFIG_PATH", "config.toml".to_string());

    let config = load_config(&config_path);
    let port = config.server.port;
    let ping_interval = config.probers.interval;
    if ping_interval == 0 {
        panic!("probers.interval in {config_path} must be at least 1 second");
    }

    let db = start_db(&database_path).await;
    let event_list = Probers { aws_lambda: false };
    let api_keys: Vec<String> = Vec::new();
    let state = AppState {
        api_keys: Arc::new(api_keys),
        db,
        Probers: Arc::new(event_list),
    };
    let beegEventLoop = spawn_loop(Duration::from_secs(ping_interval), &Arc::new(state.clone()));

    let public_endpoints = Router::new()
        .route("/pings", get(pings_with_limit))
        .route("/pings/latest", get(pings_latest));

    let private_apis = Router::new()
        .route("/insert_ping", post(insert_ping))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            api::middleware::require_api_key,
        ));

    let app = Router::new()
        .route("/", get(root))
        .nest("/public", public_endpoints)
        .nest("/private/api", private_apis)
        .with_state(state);
    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .unwrap();
    axum::serve(listener, app).await.unwrap();
}

/// Reads env var `key` and parses it, or returns `default` when it is unset.
/// Panics on a value that is set but invalid, so typos fail at startup.
fn env_or<T>(key: &str, default: T) -> T
where
    T: FromStr,
    T::Err: Display,
{
    match std::env::var(key) {
        Ok(raw) => raw
            .trim()
            .parse()
            .unwrap_or_else(|e| panic!("{key}={raw:?} is invalid: {e}")),
        Err(std::env::VarError::NotPresent) => default,
        Err(e) => panic!("{key} could not be read: {e}"),
    }
}

/// The parts of config.toml the server uses so far. Sections and keys not
/// listed here are ignored, and any key left out of the file uses its default.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Config {
    server: ServerConfig,
    probers: ProbersConfig,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct ServerConfig {
    /// Port the web server listens on.
    port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { port: 3000 }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct ProbersConfig {
    /// Seconds between probe rounds.
    interval: u64,
}

impl Default for ProbersConfig {
    fn default() -> Self {
        Self { interval: 60 }
    }
}

/// Reads config.toml, using the defaults if the file doesn't exist.
/// Panics if the file exists but isn't valid, so mistakes fail at startup.
fn load_config(path: &str) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .unwrap_or_else(|e| panic!("{path} is invalid: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("{path} not found, using default settings");
            Config::default()
        }
        Err(e) => panic!("could not read {path}: {e}"),
    }
}
