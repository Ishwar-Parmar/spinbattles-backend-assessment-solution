## Test commands (for the reviewer)

```bash
# 1. Start services
cd backend && cp .env.example .env && cargo run    # terminal 1 (port 8080)
cd game-server && cargo run                          # terminal 2 (port 8081)

# 2. Mock balance (no SBR_TOKEN_MINT configured)
curl http://localhost:8080/api/wallet/9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM/balance

# 3. Real on-chain balance — set in .env, then restart the backend:
#    SOLANA_RPC_URL=https://api.mainnet-beta.solana.com
#    SBR_TOKEN_MINT=EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v
curl http://localhost:8080/api/wallet/9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM/balance

# 4. Wallet message must be exact (expect 400)
curl -X POST http://localhost:8080/api/rewards/sign -H 'Content-Type: application/json' \
  -d '{"address":"9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM","wallet_signature":"x","wallet_message":"wrong","battle_id":"battle_1"}'

# 5. Game server fast-fail — stop the game server, then:
curl http://localhost:8080/api/rewards/pending/9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM
```
