use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::database::{AssetId, Database, ImportJob};

use super::{
    StorageError,
    engine::{
        AssetTarget, ImportProgress, ImportResult, RecoveryReport, RelocationResult, StorageEngine,
        VerificationResult,
    },
};

pub const STORAGE_COMMAND_QUEUE_CAPACITY: usize = 8;
pub const STORAGE_EVENT_QUEUE_CAPACITY: usize = 64;
pub const STORAGE_MAX_PENDING_OPERATIONS: usize = STORAGE_COMMAND_QUEUE_CAPACITY + 1;
pub const STORAGE_PROGRESS_EVENT_CAPACITY: usize =
    STORAGE_EVENT_QUEUE_CAPACITY - STORAGE_MAX_PENDING_OPERATIONS - 2;

#[derive(Debug)]
pub struct OperationTicket {
    pub id: String,
    cancellation: Arc<AtomicBool>,
}

impl OperationTicket {
    pub fn cancel(&self) {
        self.cancellation.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancellation.load(Ordering::Acquire)
    }
}

#[derive(Debug)]
pub enum StorageOutcome {
    RootConfigured(PathBuf),
    Imported(ImportResult),
    Verified(VerificationResult),
    Relocated(RelocationResult),
    Recovered(RecoveryReport),
    Trashed(PathBuf),
    ImportJob(Option<ImportJob>),
}

#[derive(Debug)]
pub enum StorageEvent {
    Ready {
        configured_root: Option<PathBuf>,
        unavailable_root: Option<PathBuf>,
    },
    Progress {
        operation_id: String,
        progress: ImportProgress,
    },
    Finished {
        operation_id: String,
        result: Result<StorageOutcome, StorageError>,
    },
    Stopped,
}

enum StorageCommand {
    ConfigureRoot {
        id: String,
        path: PathBuf,
        cancel: Arc<AtomicBool>,
    },
    Import {
        id: String,
        source: PathBuf,
        target: Option<AssetTarget>,
        cancel: Arc<AtomicBool>,
    },
    Verify {
        id: String,
        asset_id: AssetId,
        cancel: Arc<AtomicBool>,
    },
    Relocate {
        id: String,
        destination: PathBuf,
        cancel: Arc<AtomicBool>,
    },
    Recover {
        id: String,
        cancel: Arc<AtomicBool>,
    },
    Trash {
        id: String,
        asset_id: AssetId,
        cancel: Arc<AtomicBool>,
    },
    QueryImportJob {
        id: String,
        job_id: String,
        cancel: Arc<AtomicBool>,
    },
    Shutdown,
}

/// A single bounded worker owns the Database and performs every potentially slow
/// filesystem/SQLite operation away from the egui frame thread.
pub struct StorageWorker {
    sender: Option<SyncSender<StorageCommand>>,
    events: Receiver<StorageEvent>,
    active_cancellation: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    stopping: Arc<AtomicBool>,
    pending_operations: Arc<AtomicUsize>,
    queued_progress_events: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl StorageWorker {
    pub fn spawn(database: Database) -> Result<Self, StorageError> {
        let (command_sender, command_receiver) = mpsc::sync_channel(STORAGE_COMMAND_QUEUE_CAPACITY);
        let (event_sender, event_receiver) = mpsc::sync_channel(STORAGE_EVENT_QUEUE_CAPACITY);
        let (initialized_sender, initialized_receiver) = mpsc::sync_channel(1);
        let active_cancellation = Arc::new(Mutex::new(None));
        let stopping = Arc::new(AtomicBool::new(false));
        let worker_active = Arc::clone(&active_cancellation);
        let worker_stopping = Arc::clone(&stopping);
        let pending_operations = Arc::new(AtomicUsize::new(0));
        let queued_progress_events = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&queued_progress_events);

        let thread = thread::Builder::new()
            .name("shiori-storage".to_owned())
            .spawn(move || {
                let mut engine = match StorageEngine::open(database) {
                    Ok(engine) => engine,
                    Err(error) => {
                        let _ = initialized_sender.send(Err(error));
                        return;
                    }
                };

                let ready = StorageEvent::Ready {
                    configured_root: engine.configured_root().map(Path::to_path_buf),
                    unavailable_root: engine.unavailable_root().map(Path::to_path_buf),
                };
                let _ = initialized_sender.send(Ok(()));
                if event_sender.send(ready).is_err() {
                    return;
                }

                while let Ok(command) = command_receiver.recv() {
                    match command {
                        StorageCommand::Shutdown => break,
                        command => {
                            let cancellation = command_cancellation(&command);
                            if let Ok(mut active) = worker_active.lock() {
                                *active = cancellation.clone();
                            }

                            if worker_stopping.load(Ordering::Acquire) {
                                if let Some(flag) = cancellation {
                                    flag.store(true, Ordering::Release);
                                }
                            }

                            process_command(
                                &mut engine,
                                command,
                                &event_sender,
                                &worker_stopping,
                                &worker_progress,
                            );

                            if let Ok(mut active) = worker_active.lock() {
                                *active = None;
                            }
                        }
                    }

                    if worker_stopping.load(Ordering::Acquire) {
                        // Queued requests are deliberately not started during shutdown.
                        while let Ok(command) = command_receiver.try_recv() {
                            if let StorageCommand::Shutdown = command {
                                break;
                            }
                            let id = command_id(&command).to_owned();
                            let _ = event_sender.send(StorageEvent::Finished {
                                operation_id: id,
                                result: Err(StorageError::Interrupted),
                            });
                        }
                        break;
                    }
                }

                let _ = event_sender.send(StorageEvent::Stopped);
            })
            .map_err(|source| {
                StorageError::io("start storage worker thread", "shiori-storage", source)
            })?;

        match initialized_receiver.recv() {
            Ok(Ok(())) => Ok(Self {
                sender: Some(command_sender),
                events: event_receiver,
                active_cancellation,
                stopping,
                pending_operations,
                queued_progress_events,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                let _ = thread.join();
                Err(StorageError::WorkerStopped)
            }
        }
    }

    pub fn submit_configure_root(
        &self,
        path: impl Into<PathBuf>,
    ) -> Result<OperationTicket, StorageError> {
        self.submit(|id, cancel| StorageCommand::ConfigureRoot {
            id,
            path: path.into(),
            cancel,
        })
    }

    pub fn submit_import(
        &self,
        source: impl Into<PathBuf>,
        target: Option<AssetTarget>,
    ) -> Result<OperationTicket, StorageError> {
        self.submit(|id, cancel| StorageCommand::Import {
            id,
            source: source.into(),
            target,
            cancel,
        })
    }

    pub fn submit_verify(&self, asset_id: AssetId) -> Result<OperationTicket, StorageError> {
        self.submit(|id, cancel| StorageCommand::Verify {
            id,
            asset_id,
            cancel,
        })
    }

    pub fn submit_relocation(
        &self,
        destination: impl Into<PathBuf>,
    ) -> Result<OperationTicket, StorageError> {
        self.submit(|id, cancel| StorageCommand::Relocate {
            id,
            destination: destination.into(),
            cancel,
        })
    }

    pub fn submit_recovery(&self) -> Result<OperationTicket, StorageError> {
        self.submit(|id, cancel| StorageCommand::Recover { id, cancel })
    }

    pub fn submit_trash_asset(&self, asset_id: AssetId) -> Result<OperationTicket, StorageError> {
        self.submit(|id, cancel| StorageCommand::Trash {
            id,
            asset_id,
            cancel,
        })
    }

    pub fn submit_import_job_status(
        &self,
        job_id: impl Into<String>,
    ) -> Result<OperationTicket, StorageError> {
        let job_id = job_id.into();
        if job_id.trim().is_empty() || job_id.len() > 128 {
            return Err(StorageError::InvalidPath(
                "invalid import job ID".to_owned(),
            ));
        }
        self.submit(|id, cancel| StorageCommand::QueryImportJob { id, job_id, cancel })
    }

    fn submit<F>(&self, build: F) -> Result<OperationTicket, StorageError>
    where
        F: FnOnce(String, Arc<AtomicBool>) -> StorageCommand,
    {
        let sender = self.sender.as_ref().ok_or(StorageError::WorkerStopped)?;
        if self
            .pending_operations
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                (count < STORAGE_MAX_PENDING_OPERATIONS).then_some(count + 1)
            })
            .is_err()
        {
            return Err(StorageError::QueueFull);
        }
        let id = next_ticket_id();
        let cancellation = Arc::new(AtomicBool::new(false));
        let command = build(id.clone(), Arc::clone(&cancellation));
        match sender.try_send(command) {
            Ok(()) => Ok(OperationTicket { id, cancellation }),
            Err(TrySendError::Full(_)) => {
                self.pending_operations.fetch_sub(1, Ordering::AcqRel);
                Err(StorageError::QueueFull)
            }
            Err(TrySendError::Disconnected(_)) => {
                self.pending_operations.fetch_sub(1, Ordering::AcqRel);
                Err(StorageError::WorkerStopped)
            }
        }
    }

    /// Non-blocking event access. Progress is best-effort and coalesced by byte threshold;
    /// terminal results are sent to the bounded event queue.
    pub fn try_recv_event(&self) -> Option<StorageEvent> {
        match self.events.try_recv() {
            Ok(event) => {
                self.account_event_consumed(&event);
                Some(event)
            }
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => None,
        }
    }

    pub fn recv_event_timeout(&self, timeout: Duration) -> Result<StorageEvent, StorageError> {
        let event = self
            .events
            .recv_timeout(timeout)
            .map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => StorageError::Interrupted,
                mpsc::RecvTimeoutError::Disconnected => StorageError::WorkerStopped,
            })?;
        self.account_event_consumed(&event);
        Ok(event)
    }

    fn account_event_consumed(&self, event: &StorageEvent) {
        match event {
            StorageEvent::Progress { .. } => {
                self.queued_progress_events.fetch_sub(1, Ordering::AcqRel);
            }
            StorageEvent::Finished { .. } => {
                self.pending_operations.fetch_sub(1, Ordering::AcqRel);
            }
            StorageEvent::Ready { .. } | StorageEvent::Stopped => {}
        }
    }

    pub fn shutdown(mut self) {
        self.stop_and_join();
    }

    fn stop_and_join(&mut self) {
        self.stopping.store(true, Ordering::Release);
        if let Ok(active) = self.active_cancellation.lock() {
            if let Some(cancellation) = active.as_ref() {
                cancellation.store(true, Ordering::Release);
            }
        }
        if let Some(sender) = self.sender.take() {
            let _ = sender.send(StorageCommand::Shutdown);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for StorageWorker {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

fn process_command(
    engine: &mut StorageEngine,
    command: StorageCommand,
    events: &SyncSender<StorageEvent>,
    stopping: &AtomicBool,
    queued_progress_events: &AtomicUsize,
) {
    let id = command_id(&command).to_owned();
    let Some(cancellation) = command_cancellation(&command) else {
        let _ = events.send(StorageEvent::Finished {
            operation_id: id,
            result: Err(StorageError::WorkerStopped),
        });
        return;
    };
    let result = match command {
        StorageCommand::ConfigureRoot { path, .. } => {
            if cancellation.load(Ordering::Acquire) || stopping.load(Ordering::Acquire) {
                Err(StorageError::Cancelled)
            } else {
                engine
                    .configure_root(&path)
                    .map(StorageOutcome::RootConfigured)
            }
        }
        StorageCommand::Import { source, target, .. } => {
            let progress_id = id.clone();
            engine
                .import_file(&source, target, &cancellation, {
                    move |progress| {
                        send_progress_event(
                            events,
                            queued_progress_events,
                            progress_id.clone(),
                            progress,
                        );
                    }
                })
                .map(StorageOutcome::Imported)
        }
        StorageCommand::Verify { asset_id, .. } => {
            if cancellation.load(Ordering::Acquire) || stopping.load(Ordering::Acquire) {
                Err(StorageError::Cancelled)
            } else {
                engine
                    .verify_asset(asset_id, &cancellation)
                    .map(StorageOutcome::Verified)
            }
        }
        StorageCommand::Relocate { destination, .. } => {
            if cancellation.load(Ordering::Acquire) || stopping.load(Ordering::Acquire) {
                Err(StorageError::Cancelled)
            } else {
                let progress_id = id.clone();
                engine
                    .relocate_to(&destination, &cancellation, {
                        let progress_id = progress_id.clone();
                        move |progress| {
                            send_progress_event(
                                events,
                                queued_progress_events,
                                progress_id.clone(),
                                progress,
                            );
                        }
                    })
                    .map(StorageOutcome::Relocated)
            }
        }
        StorageCommand::Recover { .. } => {
            if cancellation.load(Ordering::Acquire) || stopping.load(Ordering::Acquire) {
                Err(StorageError::Cancelled)
            } else {
                let progress_id = id.clone();
                engine
                    .recover(&cancellation, {
                        let progress_id = progress_id.clone();
                        move |progress| {
                            send_progress_event(
                                events,
                                queued_progress_events,
                                progress_id.clone(),
                                progress,
                            );
                        }
                    })
                    .map(StorageOutcome::Recovered)
            }
        }
        StorageCommand::Trash { asset_id, .. } => {
            if cancellation.load(Ordering::Acquire) || stopping.load(Ordering::Acquire) {
                Err(StorageError::Cancelled)
            } else {
                engine
                    .trash_asset(asset_id, &cancellation)
                    .map(StorageOutcome::Trashed)
            }
        }
        StorageCommand::QueryImportJob { job_id, .. } => {
            if cancellation.load(Ordering::Acquire) || stopping.load(Ordering::Acquire) {
                Err(StorageError::Cancelled)
            } else {
                engine
                    .get_import_job(&job_id)
                    .map(StorageOutcome::ImportJob)
            }
        }
        StorageCommand::Shutdown => return,
    };

    let _ = events.send(StorageEvent::Finished {
        operation_id: id,
        result,
    });
}

fn command_id(command: &StorageCommand) -> &str {
    match command {
        StorageCommand::ConfigureRoot { id, .. }
        | StorageCommand::Import { id, .. }
        | StorageCommand::Verify { id, .. }
        | StorageCommand::Relocate { id, .. }
        | StorageCommand::Recover { id, .. }
        | StorageCommand::Trash { id, .. }
        | StorageCommand::QueryImportJob { id, .. } => id,
        StorageCommand::Shutdown => "shutdown",
    }
}

fn command_cancellation(command: &StorageCommand) -> Option<Arc<AtomicBool>> {
    match command {
        StorageCommand::ConfigureRoot { cancel, .. }
        | StorageCommand::Import { cancel, .. }
        | StorageCommand::Verify { cancel, .. }
        | StorageCommand::Relocate { cancel, .. }
        | StorageCommand::Recover { cancel, .. }
        | StorageCommand::Trash { cancel, .. }
        | StorageCommand::QueryImportJob { cancel, .. } => Some(Arc::clone(cancel)),
        StorageCommand::Shutdown => None,
    }
}

fn send_progress_event(
    events: &SyncSender<StorageEvent>,
    queued_progress_events: &AtomicUsize,
    operation_id: String,
    progress: ImportProgress,
) {
    if queued_progress_events
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
            (count < STORAGE_PROGRESS_EVENT_CAPACITY).then_some(count + 1)
        })
        .is_err()
    {
        return;
    }
    if events
        .try_send(StorageEvent::Progress {
            operation_id,
            progress,
        })
        .is_err()
    {
        queued_progress_events.fetch_sub(1, Ordering::AcqRel);
    }
}

fn next_ticket_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    let sequence = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    format!("worker-{:x}-{:x}", time, sequence)
}
