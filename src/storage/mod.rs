mod engine;
mod error;
mod paths;
mod worker;

#[cfg(test)]
mod tests;

pub use engine::{
    AssetTarget, ImportPhase, ImportProgress, ImportResult, RecoveryReport, RelocationResult,
    StorageEngine, VerificationResult,
};
pub use error::StorageError;
pub use worker::{
    OperationTicket, StorageEvent, StorageOutcome, StorageWorker,
    STORAGE_COMMAND_QUEUE_CAPACITY, STORAGE_EVENT_QUEUE_CAPACITY,
};

/// Fixed allocation used by import, relocation, and verification streams.
pub const COPY_BUFFER_BYTES: usize = 1024 * 1024;
