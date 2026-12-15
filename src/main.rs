use std::env;

use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port: u16 = env::var("PORT").map_or(8080, |port| {
        port.parse().expect("PORT must be a port number")
    });
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;

    println!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, shortener::web::app()).await
}
