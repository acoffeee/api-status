use lambda_runtime::{Error, LambdaEvent};
use serde_json::Value;
use prober::prober;
use reqwest::Client;
/// This is the main body for the function.
/// Write your code inside it.
/// There are some code example in the following URLs:
/// - https://github.com/awslabs/aws-lambda-rust-runtime/tree/main/examples
/// - https://github.com/aws-samples/serverless-rust-demo/

pub(crate)async fn function_handler(event: LambdaEvent<Value>) -> Result<Value, Error> {
    // Extract some useful information from the request
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()?;

    let payload = &event.payload;
    let field = |key: &str| payload.get(key).and_then(Value::as_str);
    let headers: Vec<(String, String)> = payload
        .get("headers")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
        .collect();

    let request = prober::Request_Builder::new(
        field("url").unwrap_or_default().to_string(),
        field("method").unwrap_or("GET").to_string(),
        headers,
        field("body").map(str::to_string),
    )?;
    let ping_result: Value = prober(&client, request).await;
    return Ok(ping_result);
}

#[cfg(test)]
mod tests {
    use super::*;
    use lambda_runtime::{Context, LambdaEvent};

    #[tokio::test]
    async fn test_event_handler() {
        let event = LambdaEvent::new(Value::default(), Context::default());
        let response = function_handler(event).await.unwrap();
        assert_eq!((), response);
    }
}
