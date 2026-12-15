use std::env;

use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_owned());
    let listener =
        TcpListener::bind(("0.0.0.0", port.parse().expect("PORT must be a number"))).await?;

    println!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, shortener::web::app()).await
}
