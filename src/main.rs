mod router;
mod models;
mod vram;


use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let app = router::build_router();

    let listener = TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Ariadne running on http://0.0.0.0:3000");

    axum::serve(listener, app).await.unwrap();
}
