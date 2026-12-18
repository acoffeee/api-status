use axum::{
    Router, middleware,
    routing::{get, post},
};

mod Events;
mod api;
mod database;
mod types;
use crate::api::routes::{
    private::insert_ping::insert_ping,
    public::{pings_latest::pings_latest, pings_with_limit::pings_with_limit, root::root},
};
use Events::scheduluer::spawn_loop;
use database::start_db;
use dotenv::dotenv;
use serde::Deserialize;
use std::fmt::Display;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use toml::Table;
use types::{AppState, Probers};
#[tokio::main]
async fn main() {
    // Every environment variable the server reads lives here.
    // The AWS SDK reads its own (AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY,
    // AWS_REGION), so dotenv() has to run before anything else.
    
    //load da env
    dotenv().ok();
    let database_path: String = env_or("DATABASE_PATH", "pings.db".to_string());
    let config_path: String = env_or("CONFIG_PATH", "config.toml".to_string());
    
    // Everything else comes from config.toml, read once here.
    let config = load_config(&config_path);
    let port: u16 = config_or(&config, "server.port", 3000);
    let ping_interval: u64 = config_or(&config, "probers.interval", 60);
    if ping_interval == 0 {
        panic!("probers.interval in {config_path} must be at least 1 second");
    }
    let probers = Probers {
        aws: config_or(&config, "providers.aws", Vec::new()),
    };

    //do da innit stuff
    let db = start_db(&database_path).await;
    let api_keys: Vec<String> = Vec::new();
    let state = AppState {
        api_keys: Arc::new(api_keys),
        db,
        Probers: Arc::new(probers),
    };
    //beeg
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
    
    let listener = TcpListener::bind(("0.0.0.0", port)).await.unwrap();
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

/// Reads config.toml as a plain table. A missing file is treated as empty,
/// so every setting falls back to its default.
fn load_config(path: &str) -> Table {
    match std::fs::read_to_string(path) {
        Ok(text) => text
            .parse()
            .unwrap_or_else(|e| panic!("{path} is invalid: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("{path} not found, using default settings");
            Table::new()
        }
        Err(e) => panic!("could not read {path}: {e}"),
    }
}

/// Looks up a dotted key like "server.port" in the config, or returns
/// `default` when it isn't there. Panics if the value has the wrong type.
fn config_or<T>(config: &Table, key: &str, default: T) -> T
where
    T: for<'de> Deserialize<'de>,
{
    let mut parts = key.split('.');
    let mut value = parts.next().and_then(|first| config.get(first));
    for part in parts {
        value = value.and_then(|v| v.get(part));
    }
    match value {
        Some(v) => v
            .clone()
            .try_into()
            .unwrap_or_else(|e| panic!("{key} in config is invalid: {e}")),
        None => default,
    }
}
