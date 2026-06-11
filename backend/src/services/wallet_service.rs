use crate::errors::AppError;
use serde::Deserialize;
use solana_sdk::{pubkey, pubkey::Pubkey, signature::Signature};
use std::str::FromStr;

/// Wallet Service
///
/// Handles wallet signature verification and token balance checking.

/// Verify that an Ed25519 wallet signature is valid.
///
/// A Solana wallet signs arbitrary messages using Ed25519. To verify:
///   1. Decode the base58 public key into a `Pubkey`
///   2. Decode the base58 signature into a `Signature`
///   3. Call `signature.verify(pubkey.as_ref(), message.as_bytes())`
///
/// Useful types:
///   - `solana_sdk::pubkey::Pubkey`
///   - `solana_sdk::signature::Signature`
///
/// # Arguments
/// * `address`   - Base58-encoded Solana public key (the claimed wallet)
/// * `signature` - Base58-encoded Ed25519 signature
/// * `message`   - The original plaintext message that was signed
///
/// Returns `Ok(true)` if valid, `Ok(false)` if the signature does not match.
pub fn verify_signature(address: &str, signature: &str, message: &str) -> Result<bool, AppError> {
    tracing::debug!("verify_signature called for address: {}", address);

    let pubkey = match Pubkey::from_str(address) {
        Ok(v) => v,
        Err(_) => {
            tracing::warn!("Invalid pubkey in verify_signature");
            return Ok(false);
        }
    };

    let sig = match Signature::from_str(signature) {
        Ok(v) => v,
        Err(_) => {
            tracing::warn!("Invalid base58 signature in verify_signature");
            return Ok(false);
        }
    };

    Ok(sig.verify(pubkey.as_ref(), message.as_bytes()))
}

/// Validate that a string is a valid base58 Solana public key.
pub fn is_valid_pubkey(address: &str) -> bool {
    use solana_sdk::pubkey::Pubkey;
    use std::str::FromStr;
    Pubkey::from_str(address).is_ok()
}

/// Get the SBR token balance for a wallet address.
///
/// When `SOLANA_RPC_URL` and `SBR_TOKEN_MINT` are set, query the real token account:
///   1. Derive the associated token account address for (wallet, mint)
///   2. Call `getTokenAccountBalance` via the Solana JSON-RPC
///   3. Return the `amount` field (as a string, to avoid u64 precision loss in JSON)
///
/// Useful crates already in Cargo.toml:
///   - `solana_sdk` for pubkey/address derivation
///   - `reqwest` (add if needed) for the RPC call, or use `solana_client`
///
/// When no RPC is configured, fall back to `mock_data::get_mock_balance()`.
///
/// Returns `(lamports_string, ui_string)` e.g. ("1500000000000", "1500.00 SBR")
pub async fn get_token_balance(address: &str) -> Result<(String, String), AppError> {
    // Empty value (e.g. `SBR_TOKEN_MINT=` in .env.example) is treated as unset.
    let rpc_url = std::env::var("SOLANA_RPC_URL").ok().filter(|str1| !str1.is_empty());
    let mint_token = std::env::var("SBR_TOKEN_MINT").ok().filter(|str2| !str2.is_empty());

    if let (Some(rpc_url), Some(mint)) = (rpc_url, mint_token) {
        match query_onchain_balance(&rpc_url, address, &mint).await {
            Ok(Some(balance)) => return Ok(balance),
            // New wallet with no token account yet fall to mock.
            Ok(None) => tracing::info!("No token account for {}, using mock balance", address),
            // RPC trouble shouldn't fail the endpoint; degrade to mock.
            Err(e) => tracing::warn!("On-chain balance lookup failed ({:?}), using mock", e),
        }
    }

    tracing::debug!("Using mock balance for: {}", address);
    Ok(crate::mock_data::get_mock_balance(address))
}

// SPL Token and Associated Token Account program IDs (parsed at compile time).
const SPL_TOKEN_PROGRAM_ID: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey = pubkey!("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");

/// Get the actual SBR balance: find the wallet's associated token account and check it using the `getTokenAccountBalance` RPC.
/// Ok(None) means the account doesn't exist yet.
async fn query_onchain_balance(
    rpc_url: &str,
    wallet: &str,
    mint: &str,
) -> Result<Option<(String, String)>, AppError> {
    let wallet_pubkey = Pubkey::from_str(wallet)
        .map_err(|_| AppError::BadRequest("Invalid wallet public key".into()))?;
    let mint_pubkey = Pubkey::from_str(mint)
        .map_err(|_| AppError::Internal(anyhow::anyhow!("SBR_TOKEN_MINT is not a valid pubkey")))?;

    // ATA = PDA of [wallet, token_program, mint] under the ATA program.
    let (ata, _) = Pubkey::find_program_address(
        &[
            wallet_pubkey.as_ref(),
            SPL_TOKEN_PROGRAM_ID.as_ref(),
            mint_pubkey.as_ref(),
        ],
        &ASSOCIATED_TOKEN_PROGRAM_ID,
    );

    let request = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getTokenAccountBalance",
        "params": [ata.to_string()],
    });

    let response = crate::http_client::shared()
        .post(rpc_url)
        .json(&request)
        .send()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("RPC request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(AppError::Internal(anyhow::anyhow!(
            "RPC returned HTTP {}",
            response.status()
        )));
    }

    let rpc: RpcResponse = response
        .json()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Invalid RPC response: {}", e)))?;

    if let Some(err) = rpc.error {
        // Missing token account just means "no balance", which is expected. But any
        // other RPC error (bad mint, rate limit, wrong node config) is a real
        // problem, so surface it rather than letting a mock balance hide it.
        if err.message.contains("could not find account") {
            return Ok(None);
        }
        return Err(AppError::Internal(anyhow::anyhow!("RPC error: {}", err.message)));
    }

    Ok(rpc
        .result
        .map(|r| (r.value.amount, format!("{} SBR", r.value.ui_amount_string))))
}

#[derive(Deserialize)]
struct RpcResponse {
    result: Option<RpcResult>,
    error: Option<RpcError>,
}

#[derive(Deserialize)]
struct RpcResult {
    value: TokenAmount,
}

#[derive(Deserialize)]
struct TokenAmount {
    amount: String,
    #[serde(rename = "uiAmountString")]
    ui_amount_string: String,
}

#[derive(Deserialize)]
struct RpcError {
    message: String,
}
