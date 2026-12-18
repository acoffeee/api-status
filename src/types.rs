use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio_rusqlite::rusqlite;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaasConfig {
    pub provider: String,
    pub arn: String,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Region {
    pub region: String,
}

#[derive(Debug, Deserialize)]
pub struct PingsWithLimitParams {
    pub limit: Option<u32>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiKey {
    pub key: String,
    pub region: String,
    pub label: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ping {
    pub ok: bool,
    pub status: i64, // 0 = no response
    pub latency_ms: i64,
    pub region: String,
    // TODO: Implement Jiff for date time
    pub time: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct vps_config {
    pub api_key: String,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponsePing {
    pub success: bool,
    // A VPS would use this to determine when to ping again,
    // but FaaS doesn't use this.
    pub time_to_next_ping: u64,
}

#[derive(Clone)]
pub struct AppState {
    pub api_keys: Arc<Vec<String>>,
    pub db: Db,
    pub Probers: Arc<Probers>,
}

pub type Db = tokio_rusqlite::Connection;

pub type DbResult<T> = Result<T, tokio_rusqlite::Error<rusqlite::Error>>;
/// The `[providers]` section of config.toml: every prober the server triggers.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Probers {
    /// One entry per `[[providers.aws]]` block.
    pub aws: Vec<AwsLambda>,
    //cloudflare_workers, google_cloud_functions, microsoft_azura_functions,
    //deno_deploy, oracle, socks5
}

/// A Lambda function to invoke, from a `[[providers.aws]]` block.
#[derive(Debug, Clone, Deserialize)]
pub struct AwsLambda {
    /// AWS region the function lives in, e.g. "us-east-1".
    pub region: String,
    /// The function's ARN.
    pub arn: String,
}
