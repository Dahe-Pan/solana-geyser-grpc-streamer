/// -------------------------------------------------------------------------
/// Asynchronous gRPC Client & Worker Loop
/// Powered by Tokio & Tonic to handle network requests efficiently off the
/// critical path of the Validator node.
/// -------------------------------------------------------------------------
use crossbeam_channel::Receiver;
use log::{error, info};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tonic::transport::Channel;

// Generated protobuf structs via tonic-build
pub mod geyser_pb {
    tonic::include_proto!("geyser");
}

use geyser_pb::geyser_streamer_client::GeyserStreamerClient;
use geyser_pb::AccountUpdate;

// Internal struct to pass data over the crossbeam channel
pub struct AccountUpdateMsg {
    pub pubkey: Vec<u8>,
    pub owner: Vec<u8>,
    pub lamports: u64,
    pub data: Vec<u8>,
    pub slot: u64,
    pub is_startup: bool,
}

/// The main worker loop executing within the Tokio Runtime.
/// It reads from the crossbeam channel and dispatches gRPC requests.
pub async fn run_worker(
    receiver: Receiver<AccountUpdateMsg>,
    endpoint: String,
    shutdown_flag: Arc<AtomicBool>,
) {
    info!("Starting Geyser gRPC Async Worker targeting: {}", endpoint);

    let mut client = match connect_with_retry(&endpoint).await {
        Ok(c) => c,
        Err(_) => {
            error!("Failed to connect to gRPC endpoint, shutting down worker.");
            return;
        }
    };

    // Continuous processing loop
    while !shutdown_flag.load(Ordering::Relaxed) {
        // try_recv prevents blocking the async runtime indefinitely, 
        // allowing it to check the shutdown flag frequently.
        match receiver.try_recv() {
            Ok(msg) => {
                let request = tonic::Request::new(AccountUpdate {
                    pubkey: msg.pubkey,
                    owner: msg.owner,
                    lamports: msg.lamports,
                    data: msg.data,
                    slot: msg.slot,
                    is_startup: msg.is_startup,
                });

                // Dispatch the update asynchronously
                if let Err(e) = client.send_account_update(request).await {
                    error!("gRPC Send Error: {}", e);
                    // If connection drops, attempt reconnect logic here in a production setup
                }
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {
                // Yield back to the Tokio scheduler if channel is empty
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                info!("Channel disconnected. Stopping worker.");
                break;
            }
        }
    }
}

/// Helper function to handle initial connection to the gRPC stream
async fn connect_with_retry(endpoint: &str) -> Result<GeyserStreamerClient<Channel>, ()> {
    for i in 1..=5 {
        match GeyserStreamerClient::connect(endpoint.to_string()).await {
            Ok(client) => {
                info!("Successfully connected to gRPC endpoint.");
                return Ok(client);
            }
            Err(e) => {
                error!("gRPC connection attempt {} failed: {}", i, e);
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
    Err(())
}