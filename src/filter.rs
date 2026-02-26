/// -------------------------------------------------------------------------
/// High-Performance Smart Filter
/// Filtering out unnecessary accounts at the FFI boundary saves massive 
/// bandwidth and memory costs before allocating vectors or serializing data.
/// -------------------------------------------------------------------------

pub struct AccountFilter {
    target_program_id: [u8; 32],
}

impl AccountFilter {
    /// Initializes the filter by parsing a base58 encoded Solana Public Key
    pub fn new(base58_pubkey: &str) -> Result<Self, String> {
        let decoded = bs58::decode(base58_pubkey)
            .into_vec()
            .map_err(|e| format!("Invalid Base58 string: {}", e))?;

        if decoded.len() != 32 {
            return Err("Decoded pubkey is not 32 bytes".to_string());
        }

        let mut target_program_id = [0u8; 32];
        target_program_id.copy_from_slice(&decoded);

        Ok(Self { target_program_id })
    }

    /// Extremely fast slice comparison to check if the incoming account 
    /// belongs to the Program ID we are indexing.
    #[inline(always)]
    pub fn is_target(&self, owner: &[u8]) -> bool {
        // In highly optimized setups, a Bloom Filter (e.g., using an array of u64s) 
        // would be used here if there were thousands of target program IDs.
        // Since we have one target, a direct byte slice comparison is optimal.
        self.target_program_id == owner
    }
}