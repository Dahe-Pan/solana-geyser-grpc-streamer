use crossbeam_channel::{bounded, Sender};
use log::{error, info};
use serde::Deserialize;
use solana_geyser_plugin_interface::geyser_plugin_interface::{
    GeyserPlugin, GeyserPluginError, ReplicaAccountInfoVersions, Result as PluginResult,
};
use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use crate::filter::AccountFilter;
use crate::grpc_client;

#[derive(Deserialize)]
struct PluginConfig {
    grpc_endpoint: String,
    target_program_id: String,
    channel_buffer_size: usize,
}

#[derive(Default)]
pub struct GrpcStreamerPlugin {
    // The sender channel to push synchronous updates into the async worker
    sender: Option<Sender<grpc_client::AccountUpdateMsg>>,
    // Tokio runtime handles the async gRPC networking
    tokio_runtime: Option<Arc<tokio::runtime::Runtime>>,
    // Smart Filter implementation
    filter: Option<AccountFilter>,
    // Signals the worker thread to shutdown
    shutdown_flag: Arc<AtomicBool>,
}

impl std::fmt::Debug for GrpcStreamerPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GrpcStreamerPlugin")
    }
}

impl GeyserPlugin for GrpcStreamerPlugin {
    fn name(&self) -> &'static str {
        "solana-geyser-grpc-streamer"
    }

    /// Executed once when the validator loads the `.so` library.
    fn on_load(&mut self, config_file: &str, _is_reload: bool) -> PluginResult<()> {
        info!("Loading GrpcStreamerPlugin with config: {}", config_file);

        // 1. Parse configuration
        let file = File::open(config_file).map_err(|e| GeyserPluginError::ConfigFileReadError {
            msg: e.to_string(),
        })?;
        let config: PluginConfig = serde_json::from_reader(file).map_err(|e| {
            GeyserPluginError::ConfigFileReadError {
                msg: e.to_string(),
            }
        })?;

        // 2. Initialize Bloom Filter / Smart Filter
        let filter = AccountFilter::new(&config.target_program_id).map_err(|e| {
            GeyserPluginError::Custom(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                e,
            )))
        })?;
        self.filter = Some(filter);

        // 3. Setup crossbeam channel for sync -> async offloading
        // Bounded channel creates backpressure, preventing OOM if the DB/gRPC slows down.
        let (tx, rx) = bounded(config.channel_buffer_size);
        self.sender = Some(tx);

        // 4. Initialize Tokio runtime for gRPC
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("Failed to initialize Tokio runtime");
        
        let rt = Arc::new(rt);
        self.tokio_runtime = Some(rt.clone());
        self.shutdown_flag = Arc::new(AtomicBool::new(false));

        let shutdown_flag_clone = self.shutdown_flag.clone();
        let endpoint = config.grpc_endpoint.clone();

        // 5. Spawn the dedicated worker thread
        thread::Builder::new()
            .name("GeyserGrpcWorker".to_string())
            .spawn(move || {
                rt.block_on(async move {
                    grpc_client::run_worker(rx, endpoint, shutdown_flag_clone).await;
                });
            })
            .unwrap();

        Ok(())
    }

    fn on_unload(&mut self) {
        info!("Unloading GrpcStreamerPlugin...");
        self.shutdown_flag.store(true, Ordering::SeqCst);
        self.sender.take(); // Drops the sender, closing the channel
    }

    /// Intercepts every single account change in the validator.
    /// CRUCIAL: This function blocks the validator's Banking stage.
    /// It MUST execute in O(1) time and absolutely CANNOT block on network I/O.
    fn update_account(
        &self,
        account: ReplicaAccountInfoVersions,
        slot: u64,
        is_startup: bool,
    ) -> PluginResult<()> {
        let (pubkey, owner, lamports, data) = match account {
            ReplicaAccountInfoVersions::V0_0_1(info) => {
                (info.pubkey, info.owner, info.lamports, info.data)
            }
            ReplicaAccountInfoVersions::V0_0_2(info) => {
                (info.pubkey, info.owner, info.lamports, info.data)
            }
            ReplicaAccountInfoVersions::V0_0_3(info) => {
                (info.pubkey, info.owner, info.lamports, info.data)
            }
        };

        // 1. SMART FILTERING: Check owner against our predefined target list.
        // This dramatically reduces CPU load and outbound bandwidth.
        if let Some(filter) = &self.filter {
            if !filter.is_target(owner) {
                return Ok(()); // Drop the event efficiently
            }
        }

        // 2. Package the update
        let msg = grpc_client::AccountUpdateMsg {
            pubkey: pubkey.to_vec(),
            owner: owner.to_vec(),
            lamports,
            data: data.to_vec(),
            slot,
            is_startup,
        };

        // 3. Push to the worker thread via crossbeam.
        // `try_send` ensures we never block the validator. If the buffer is full,
        // we log an error and drop the message (prefer data loss over halting the chain).
        if let Some(sender) = &self.sender {
            if let Err(e) = sender.try_send(msg) {
                error!("Geyser channel full, dropping account update: {}", e);
            }
        }

        Ok(())
    }

    fn account_data_notifications_enabled(&self) -> bool {
        true // We want the inner data of the account
    }

    fn transaction_notifications_enabled(&self) -> bool {
        false // Not needed for this specific streamer setup
    }
}