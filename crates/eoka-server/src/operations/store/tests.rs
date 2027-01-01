use super::*;
use eoka_protocol::{DownloadRecord, DownloadState};

const WAL_HEADER: usize = 32;
const FRAME_HEADER: usize = 24;

fn commits(directory: &Path) -> usize {
    let wal = std::fs::read(directory.join("operations.sqlite3-wal")).unwrap();
    let word = |at: usize| u32::from_be_bytes(wal[at..at + 4].try_into().unwrap());
    let frame = FRAME_HEADER + word(8) as usize;
    (WAL_HEADER..=wal.len() - FRAME_HEADER)
        .step_by(frame)
        .take_while(|at| word(at + 8) == word(16) && word(at + 12) == word(20))
        .filter(|at| word(at + 4) != 0)
        .count()
}

fn runtime_locks(directory: &Path) -> usize {
    std::fs::read_dir(directory)
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with("runtime-")
        })
        .count()
}

fn operation(runtime: &str, state: OperationState, finished: Option<u64>) -> OperationRecord {
    OperationRecord {
        id: uuid::Uuid::new_v4().to_string(),
        runtime_id: runtime.into(),
        target_id: "target".into(),
        action: "click".into(),
        state,
        outcome: ActionOutcome::NotDispatched,
        dispatch_intent: false,
        preparation_intent: false,
        started_at_ms: finished.unwrap_or_else(timestamp),
        finished_at_ms: finished,
        receipt: None,
        error_code: None,
        error: None,
    }
}

fn insert_operation(connection: &Connection, record: &OperationRecord, state: &str) {
    connection
        .execute(
            "INSERT INTO operations(id,digest,runtime,state,started,finished,record)
             VALUES(?,x'00',?,?,?,?,?)",
            params![
                record.id,
                record.runtime_id,
                state,
                record.started_at_ms,
                record.finished_at_ms,
                serde_json::to_string(record).unwrap()
            ],
        )
        .unwrap();
}

struct Artifact {
    record: DownloadRecord,
    evidence: Option<durable::Evidence>,
}

impl Artifact {
    fn new(root: &Path, state: DownloadState, arrived: bool) -> Self {
        let id = uuid::Uuid::new_v4().to_string();
        let staging = root.join(format!("staging-{id}"));
        std::fs::create_dir(&staging).unwrap();
        std::fs::write(staging.join("guid"), b"download").unwrap();
        let record = DownloadRecord {
            native_guid: None,
            native_complete: false,
            sha256: None,
            tab_id: "page".into(),
            state,
            output: root.join(format!("result-{id}")).to_string_lossy().into(),
            published_path: None,
            staging_path: Some(staging.to_string_lossy().into()),
            received_bytes: 8,
            total_bytes: Some(8),
            suggested_filename: None,
            source_url: None,
            created_at_ms: 1,
            updated_at_ms: 1,
            error: (state == DownloadState::Failed)
                .then(|| crate::downloads::failure("download_io_error", "Disk was full")),
            id,
        };
        let evidence = arrived.then(|| durable::Evidence {
            guid: Some("guid".into()),
            native_complete: true,
            received: 8,
            total: Some(8),
            expected: Some(8),
            ..Default::default()
        });
        Self { record, evidence }
    }

    fn insert(&self, connection: &Connection, runtime: &str) {
        connection
            .execute(
                "INSERT INTO download_records(id,runtime,record,evidence) VALUES(?,?,?,?)",
                params![
                    self.record.id,
                    runtime,
                    serde_json::to_string(&self.record).unwrap(),
                    self.evidence
                        .as_ref()
                        .map(|evidence| serde_json::to_string(evidence).unwrap())
                ],
            )
            .unwrap();
    }

    fn stored(&self, connection: &Connection) -> DownloadRecord {
        let json: String = connection
            .query_row(
                "SELECT record FROM download_records WHERE id=?",
                [&self.record.id],
                |row| row.get(0),
            )
            .unwrap();
        serde_json::from_str(&json).unwrap()
    }
}

fn dead_runtime() -> String {
    uuid::Uuid::new_v4().to_string()
}

async fn recover_now(store: &Arc<Store>) {
    *store.last_recovery.lock().unwrap() -= std::time::Duration::from_secs(2);
    store.recover().await.unwrap();
}

#[tokio::test]
async fn a_session_keeps_its_own_running_steps_after_its_lock_file_was_deleted() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let mine = operation(&store.runtime, OperationState::Running, None);
    insert_operation(&store.connection.lock().unwrap(), &mine, "running");
    std::fs::remove_file(state.join(format!("runtime-{}.lock", store.runtime))).unwrap();
    recover_now(&store).await;
    assert!(matches!(
        store.get(mine.id).await.unwrap().state,
        OperationState::Running
    ));
}

#[tokio::test]
async fn other_sessions_can_write_while_a_step_reaches_the_disk() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("state")).await.unwrap();
    *store.on_sync.lock().unwrap() = Some(Arc::new(|directory| {
        let other = Connection::open(directory.join("operations.sqlite3")).unwrap();
        other.busy_timeout(std::time::Duration::ZERO).unwrap();
        other
            .execute(
                "INSERT INTO download_records(id,runtime,record) VALUES(hex(randomblob(8)),'other','{}')",
                [],
            )
            .map_err(std::io::Error::other)?;
        Ok(())
    }));
    let step = operation(&store.runtime, OperationState::Running, None);
    let id = step.id.clone();
    store.admit(step, b"click".to_vec()).await.unwrap();
    store
        .update(id, |record| record.dispatch_intent = true)
        .await
        .unwrap();
    let written: u64 = store
        .connection
        .lock()
        .unwrap()
        .query_row("SELECT count(*) FROM download_records", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(written, 2);
}

#[tokio::test]
async fn a_step_whose_record_did_not_reach_the_disk_is_not_dispatched() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("state")).await.unwrap();
    let step = operation(&store.runtime, OperationState::Running, None);
    let id = step.id.clone();
    store.admit(step, b"click".to_vec()).await.unwrap();
    *store.on_sync.lock().unwrap() =
        Some(Arc::new(|_| Err(std::io::ErrorKind::StorageFull.into())));
    let intent = crate::operations::Intent {
        store: store.clone(),
        id,
    };
    let refused = eoka::DispatchObserver::before_dispatch(&intent, eoka::DispatchPhase::Input)
        .await
        .unwrap_err();
    assert!(refused
        .to_string()
        .contains("Could not durably record dispatch intent"));
}

#[tokio::test]
async fn downloads_still_reach_the_disk_before_their_commit_returns() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("state")).await.unwrap();
    let step = operation(&store.runtime, OperationState::Running, None);
    store.admit(step, b"click".to_vec()).await.unwrap();
    let full: u8 = store
        .connection
        .lock()
        .unwrap()
        .query_row("PRAGMA synchronous", [], |row| row.get(0))
        .unwrap();
    assert_eq!(full, 2);
}

#[tokio::test]
async fn settled_downloads_cost_recovery_no_commits_and_no_lock_files() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let settled: Vec<_> = [
        (DownloadState::Completed, true),
        (DownloadState::Canceled, false),
        (DownloadState::Failed, false),
        (DownloadState::Failed, true),
    ]
    .into_iter()
    .map(|(state, arrived)| Artifact::new(root.path(), state, arrived))
    .collect();
    {
        let connection = store.connection.lock().unwrap();
        for artifact in &settled {
            artifact.insert(&connection, &dead_runtime());
        }
    }
    let before = commits(&state);
    recover_now(&store).await;
    assert_eq!(commits(&state), before);
    assert_eq!(runtime_locks(&state), 1);
}

#[tokio::test]
async fn a_live_session_settles_what_a_dead_one_left_unfinished() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("state")).await.unwrap();
    let running = operation(&dead_runtime(), OperationState::Running, None);
    let unfinished = [
        DownloadState::Pending,
        DownloadState::Downloading,
        DownloadState::Verifying,
    ];
    let partial = unfinished.map(|state| Artifact::new(root.path(), state, false));
    let arrived = unfinished.map(|state| Artifact::new(root.path(), state, true));
    {
        let connection = store.connection.lock().unwrap();
        insert_operation(&connection, &running, "running");
        for artifact in partial.iter().chain(&arrived) {
            artifact.insert(&connection, &dead_runtime());
        }
    }
    recover_now(&store).await;
    assert!(matches!(
        store.get(running.id).await.unwrap().state,
        OperationState::Interrupted
    ));
    let connection = store.connection.lock().unwrap();
    for artifact in partial {
        let stored = artifact.stored(&connection);
        assert_eq!(stored.state, DownloadState::Failed);
        assert_eq!(stored.error.unwrap().code, "download_interrupted");
    }
    for artifact in arrived {
        assert_eq!(artifact.stored(&connection).state, DownloadState::Completed);
        assert_eq!(std::fs::read(artifact.record.output).unwrap(), b"download");
    }
}

#[tokio::test]
async fn a_failed_download_whose_file_arrived_is_rescued_when_a_store_opens() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let rescuable = Artifact::new(root.path(), DownloadState::Failed, true);
    let blocked = Artifact::new(root.path(), DownloadState::Failed, true);
    let partial = Artifact::new(root.path(), DownloadState::Failed, false);
    let live = Artifact::new(root.path(), DownloadState::Failed, true);
    std::fs::write(&blocked.record.output, b"unrelated").unwrap();
    {
        let connection = store.connection.lock().unwrap();
        for artifact in [&rescuable, &blocked, &partial] {
            artifact.insert(&connection, &dead_runtime());
        }
        live.insert(&connection, &store.runtime);
    }
    let _opened = Store::open(state).await.unwrap();
    let connection = store.connection.lock().unwrap();
    assert_eq!(
        rescuable.stored(&connection).state,
        DownloadState::Completed
    );
    assert_eq!(
        std::fs::read(&rescuable.record.output).unwrap(),
        b"download"
    );
    for untouched in [&blocked, &partial, &live] {
        assert_eq!(
            serde_json::to_value(untouched.stored(&connection)).unwrap(),
            serde_json::to_value(&untouched.record).unwrap()
        );
    }
    assert_eq!(std::fs::read(&blocked.record.output).unwrap(), b"unrelated");
}

#[tokio::test]
async fn expiry_commits_batches_instead_of_rows() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    let store = Store::open(path.into()).await.unwrap();
    let old = timestamp() - EXPIRE_AFTER_MS - 1000;
    let rows = EXPIRE_BATCH + 1;
    store
        .run(move |connection| {
            let tx = connection.transaction()?;
            for _ in 0..rows {
                let record = operation(&dead_runtime(), OperationState::Finished, Some(old));
                insert_operation(&tx, &record, "finished");
            }
            tx.commit()?;
            connection
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .map_err(Into::into)
        })
        .await
        .unwrap();
    let mut connection = store.connection.lock().unwrap();
    connection
        .pragma_update(None, "wal_autocheckpoint", 0)
        .unwrap();
    expire(&mut connection, timestamp() - EXPIRE_AFTER_MS).unwrap();
    assert_eq!(commits(path), 2);
    let expired: Vec<String> = connection
        .prepare("SELECT record FROM operations WHERE state='expired'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(expired.len(), rows);
    for json in expired {
        let record: OperationRecord = serde_json::from_str(&json).unwrap();
        assert!(matches!(record.state, OperationState::Expired));
        assert!(record.target_id.is_empty());
    }
}

#[tokio::test]
async fn a_store_without_indexes_gains_them_and_recovery_never_scans_history() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    let store = Store::open(path.into()).await.unwrap();
    let kept = operation(&dead_runtime(), OperationState::Finished, Some(timestamp()));
    {
        let connection = store.connection.lock().unwrap();
        insert_operation(&connection, &kept, "finished");
        connection
            .execute_batch(
                "DROP INDEX operations_state;
                 DROP INDEX download_records_unfinished;
                 DROP INDEX download_records_rescuable;",
            )
            .unwrap();
    }
    drop(store);
    let store = Store::open(path.into()).await.unwrap();
    assert!(matches!(
        store.get(kept.id).await.unwrap().state,
        OperationState::Finished
    ));
    let connection = store.connection.lock().unwrap();
    for query in [
        abandoned_query(Unsettled::Unfinished),
        abandoned_query(Unsettled::FailedWithFile),
        EXPIRABLE.into(),
    ] {
        let plan: Vec<String> = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
            .unwrap()
            .raw_query()
            .mapped(|row| row.get(3))
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for table in ["operations", "download_records"] {
            assert!(
                !plan.iter().any(|step| step == &format!("SCAN {table}")),
                "{plan:?}"
            );
        }
    }
}

#[tokio::test]
async fn an_update_that_changes_nothing_commits_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(directory.path().into()).await.unwrap();
    let running = operation(&store.runtime, OperationState::Running, None);
    store.admit(running.clone(), vec![]).await.unwrap();
    let before = commits(directory.path());
    let same = store.update(running.id.clone(), |_| {}).await.unwrap();
    assert_eq!(same.id, running.id);
    assert_eq!(commits(directory.path()), before);
    store
        .update(running.id, |record| record.dispatch_intent = true)
        .await
        .unwrap();
    assert_eq!(commits(directory.path()), before + 1);
}

#[tokio::test]
async fn saving_an_unchanged_download_commits_nothing() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let mut record = Artifact::new(root.path(), DownloadState::Downloading, false).record;
    let journal = durable::Journal {
        store,
        id: record.id.clone(),
    };
    journal.save(record.clone()).await.unwrap();
    let before = commits(&state);
    journal.save(record.clone()).await.unwrap();
    assert_eq!(commits(&state), before);
    record.received_bytes += 1;
    journal.save(record).await.unwrap();
    assert_eq!(commits(&state), before + 1);
    assert_eq!(journal.snapshot().await.unwrap().received_bytes, 9);
}

#[derive(Clone, Default)]
struct Disk {
    log: Arc<Mutex<Vec<u8>>>,
    failing: Arc<AtomicBool>,
}

impl Disk {
    fn under(store: &Store) -> Self {
        let disk = Self::default();
        let synced = disk.clone();
        *store.on_sync.lock().unwrap() = Some(Arc::new(move |directory| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            if synced.failing.load(Ordering::Acquire) {
                return Err(std::io::ErrorKind::StorageFull.into());
            }
            let log = std::fs::read(directory.join("operations.sqlite3-wal"))?;
            *synced.log.lock().unwrap() = log;
            Ok(())
        }));
        disk
    }

    fn holds(&self, state: &Path, answer: &OperationRecord) -> bool {
        let root = tempfile::tempdir().unwrap();
        let database = root.path().join("operations.sqlite3");
        std::fs::copy(state.join("operations.sqlite3"), &database).unwrap();
        let log = self.log.lock().unwrap().clone();
        std::fs::write(root.path().join("operations.sqlite3-wal"), log).unwrap();
        let kept = Connection::open(database).and_then(|connection| {
            connection.query_row(
                "SELECT record FROM operations WHERE id=?",
                [&answer.id],
                |row| row.get::<_, String>(0),
            )
        });
        kept.is_ok_and(|json| {
            let kept: OperationRecord = serde_json::from_str(&json).unwrap();
            matches!(answer.state, OperationState::Running)
                || matches!(kept.state, OperationState::Finished)
        })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_answer_leaves_before_its_record_is_on_the_disk() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let disk = Disk::under(&store);
    let steps: Vec<OperationRecord> = (0..8)
        .map(|_| operation(&store.runtime, OperationState::Running, None))
        .collect();
    let mut callers = tokio::task::JoinSet::new();
    for caller in 0..4 {
        let (store, disk) = (store.clone(), disk.clone());
        let (state, steps) = (state.clone(), steps.clone());
        callers.spawn(async move {
            for (turn, step) in steps.into_iter().enumerate() {
                let admitted = store.admit(step.clone(), b"click".to_vec()).await.unwrap();
                assert!(disk.holds(&state, &admitted.0), "admit {turn}");
                if caller == turn % 4 {
                    let finished = store
                        .update(step.id.clone(), |record| {
                            record.state = OperationState::Finished;
                        })
                        .await
                        .unwrap();
                    assert!(disk.holds(&state, &finished), "update {turn}");
                }
                let read = store.get(step.id.clone()).await.unwrap();
                assert!(disk.holds(&state, &read), "get {turn}");
                let replayed = store.lookup(step.id, b"click".to_vec()).await.unwrap();
                assert!(disk.holds(&state, &replayed.unwrap()), "replay {turn}");
            }
        });
    }
    while let Some(caller) = callers.join_next().await {
        caller.unwrap();
    }
}

#[tokio::test]
async fn a_record_another_session_left_unsynced_reaches_the_disk_before_it_is_answered() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let disk = Disk::under(&store);
    let killed = operation(&dead_runtime(), OperationState::Finished, Some(timestamp()));
    let other = Connection::open(state.join("operations.sqlite3")).unwrap();
    other.pragma_update(None, "synchronous", "NORMAL").unwrap();
    insert_operation(&other, &killed, "finished");
    let read = store.get(killed.id).await.unwrap();
    assert!(disk.holds(&state, &read));
}

#[tokio::test]
async fn a_step_refused_by_a_failing_disk_can_be_sent_again() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("state")).await.unwrap();
    let disk = Disk::under(&store);
    let step = operation(&store.runtime, OperationState::Running, None);
    disk.failing.store(true, Ordering::Release);
    let refused = store.admit(step.clone(), b"click".to_vec()).await;
    assert!(refused.is_err());
    disk.failing.store(false, Ordering::Release);
    let (_, created) = store.admit(step, b"click".to_vec()).await.unwrap();
    assert!(created);
}

#[tokio::test]
async fn after_a_failed_sync_the_log_moves_into_the_database_before_anything_is_answered() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let store = Store::open(state.clone()).await.unwrap();
    let disk = Disk::under(&store);
    let step = operation(&store.runtime, OperationState::Running, None);
    let id = step.id.clone();
    store.admit(step, b"click".to_vec()).await.unwrap();
    disk.failing.store(true, Ordering::Release);
    let finish = |record: &mut OperationRecord| record.state = OperationState::Finished;
    assert!(store.update(id.clone(), finish).await.is_err());
    assert!(store.get(id.clone()).await.is_err());
    assert!(store.connection().is_err());
    disk.failing.store(false, Ordering::Release);
    let read = store.get(id).await.unwrap();
    assert!(matches!(read.state, OperationState::Finished));
    let log = std::fs::metadata(state.join("operations.sqlite3-wal")).unwrap();
    assert_eq!(log.len(), 0);
}
