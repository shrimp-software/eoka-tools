use crate::downloads::durable::{self, Unsettled};
use anyhow::{anyhow, Context, Result};
use eoka_protocol::{ActionOutcome, OperationRecord, OperationState};
use fs2::FileExt;
use hmac::{Hmac, KeyInit, Mac};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::Sha256;
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};

const EXPIRE_AFTER_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const FORGET_AFTER_MS: u64 = 90 * 24 * 60 * 60 * 1000;
const EXPIRE_BATCH: usize = 1000;

const EXPIRABLE: &str = "SELECT id,record FROM operations
     WHERE state IN ('finished','interrupted') AND finished < ? LIMIT ?";

#[cfg(test)]
type OnSync = Arc<dyn Fn(&Path) -> std::io::Result<()> + Send + Sync>;

pub struct Store {
    pub(crate) connection: Mutex<Connection>,
    pub runtime: String,
    key: Vec<u8>,
    directory: PathBuf,
    last_recovery: Mutex<std::time::Instant>,
    write_ahead_log: File,
    committed: AtomicU64,
    synced: Mutex<u64>,
    log_lost_writes: AtomicBool,
    #[cfg(test)]
    on_sync: Mutex<Option<OnSync>>,
    _lock: File,
}

pub fn timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or_else(
            |_| Default::default(),
            |v| v.as_millis().min(u128::from(u64::MAX)) as u64,
        )
}

#[derive(Debug)]
pub struct OperationIdConflict;

impl std::fmt::Display for OperationIdConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("operation_id_conflict: ID is already bound to different arguments")
    }
}

impl std::error::Error for OperationIdConflict {}

pub fn state_directory() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os(eoka_protocol::env::STATE_DIR) {
        return Ok(path.into());
    }
    if let Some(path) = std::env::var_os("XDG_STATE_HOME") {
        return Ok(PathBuf::from(path).join("eoka"));
    }
    #[cfg(windows)]
    if let Some(path) = std::env::var_os("LOCALAPPDATA") {
        return Ok(PathBuf::from(path).join("eoka"));
    }
    let home = std::env::var_os("HOME")
        .ok_or_else(|| anyhow!("EOKA_STATE_DIR or HOME is required for durable operations"))?;
    #[cfg(target_os = "macos")]
    let suffix = "Library/Application Support/eoka";
    #[cfg(not(target_os = "macos"))]
    let suffix = ".local/state/eoka";
    Ok(PathBuf::from(home).join(suffix))
}

pub(crate) fn private_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(anyhow!("State lock must be a regular file"));
    }
    Ok(file)
}

impl Store {
    pub async fn open(path: PathBuf) -> Result<Arc<Self>> {
        tokio::task::spawn_blocking(move || Self::open_sync(&path)).await?
    }

    #[cfg_attr(unix, expect(unsafe_code, reason = "geteuid has no preconditions"))]
    fn open_sync(path: &Path) -> Result<Arc<Self>> {
        crate::file_policy::create_private_dir(path)?;
        let metadata = std::fs::symlink_metadata(path)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(anyhow!("State directory must be a real directory"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            if metadata.uid() != unsafe { libc::geteuid() } {
                return Err(anyhow!("State directory belongs to another user"));
            }
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
        }
        let setup_lock = private_file(&path.join("store.lock"))?;
        setup_lock.lock_exclusive()?;
        let db_path = path.join("operations.sqlite3");
        drop(private_file(&db_path)?);
        let mut connection = Connection::open(db_path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=FULL;
             CREATE TABLE IF NOT EXISTS secrets (id INTEGER PRIMARY KEY, key BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS operations (
                 id TEXT PRIMARY KEY, digest BLOB NOT NULL, runtime TEXT NOT NULL,
                 state TEXT NOT NULL, started INTEGER NOT NULL, finished INTEGER,
                 record TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS operations_started ON operations(started);
             CREATE INDEX IF NOT EXISTS operations_state ON operations(state,finished);
             CREATE TABLE IF NOT EXISTS download_records (
                 id TEXT PRIMARY KEY, runtime TEXT NOT NULL, record TEXT NOT NULL, evidence TEXT
             );",
        )?;
        durable::create_indexes(&connection)?;
        let key = if let Some(key) = connection
            .query_row("SELECT key FROM secrets WHERE id=1", [], |row| row.get(0))
            .optional()?
        {
            key
        } else {
            let key = [
                uuid::Uuid::new_v4().as_bytes().as_slice(),
                uuid::Uuid::new_v4().as_bytes().as_slice(),
            ]
            .concat();
            connection.execute("INSERT INTO secrets(id,key) VALUES(1,?)", [&key])?;
            key
        };
        let runtime = uuid::Uuid::new_v4().to_string();
        let runtime_lock = private_file(&path.join(format!("runtime-{runtime}.lock")))?;
        runtime_lock.lock_exclusive()?;
        recover_abandoned(&mut connection, path, &runtime, Unsettled::FailedWithFile)?;
        recover_abandoned(&mut connection, path, &runtime, Unsettled::Unfinished)?;
        remove_dead_runtime_locks(path, &runtime)?;
        expire(&mut connection, timestamp().saturating_sub(EXPIRE_AFTER_MS))?;
        connection.execute(
            "DELETE FROM operations WHERE state='expired' AND finished < ?",
            [timestamp().saturating_sub(FORGET_AFTER_MS)],
        )?;
        #[cfg(unix)]
        File::open(path)?.sync_all()?;
        let write_ahead_log = private_file(&path.join("operations.sqlite3-wal"))?;
        Ok(Arc::new(Self {
            connection: Mutex::new(connection),
            runtime,
            key,
            _lock: runtime_lock,
            directory: path.into(),
            last_recovery: Mutex::new(std::time::Instant::now()),
            write_ahead_log,
            committed: AtomicU64::new(0),
            synced: Mutex::new(0),
            log_lost_writes: AtomicBool::new(false),
            #[cfg(test)]
            on_sync: Mutex::new(None),
        }))
    }

    pub async fn run<T: Send + 'static>(
        self: &Arc<Self>,
        f: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || f(&mut *store.connection()?)).await?
    }

    pub fn connection(&self) -> Result<MutexGuard<'_, Connection>> {
        let connection = self.lock_connection()?;
        if self.log_lost_writes.load(Ordering::Acquire) {
            self.move_log_into_database(&connection)?;
        }
        Ok(connection)
    }

    fn lock_connection(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection
            .lock()
            .map_err(|_| anyhow!("Operation store unavailable"))
    }

    fn commit_unsynced<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        self.without_sync(&mut *self.connection()?, f)
    }

    fn without_sync<T>(
        &self,
        connection: &mut Connection,
        f: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<T> {
        let before = connection.total_changes();
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        let result = f(connection);
        if connection.total_changes() != before {
            self.committed.fetch_add(1, Ordering::AcqRel);
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        result
    }

    fn sync_before_answering(&self, record: &OperationRecord) -> Result<()> {
        let committed = self.committed.load(Ordering::Acquire);
        let mut synced = crate::sync::lock(&self.synced);
        if record.runtime_id == self.runtime && *synced >= committed {
            return Ok(());
        }
        let reached = self.committed.load(Ordering::Acquire);
        if self.log_lost_writes.load(Ordering::Acquire) {
            drop(self.connection()?);
        } else if let Err(error) = self.sync_log() {
            self.log_lost_writes.store(true, Ordering::Release);
            drop(self.connection().with_context(|| error.to_string())?);
        }
        *synced = reached;
        Ok(())
    }

    fn sync_log(&self) -> std::io::Result<()> {
        #[cfg(test)]
        self.observe_sync()?;
        sync_file(&self.write_ahead_log)
    }

    #[cfg(test)]
    fn observe_sync(&self) -> std::io::Result<()> {
        let on_sync = crate::sync::lock(&self.on_sync).clone();
        on_sync.map_or(Ok(()), |on_sync| on_sync(&self.directory))
    }

    fn move_log_into_database(&self, connection: &Connection) -> Result<()> {
        #[cfg(test)]
        self.observe_sync()?;
        let checkpoint = || {
            connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                row.get::<_, bool>(0)
            })
        };
        let busy = checkpoint().or_else(|_| checkpoint())?;
        if busy {
            return Err(anyhow!(
                "Operation store is in use and cannot be repaired after a failed disk write"
            ));
        }
        self.log_lost_writes.store(false, Ordering::Release);
        Ok(())
    }

    fn withdraw(&self, record: &OperationRecord) -> Result<()> {
        let mut connection = self.lock_connection()?;
        self.without_sync(&mut connection, |connection| {
            connection.execute("DELETE FROM operations WHERE id=?", [&record.id])?;
            Ok(())
        })
    }

    pub async fn read_records(
        self: &Arc<Self>,
        f: impl FnOnce(&Connection) -> Result<Vec<OperationRecord>> + Send + 'static,
    ) -> Result<Vec<OperationRecord>> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || {
            let records = f(&*store.connection()?)?;
            let elsewhere = records
                .iter()
                .find(|record| record.runtime_id != store.runtime);
            if let Some(record) = elsewhere.or(records.first()) {
                store.sync_before_answering(record)?;
            }
            Ok(records)
        })
        .await?
    }

    pub async fn recover(self: &Arc<Self>) -> Result<()> {
        {
            let mut last = self
                .last_recovery
                .lock()
                .map_err(|_| anyhow!("Recovery clock unavailable"))?;
            if last.elapsed() < std::time::Duration::from_secs(1) {
                return Ok(());
            }
            *last = std::time::Instant::now();
        }
        let directory = self.directory.clone();
        let alive = self.runtime.clone();
        self.run(move |connection| {
            let lock = private_file(&directory.join("store.lock"))?;
            lock.lock_exclusive()?;
            recover_abandoned(connection, &directory, &alive, Unsettled::Unfinished)
        })
        .await
    }

    pub fn digest(&self, canonical: &[u8]) -> Result<Vec<u8>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).context("Invalid store key")?;
        mac.update(canonical);
        Ok(mac.finalize().into_bytes().to_vec())
    }

    pub async fn lookup(
        self: &Arc<Self>,
        id: String,
        canonical: Vec<u8>,
    ) -> Result<Option<OperationRecord>> {
        let digest = self.digest(&canonical)?;
        let records = self
            .read_records(move |connection| {
                Ok(Vec::from_iter(bound_operation(connection, &id, &digest)?))
            })
            .await?;
        Ok(records.into_iter().next())
    }

    pub async fn admit(
        self: &Arc<Self>,
        record: OperationRecord,
        canonical: Vec<u8>,
    ) -> Result<(OperationRecord, bool)> {
        let digest = self.digest(&canonical)?;
        let store = self.clone();
        tokio::task::spawn_blocking(move || {
            let (record, created) = store.commit_unsynced(|connection| {
                let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if let Some(existing) = bound_operation(&tx, &record.id, &digest)? {
                    return Ok((existing, false));
                }
                tx.execute(
                    "INSERT INTO operations(id,digest,runtime,state,started,record) VALUES(?,?,?,'running',?,?)",
                    params![record.id, digest, record.runtime_id, record.started_at_ms, serde_json::to_string(&record)?],
                )?;
                tx.commit()?;
                Ok((record, true))
            })?;
            if let Err(error) = store.sync_before_answering(&record) {
                if created {
                    if let Err(kept) = store.withdraw(&record) {
                        tracing::warn!(operation_id = %record.id, error = %kept, "Could not withdraw an operation that was not admitted");
                    }
                }
                return Err(error);
            }
            Ok((record, created))
        })
        .await?
    }

    pub async fn get(self: &Arc<Self>, id: String) -> Result<OperationRecord> {
        self.find(id.clone()).await?.ok_or_else(|| {
            anyhow!("operation_not_found: no operation with ID {id} in this session; operations list shows the recent ones")
        })
    }

    pub async fn find(self: &Arc<Self>, id: String) -> Result<Option<OperationRecord>> {
        let records = self
            .read_records(move |connection| {
                let json: Option<String> = connection
                    .query_row("SELECT record FROM operations WHERE id=?", [id], |r| {
                        r.get(0)
                    })
                    .optional()?;
                json.iter()
                    .map(|json| Ok(serde_json::from_str(json)?))
                    .collect()
            })
            .await?;
        Ok(records.into_iter().next())
    }

    pub async fn update(
        self: &Arc<Self>,
        id: String,
        f: impl FnOnce(&mut OperationRecord) + Send + 'static,
    ) -> Result<OperationRecord> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || {
            let record = store.commit_unsynced(|connection| {
                let tx = connection
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let json: String =
                    tx.query_row("SELECT record FROM operations WHERE id=?", [&id], |r| {
                        r.get(0)
                    })?;
                let mut record: OperationRecord = serde_json::from_str(&json)?;
                if matches!(record.state, OperationState::Running) {
                    f(&mut record);
                }
                let updated = serde_json::to_string(&record)?;
                if updated == json {
                    return Ok(record);
                }
                let state = match record.state {
                    OperationState::Running => "running",
                    OperationState::Finished => "finished",
                    OperationState::Interrupted => "interrupted",
                    OperationState::Expired => "expired",
                };
                tx.execute(
                    "UPDATE operations SET state=?,finished=?,record=? WHERE id=?",
                    params![state, record.finished_at_ms, updated, id],
                )?;
                tx.commit()?;
                Ok(record)
            })?;
            store.sync_before_answering(&record)?;
            Ok(record)
        })
        .await?
    }
}

#[cfg(not(target_os = "macos"))]
fn sync_file(log: &File) -> std::io::Result<()> {
    log.sync_data()
}

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "fsync on a descriptor the caller keeps open")]
fn sync_file(log: &File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    match unsafe { libc::fsync(log.as_raw_fd()) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

fn bound_operation(
    connection: &Connection,
    id: &str,
    digest: &[u8],
) -> Result<Option<OperationRecord>> {
    let prior: Option<(Vec<u8>, String)> = connection
        .query_row(
            "SELECT digest,record FROM operations WHERE id=?",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match prior {
        Some((existing, json)) if existing == digest => Ok(Some(serde_json::from_str(&json)?)),
        Some(_) => Err(OperationIdConflict.into()),
        None => Ok(None),
    }
}

fn remove_dead_runtime_locks(path: &Path, own: &str) -> Result<()> {
    let own = format!("runtime-{own}.lock");
    for entry in std::fs::read_dir(path)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let is_runtime_lock = name
            .strip_prefix("runtime-")
            .and_then(|rest| rest.strip_suffix(".lock"))
            .is_some();
        if name == own || !is_runtime_lock {
            continue;
        }
        let file = private_file(&path.join(name))?;
        if file.try_lock_exclusive().is_ok() {
            drop(file);
            match std::fs::remove_file(path.join(name)) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(error.into())
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn expire(connection: &mut Connection, cutoff: u64) -> Result<()> {
    loop {
        let expired = connection
            .prepare(EXPIRABLE)?
            .query_map(params![cutoff, EXPIRE_BATCH], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .map(|row| {
                let (id, json): (String, String) = row?;
                let mut record: OperationRecord = serde_json::from_str(&json)?;
                record.state = OperationState::Expired;
                record.target_id.clear();
                record.receipt = None;
                Ok((id, serde_json::to_string(&record)?))
            })
            .collect::<Result<Vec<_>>>()?;
        if expired.is_empty() {
            return Ok(());
        }
        let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        {
            let mut update =
                tx.prepare("UPDATE operations SET state='expired',record=? WHERE id=?")?;
            for (id, record) in expired {
                update.execute([record, id])?;
            }
        }
        tx.commit()?;
    }
}

fn abandoned_query(unsettled: Unsettled) -> String {
    format!(
        "SELECT runtime FROM operations WHERE state='running'
         UNION SELECT runtime FROM download_records WHERE {}",
        unsettled.condition()
    )
}

fn recover_abandoned(
    connection: &mut Connection,
    path: &Path,
    alive: &str,
    unsettled: Unsettled,
) -> Result<()> {
    let abandoned = connection
        .prepare(&abandoned_query(unsettled))?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for owner in abandoned.into_iter().filter(|owner| owner != alive) {
        uuid::Uuid::parse_str(&owner).context("Invalid runtime identity in store")?;
        let lock = private_file(&path.join(format!("runtime-{owner}.lock")))?;
        match lock.try_lock_exclusive() {
            Ok(()) => {
                let tx = connection
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let rows: Vec<(String, String)> = tx
                    .prepare(
                        "SELECT id,record FROM operations WHERE runtime=? AND state='running'",
                    )?
                    .query_map([&owner], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                for (id, json) in rows {
                    let mut record: OperationRecord = serde_json::from_str(&json)?;
                    record.state = OperationState::Interrupted;
                    record.outcome = if record.dispatch_intent {
                        ActionOutcome::OutcomeUnknown
                    } else {
                        ActionOutcome::NotDispatched
                    };
                    record.finished_at_ms = Some(timestamp());
                    record.error_code = Some("runtime_interrupted".into());
                    tx.execute(
                        "UPDATE operations SET state='interrupted',finished=?,record=? WHERE id=?",
                        params![record.finished_at_ms, serde_json::to_string(&record)?, id],
                    )?;
                }
                tx.commit()?;
                durable::recover(connection, &owner, unsettled)?;
            }
            Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {}
            Err(e) => return Err(e.into()),
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
