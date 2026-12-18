use crate::database::insert_ping;
use crate::types::{AppState, Ping};
use aws_config::Region;
use aws_sdk_lambda::Client;
use std::sync::Arc;
/// Invokes every Lambda listed under `[[providers.aws]]` in config.toml.
pub async fn run_job(state: Arc<AppState>) {
    // Credentials come from the env (AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY).
    let shared = aws_config::load_from_env().await;

    for config in state.Probers.aws.clone() {
        let db = state.db.clone();
        // Each Lambda gets a client for its own region, since a client
        // can only invoke functions in the region it was built for.
        let client = Client::from_conf(
            aws_sdk_lambda::config::Builder::from(&shared)
                .region(Region::new(config.region.clone()))
                .build(),
        );
        tokio::spawn(async move {
            let result = client.invoke().function_name(&config.arn).send().await;

            let output = match result {
                Ok(output) => output,
                Err(e) => {
                    eprintln!("Failed to invoke {}: {:?}", config.arn, e);
                    return;
                }
            };

            let response: serde_json::Value = match output.payload {
                //wont throw an error trust
                Some(payload) => serde_json::from_slice(&payload.into_inner()).unwrap(),
                None => {
                    eprintln!("Lambda {} returned no payload", config.arn);
                    return;
                }
            };
            let ping = Ping {
                time: response["time"].as_i64().unwrap(),
                ok: response["ok"].as_bool().unwrap(),
                status: response["status"].as_i64().unwrap(),
                latency_ms: response["latency"].as_i64().unwrap(),
                region: config.region,
            };

            if let Err(e) = insert_ping(&db, ping).await {
                eprintln!("Failed to insert ping: {:?}", e);
            };
        });
    }
}
