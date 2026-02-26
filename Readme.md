# Solana Geyser gRPC Streamer

High-performance Solana Geyser plugin that streams filtered account updates from a validator to a gRPC service.

## What this project is for

- Build a production-style data pipe from Solana validator internals to downstream services.
- Filter updates early (inside plugin) to reduce network and compute overhead.
- Decouple validator hot path from external I/O via a bounded channel + async worker.
- Provide a local Docker workflow to test plugin load, streaming, and receiver behavior end-to-end.

## Target result (what success looks like)

1. Plugin compiles to `target/release/libsolana_geyser_grpc_streamer.so`.
2. `solana-test-validator` loads the plugin from `config/geyser_config.docker.json`.
3. Mock gRPC receiver starts on port `50051`.
4. Token-program account updates are observed in receiver logs (e.g. `received_updates=...`).
5. Validator keeps running (no plugin startup crash / segfault).

## Architecture

1. Validator invokes plugin hook `update_account` synchronously.
2. Plugin applies owner filter (`target_program_id`) to drop irrelevant accounts quickly.
3. Matching updates are pushed into a bounded `crossbeam_channel`.
4. Dedicated Tokio worker reads channel and sends `AccountUpdate` over gRPC.
5. Receiver ingests and logs update statistics.

## Tech stack

- Rust `cdylib` plugin
- `solana-geyser-plugin-interface` 1.18.x
- Tokio + Tonic (gRPC)
- Docker + Docker Compose
- Python mock gRPC receiver

## Prerequisites

- Docker Desktop / Docker Engine with Compose
- Ports available: `50051` (receiver), `5432` (postgres)

## Quick start (full run)

From project root:

```bash
docker compose build builder
docker compose run --rm builder
docker compose up -d postgres mock_grpc_receiver solana_validator
docker compose ps
```

Expected: all 3 runtime services are `Up`.

## End-to-end validation (force token updates)

The plugin is configured to track Token Program-owned accounts. Trigger token account changes:

```bash
docker compose exec -T solana_validator sh -lc "solana config set --url http://127.0.0.1:8899; test -f /root/.config/solana/id.json || solana-keygen new --no-bip39-passphrase -o /root/.config/solana/id.json; solana airdrop 10"
docker compose exec -T solana_validator sh -lc "spl-token create-token"
docker compose exec -T solana_validator sh -lc "spl-token create-account <TOKEN_MINT_ADDRESS>"
docker compose exec -T solana_validator sh -lc "spl-token mint <TOKEN_MINT_ADDRESS> 100 <TOKEN_ACCOUNT_ADDRESS>"
```

Check receiver output:

```bash
docker compose logs --tail=200 mock_grpc_receiver
```

You should see lines like:

```text
received_updates=2 last_slot=... last_lamports=...
```

## Plugin load checks

```bash
docker compose logs --tail=200 solana_validator
```

Or inspect latest validator ledger log for plugin-service confirmation.

## Main files

- `src/lib.rs`: FFI exports / plugin entrypoints
- `src/plugin.rs`: load/unload, filtering, sync hook handling
- `src/grpc_client.rs`: async gRPC worker and retry logic
- `src/filter.rs`: target account ownership filter
- `config/geyser_config.docker.json`: plugin runtime config for Docker network
- `mock_receiver/server.py`: mock ingestion service

## Stop / reset

```bash
docker compose down
```

If you want a fresh ledger run:

```bash
docker compose down
rm -rf .ledger
docker compose up -d postgres mock_grpc_receiver solana_validator
```

## Troubleshooting

- Plugin not loading: verify `libpath` in `config/geyser_config.docker.json` exists in container (`/workspace/...`).
- No receiver updates: ensure you generated Token Program activity (`spl-token create/mint`).
- Build dependency issues: use locked build path (`cargo build --release --locked`) as configured.
- Receiver unreachable: verify container DNS target `mock_grpc_receiver:50051` and service status.

## Interview summary (one-liner)

This project demonstrates how to stream Solana validator account updates safely and efficiently to external systems using a filtered, non-blocking, gRPC-based plugin pipeline.

## 60-second interview demo script

### Goal

Show that the validator plugin is loaded, receives Token Program account updates, and streams them to gRPC in real time.

### 1) Start services

```bash
docker compose up -d postgres mock_grpc_receiver solana_validator
docker compose ps
```

Say: "All runtime services are up, including validator and gRPC receiver."

### 2) Prove plugin is loaded

```bash
docker compose logs --tail=120 solana_validator
```

Say: "I can see `Started GeyserPluginService`, so the plugin is active inside the validator."

### 3) Trigger Token Program account updates

```bash
docker compose exec -T solana_validator sh -lc "solana config set --url http://127.0.0.1:8899; test -f /root/.config/solana/id.json || solana-keygen new --no-bip39-passphrase -o /root/.config/solana/id.json; solana airdrop 10"
docker compose exec -T solana_validator sh -lc "spl-token create-token"
docker compose exec -T solana_validator sh -lc "spl-token create-account <TOKEN_MINT_ADDRESS>"
docker compose exec -T solana_validator sh -lc "spl-token mint <TOKEN_MINT_ADDRESS> 100 <TOKEN_ACCOUNT_ADDRESS>"
```

Say: "These token operations mutate Token Program-owned accounts, which our plugin filter targets."

### 4) Show streamed result

```bash
docker compose logs --tail=200 mock_grpc_receiver
```

Expected log example:

```text
received_updates=2 last_slot=1120 last_lamports=1461600
```

Say: "This confirms end-to-end flow: validator hook -> plugin filter -> async gRPC -> receiver ingestion."
