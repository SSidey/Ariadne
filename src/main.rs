mod config;
mod proxy;
mod routing;

use axum::{
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::Response,
    routing::post,
    Router,
};
use reqwest::Client;
use std::{collections::HashMap, sync::Arc};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    client: Client,
    config: Arc<config::Config>,
    alias_map: Arc<HashMap<String, String>>,
    router: Arc<routing::Router>,
}

async fn chat_completions(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Response, StatusCode> {
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;

    let requested_model = json.get("model").and_then(|v| v.as_str());

    let is_stream = json.get("stream").and_then(|v| v.as_bool()).unwrap_or(false);

    let backend_url = state
        .router
        .select(
            requested_model,
            json.get("messages").and_then(|v| v.as_array()).map(|a| a.as_slice()).unwrap_or(&[]),
            &state.alias_map,
            &state.config.server.default_model,
        )
        .ok_or(StatusCode::BAD_GATEWAY)?;

    tracing::info!(
        model = ?requested_model,
        backend = %backend_url,
        stream = is_stream,
        "routing request"
    );

    Ok(proxy::forward(&state.client, &backend_url, body, is_stream).await)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("ariadne=info".parse().unwrap()))
        .init();

    let cfg = config::Config::load("config.toml").expect("failed to load config.toml");
    let alias_map = cfg.alias_map();
    let port = cfg.server.port;
    let router = routing::Router::new(&cfg);

    let state = AppState {
        client: Client::new(),
        config: Arc::new(cfg),
        alias_map: Arc::new(alias_map),
        router: Arc::new(router),
    };

    let app = Router::new()
        .route("/v1/chat/completions", post(chat_completions))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .expect("failed to bind");

    tracing::info!("Ariadne listening on 0.0.0.0:{port}");
    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unreachable_backend_returns_502() {
        let cfg = config::Config {
            server: config::ServerConfig {
                port: 3000,
                default_model: "qwen-3b".to_string(),
            },
            models: vec![config::ModelConfig {
                alias: "qwen-3b".to_string(),
                url: "http://127.0.0.1:1".to_string(),
            }],
            routing: config::RoutingConfig::default(),
        };
        let alias_map = cfg.alias_map();
        let router = routing::Router::new(&cfg);
        let state = AppState {
            client: Client::new(),
            config: Arc::new(cfg),
            alias_map: Arc::new(alias_map),
            router: Arc::new(router),
        };
        let body = Bytes::from(r#"{"model":"qwen-3b","messages":[]}"#);
        let result = chat_completions(State(state), body).await;
        let response = result.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    }
}
