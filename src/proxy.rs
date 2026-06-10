use axum::body::Body;
use axum::http::{Response, StatusCode};
use bytes::Bytes;
use reqwest::Client;

pub async fn forward(
    client: &Client,
    backend_url: &str,
    path: &str,
    body_bytes: Bytes,
    is_stream: bool,
) -> Response<Body> {
    let url = format!(
        "{}/{}",
        backend_url.trim_end_matches('/'),
        path.trim_start_matches('/')
    );
    let result = client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(body_bytes)
        .send()
        .await;

    match result {
        Err(e) => {
            tracing::error!("Backend unreachable: {e}");
            Response::builder()
                .status(StatusCode::BAD_GATEWAY)
                .body(Body::from(format!("{{\"error\":\"backend unavailable: {e}\"}}")))
                .unwrap()
        }
        Ok(resp) => {
            let status = resp.status();
            if is_stream {
                let stream = resp.bytes_stream();
                Response::builder()
                    .status(status)
                    .header("Content-Type", "text/event-stream; charset=utf-8")
                    .header("Cache-Control", "no-cache")
                    .header("X-Accel-Buffering", "no")
                    .body(Body::from_stream(stream))
                    .unwrap()
            } else {
                match resp.bytes().await {
                    Ok(bytes) => Response::builder()
                        .status(status)
                        .header("Content-Type", "application/json")
                        .body(Body::from(bytes))
                        .unwrap(),
                    Err(e) => {
                        tracing::error!("Failed to read backend response: {e}");
                        Response::builder()
                            .status(StatusCode::BAD_GATEWAY)
                            .body(Body::from(format!("{{\"error\":\"backend read failed: {e}\"}}")))
                            .unwrap()
                    }
                }
            }
        }
    }
}
