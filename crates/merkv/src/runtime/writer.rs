//! The storage's thread (research R6): one thread per store owns the storage and does its work one job
//! at a time — a collection loaded when it opens, a batch stored and confirmed —, so a storage that
//! blocks on a slow card never holds up tokio's workers. A storage that panics fails the job it was
//! doing, as damage, and the thread goes on.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;

use tokio::sync::{mpsc, oneshot};

use crate::storage::{Batch, Loaded, Storage, StorageError, StorageOperation};

/// The jobs the thread queues before a sender waits: one per collection in flight is the most it
/// holds in practice.
const QUEUE: usize = 64;

/// One job for the storage's thread, with where its answer goes.
pub(crate) enum Job {
    /// Load a collection as it opens.
    Load { collection: [u8; 32], answer: oneshot::Sender<Result<Loaded, StorageError>> },
    /// Store a batch, answering once it is durable.
    Store { batch: Batch, answer: oneshot::Sender<Result<(), StorageError>> },
}

/// Runs `work` on the storage, a panic made the job's failure.
fn guarded<T>(operation: StorageOperation, collection: [u8; 32], work: impl FnOnce() -> Result<T, StorageError>) -> Result<T, StorageError> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
        Err(StorageError::Damaged { operation, collection: Some(collection), message: "the storage panicked".to_string() })
    })
}

/// Does each job as it comes, until every sender is gone; the storage is dropped on return.
fn serve(mut storage: Box<dyn Storage>, mut jobs: mpsc::Receiver<Job>) {
    while let Some(job) = jobs.blocking_recv() {
        match job {
            Job::Load { collection, answer } => {
                let loaded = guarded(StorageOperation::Load, collection, || storage.load(&collection));
                let _ = answer.send(loaded);
            }
            Job::Store { batch, answer } => {
                let collection = batch.collection;
                let stored = guarded(StorageOperation::Store, collection, || storage.store(batch));
                let _ = answer.send(stored);
            }
        }
    }
}

/// Starts the thread that owns `storage`, giving the sender of its jobs and what tells when the thread
/// is done: every sender gone, the storage dropped.
pub(crate) fn start(storage: Box<dyn Storage>) -> std::io::Result<(mpsc::Sender<Job>, oneshot::Receiver<()>)> {
    let (sender, jobs) = mpsc::channel(QUEUE);
    let (closed, done) = oneshot::channel();
    thread::Builder::new().name("merkv-storage".to_string()).spawn(move || {
        serve(storage, jobs);
        let _ = closed.send(());
    })?;
    Ok((sender, done))
}
