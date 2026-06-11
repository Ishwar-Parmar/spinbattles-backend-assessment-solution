use std::sync::OnceLock;
use std::time::Duration;

// Single reqwest client reused everywhere (game server + Solana RPC).
// Keeps one connection pool + timeout, no need to create a new client for each request.
static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub fn shared() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .expect("failed to build shared reqwest client")
    })
}
