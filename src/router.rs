use axum::{routing::post, Json, Router};
use serde_json::Value;
use crate::models::route_request;

pub fn build_router() -> Router {
    Router::new()
        .route("/v1/chat/completions", post(chat_completions))
}

async fn chat_completions(Json(payload): Json<Value>) -> Json<Value> {
    let routed = route_request(&payload).await;

    Json(routed)
}
