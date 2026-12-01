#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use yasomi_engine::auth_service::{ServiceConfig, router};
    let config = ServiceConfig {
        client_id: std::env::var("PINTEREST_CLIENT_ID")?,
        client_secret: std::env::var("PINTEREST_CLIENT_SECRET")?,
        redirect_uri: std::env::var("PINTEREST_REDIRECT_URI")?,
    };
    if url::Url::parse(&config.redirect_uri)?.path() != "/oauth/pinterest/callback" {
        return Err("PINTEREST_REDIRECT_URI must end in /oauth/pinterest/callback".into());
    }
    let bind = std::env::var("YASOMI_AUTH_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let address: std::net::SocketAddr = bind.parse()?;
    if !address.ip().is_loopback() {
        return Err("Bind to loopback and use an HTTPS reverse proxy".into());
    }
    let listener = tokio::net::TcpListener::bind(address).await?;
    eprintln!("Yasomi optional OAuth service listening on {address}; HTTPS reverse proxy required");
    axum::serve(
        listener,
        router(config)?.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
