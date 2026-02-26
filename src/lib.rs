/// -------------------------------------------------------------------------
/// FFI Entrypoint for the Solana Geyser Plugin
/// This acts as the bridge between the C++ based validator architecture 
/// and our Rust dynamic library.
/// -------------------------------------------------------------------------
use solana_geyser_plugin_interface::geyser_plugin_interface::GeyserPlugin;

mod filter;
mod grpc_client;
mod plugin;

pub use plugin::GrpcStreamerPlugin;

/// The canonical entrypoint required by the Solana Validator.
/// 
/// # Safety
/// This function is marked `unsafe` and `#[no_mangle]` because it crosses the
/// FFI boundary. The validator uses `dlsym` to find `_geyser_plugin_entrypoint`
/// and expects a raw pointer to an object implementing `GeyserPlugin`.
/// Memory leaks can occur if the host does not properly drop the plugin,
/// though the Solana validator runtime handles the lifecycle calls properly.
#[no_mangle]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn _geyser_plugin_entrypoint() -> *mut dyn GeyserPlugin {
    // Instantiate our custom plugin implementation
    let plugin = GrpcStreamerPlugin::default();
    
    // Box it to place it on the heap
    let boxed_plugin: Box<dyn GeyserPlugin> = Box::new(plugin);
    
    // Release ownership to the C FFI boundary. 
    // The validator is now responsible for its lifecycle.
    Box::into_raw(boxed_plugin)
}

#[no_mangle]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn _create_plugin() -> *mut dyn GeyserPlugin {
    create_plugin()
}

#[no_mangle]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn create_plugin() -> *mut dyn GeyserPlugin {
    _geyser_plugin_entrypoint()
}