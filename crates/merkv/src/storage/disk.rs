//! The on-disk storage (`specs/003-storage` FR-006; `contracts/storage-format.md`): every collection of
//! a copy in one redb file, at a path the application gives. The only module that names redb
//! (constitution, Principle X).
//!
//! Each batch is one write transaction committed with immediate durability: redb writes the new pages,
//! syncs them, then writes the header that points at them and syncs again, so a crash or a power loss
//! in the middle leaves the previous state whole, and `store` returns only after both syncs. A commit or
//! a sync that fails is a failed batch. redb's lock on the file refuses a second program, and its
//! integrity check runs whenever the file opens, so a file damaged since redb last wrote it is refused
//! rather than trusted. A damaged file can make redb panic rather than fail: every call into it runs
//! under `catch_unwind`, a panic becomes [`StorageError::Damaged`], and a database that failed or
//! panicked is closed and never used again — the next call opens the file anew.
//!
//! Entries are stored as they are, signed but not secret (FR-007): whoever reads the file reads every
//! key and value. Secrecy at rest is the application's or the medium's.

use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use redb::{Builder, Database, DatabaseError, Durability, ReadableDatabase, ReadableTable, TableDefinition, TableError};

use super::{Batch, Loaded, Storage, StorageError, StorageOperation};
use crate::entry::Stamp;
use crate::hex;

/// The file's format version: the only one that exists.
const FORMAT_VERSION: u32 = 1;

/// The table that holds the format version.
const FORMAT: TableDefinition<&str, u32> = TableDefinition::new("merkv.format");

/// The table of the copy's clocks, one per collection.
const CLOCKS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("merkv.clocks");

/// The memory redb may use to cache pages: a collection's default bytes, not redb's default of a
/// gibibyte, which a small board does not have.
const CACHE: usize = 16 * 1024 * 1024;

/// A storage's own error, boxed as the source of a [`StorageError`].
type Cause = Box<dyn Error + Send + Sync>;

/// What opens a file as a redb database: redb's own file backend, or a test's.
type Opener = Box<dyn Fn(&Path) -> Result<Database, DatabaseError> + Send>;

/// The name of a collection's table of entries.
fn entries_table(collection: &[u8; 32]) -> String {
    format!("merkv.entries.{}", hex(collection))
}

/// The name of a collection's table of proofs.
fn proofs_table(collection: &[u8; 32]) -> String {
    format!("merkv.proofs.{}", hex(collection))
}

/// The copy's clock as it is stored: time then counter, big-endian, twelve bytes.
fn clock_bytes(clock: Stamp) -> [u8; 12] {
    let mut bytes = [0; 12];
    bytes[..8].copy_from_slice(&clock.time.to_be_bytes());
    bytes[8..].copy_from_slice(&clock.counter.to_be_bytes());
    bytes
}

/// The copy's clock read back, or none when the bytes are not twelve.
fn clock_from(bytes: &[u8]) -> Option<Stamp> {
    let time = u64::from_be_bytes(bytes.get(..8)?.try_into().ok()?);
    let counter = u32::from_be_bytes(bytes.get(8..12)?.try_into().ok()?);
    (bytes.len() == 12).then_some(Stamp { time, counter })
}

/// A proof as it is stored: each entry's encoding preceded by its length as a big-endian `u32`.
fn proof_bytes(proof: &[Vec<u8>; 2]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + proof[0].len() + proof[1].len());
    for entry in proof {
        bytes.extend_from_slice(&(entry.len() as u32).to_be_bytes());
        bytes.extend_from_slice(entry);
    }
    bytes
}

/// A proof read back, or none when its lengths do not add up to its bytes.
fn proof_from(bytes: &[u8]) -> Option<[Vec<u8>; 2]> {
    let first = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let first_end = 4usize.checked_add(first)?;
    let first_entry = bytes.get(4..first_end)?.to_vec();
    let second = u32::from_be_bytes(bytes.get(first_end..first_end + 4)?.try_into().ok()?) as usize;
    let second_end = (first_end + 4).checked_add(second)?;
    let second_entry = bytes.get(first_end + 4..second_end)?.to_vec();
    (second_end == bytes.len()).then_some([first_entry, second_entry])
}

/// The message of a panic, for the error that replaces it.
fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    match (panic.downcast_ref::<&str>(), panic.downcast_ref::<String>()) {
        (Some(message), _) => (*message).to_string(),
        (_, Some(message)) => message.clone(),
        _ => "a panic with no message".to_string(),
    }
}

/// Writes the format version into a new file, and refuses a file of another version.
fn ensure_format(db: &Database) -> Result<Result<(), u32>, Cause> {
    let mut write = db.begin_write()?;
    write.set_durability(Durability::Immediate)?;
    let found = {
        let mut table = write.open_table(FORMAT)?;
        let found = table.get("version")?.map(|version| version.value());
        if found.is_none() {
            table.insert("version", FORMAT_VERSION)?;
        }
        found
    };
    match found {
        Some(version) if version != FORMAT_VERSION => {
            write.abort()?;
            Ok(Err(version))
        }
        Some(_) => {
            write.abort()?;
            Ok(Ok(()))
        }
        None => {
            write.commit()?;
            Ok(Ok(()))
        }
    }
}

/// Reads every entry, proof and the clock of `collection`, in one read transaction.
fn read_collection(db: &Database, collection: &[u8; 32]) -> Result<Loaded, Cause> {
    let read = db.begin_read()?;
    let mut loaded = Loaded::default();
    let entries_name = entries_table(collection);
    match read.open_table(TableDefinition::<&[u8], &[u8]>::new(&entries_name)) {
        Ok(table) => {
            for item in table.iter()? {
                let (key, entry) = item?;
                loaded.entries.push((key.value().to_vec(), entry.value().to_vec()));
            }
        }
        Err(TableError::TableDoesNotExist(_)) => {}
        Err(error) => return Err(error.into()),
    }
    let proofs_name = proofs_table(collection);
    match read.open_table(TableDefinition::<u64, &[u8]>::new(&proofs_name)) {
        Ok(table) => {
            for item in table.iter()? {
                let (number, proof) = item?;
                let number = number.value();
                let proof = proof_from(proof.value()).ok_or_else(|| format!("the stored proof {number} is malformed"))?;
                loaded.proofs.push((number, proof));
            }
        }
        Err(TableError::TableDoesNotExist(_)) => {}
        Err(error) => return Err(error.into()),
    }
    match read.open_table(CLOCKS) {
        Ok(table) => {
            if let Some(clock) = table.get(&collection[..])? {
                loaded.clock = clock_from(clock.value()).ok_or("the stored clock is not twelve bytes")?;
            }
        }
        Err(TableError::TableDoesNotExist(_)) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(loaded)
}

/// Writes `batch` in one write transaction committed with immediate durability.
fn write_batch(db: &Database, batch: &Batch) -> Result<(), Cause> {
    let mut write = db.begin_write()?;
    write.set_durability(Durability::Immediate)?;
    {
        let name = entries_table(&batch.collection);
        let mut table = write.open_table(TableDefinition::<&[u8], &[u8]>::new(&name))?;
        for key in &batch.drop {
            table.remove(key.as_slice())?;
        }
        for (key, entry) in &batch.keep {
            table.insert(key.as_slice(), entry.as_slice())?;
        }
    }
    if !batch.proofs_add.is_empty() || !batch.proofs_drop.is_empty() {
        let name = proofs_table(&batch.collection);
        let mut table = write.open_table(TableDefinition::<u64, &[u8]>::new(&name))?;
        for number in &batch.proofs_drop {
            table.remove(number)?;
        }
        for (number, proof) in &batch.proofs_add {
            table.insert(number, proof_bytes(proof).as_slice())?;
        }
    }
    {
        let mut table = write.open_table(CLOCKS)?;
        table.insert(&batch.collection[..], &clock_bytes(batch.clock)[..])?;
    }
    write.commit()?;
    Ok(())
}

/// Opens the file at `path` with redb's own backend: its integrity checked, its cache bounded.
fn open_file(path: &Path) -> Result<Database, DatabaseError> {
    Builder::new().set_check_integrity_on_open(true).set_cache_size(CACHE).create(path)
}

/// Where a new file is made before it takes its name.
fn new_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    path.with_file_name(name)
}

/// Syncs the folder that holds `path`, so that a name given to a file there survives a power cut.
fn sync_folder(path: &Path) -> std::io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    std::fs::File::open(folder)?.sync_all()
}

/// A storage on disk: every collection of a copy in one redb file (FR-006).
pub struct DiskStorage {
    path: PathBuf,
    opener: Opener,
    db: Option<Database>,
}

impl DiskStorage {
    /// Closes a database — one that failed or panicked, or a new file's before it is renamed —,
    /// catching a panic of its own closing: it is not used again either way.
    fn discard(db: Database) {
        let _ = catch_unwind(AssertUnwindSafe(move || drop(db)));
    }

    /// Opens a database with the storage's opener, a panic of redb caught as damage, and the lock of
    /// another program named.
    fn open_db(path: &Path, opener: &Opener) -> Result<Database, StorageError> {
        let opened = catch_unwind(AssertUnwindSafe(|| opener(path))).map_err(|panic| StorageError::Damaged {
            operation: StorageOperation::Open,
            collection: None,
            message: panic_message(panic.as_ref()),
        })?;
        let db = opened.map_err(|error| match error {
            DatabaseError::DatabaseAlreadyOpen => StorageError::InUse { path: path.display().to_string() },
            error => StorageError::failed(StorageOperation::Open, None, error),
        })?;
        let format = catch_unwind(AssertUnwindSafe(|| ensure_format(&db))).map_err(|panic| StorageError::Damaged {
            operation: StorageOperation::Open,
            collection: None,
            message: panic_message(panic.as_ref()),
        })?;
        match format {
            Ok(Ok(())) => Ok(db),
            Ok(Err(found)) => Err(StorageError::Format { found, expected: FORMAT_VERSION }),
            Err(cause) => Err(StorageError::failed(StorageOperation::Open, None, cause)),
        }
    }

    /// Makes the file at `path` whole or not at all: made under another name, its format written
    /// and synced, then renamed into place and the folder synced. A power cut leaves no file at
    /// `path`, or a file that opens.
    fn create(path: &Path, opener: &Opener) -> Result<(), StorageError> {
        let new = new_path(path);
        let failed = |error: std::io::Error| StorageError::failed(StorageOperation::Open, None, error);
        match std::fs::remove_file(&new) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(failed(error)),
            _ => {}
        }
        let db = Self::open_db(&new, opener)?;
        Self::discard(db);
        std::fs::rename(&new, path).map_err(failed)?;
        sync_folder(path).map_err(failed)
    }

    /// The storage of the file at `path`, opened by `opener`, which makes the file first when there is
    /// none.
    fn with_opener(path: PathBuf, opener: Opener) -> Result<DiskStorage, StorageError> {
        if !path.try_exists().map_err(|error| StorageError::failed(StorageOperation::Open, None, error))? {
            Self::create(&path, &opener)?;
        }
        let db = Self::open_db(&path, &opener)?;
        Ok(DiskStorage { path, opener, db: Some(db) })
    }

    /// Opens, or creates, the file at `path`: its integrity checked; a file of another format version,
    /// or one another program has open, refused (FR-006).
    pub fn open(path: impl AsRef<Path>) -> Result<DiskStorage, StorageError> {
        Self::with_opener(path.as_ref().to_path_buf(), Box::new(open_file))
    }

    /// Runs `work` on the database — opening the file anew if the last one was discarded —, with a
    /// failure or a panic discarding the database it ran on.
    fn run<T>(
        &mut self,
        operation: StorageOperation,
        collection: &[u8; 32],
        work: impl FnOnce(&Database) -> Result<T, Cause>,
    ) -> Result<T, StorageError> {
        let db = match self.db.take() {
            Some(db) => db,
            None => Self::open_db(&self.path, &self.opener)?,
        };
        match catch_unwind(AssertUnwindSafe(|| work(&db))) {
            Ok(Ok(done)) => {
                self.db = Some(db);
                Ok(done)
            }
            Ok(Err(cause)) => {
                Self::discard(db);
                Err(StorageError::failed(operation, Some(*collection), cause))
            }
            Err(panic) => {
                Self::discard(db);
                Err(StorageError::Damaged { operation, collection: Some(*collection), message: panic_message(panic.as_ref()) })
            }
        }
    }
}

impl Storage for DiskStorage {
    /// Reads the collection's two tables and its clock.
    fn load(&mut self, collection: &[u8; 32]) -> Result<Loaded, StorageError> {
        self.run(StorageOperation::Load, collection, |db| read_collection(db, collection))
    }

    /// Writes the batch in one durable transaction.
    fn store(&mut self, batch: Batch) -> Result<(), StorageError> {
        let collection = batch.collection;
        self.run(StorageOperation::Store, &collection, |db| write_batch(db, &batch))
    }
}

impl std::fmt::Debug for DiskStorage {
    /// Names the file, and whether a database is open on it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiskStorage").field("path", &self.path).field("open", &self.db.is_some()).finish()
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::unix::fs::FileExt;
    use std::sync::{Arc, Mutex};

    use redb::{BackendError, StorageBackend};

    use super::*;
    use crate::testing::Draw;

    /// A file of the tests, in a folder of their own, removed first if a run before left it.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("merkv-disk-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        let _ = std::fs::remove_file(&path);
        path
    }

    /// A batch of the tests, numbered `n`: three keys holding `n`, and the clock at `n`.
    fn numbered(collection: [u8; 32], n: u64) -> Batch {
        let keep = (0..3u8).map(|part| (format!("batch/{n:04}/{part}").into_bytes(), n.to_be_bytes().to_vec())).collect();
        Batch { collection, keep, drop: Vec::new(), proofs_add: Vec::new(), proofs_drop: Vec::new(), clock: Stamp { time: n, counter: 0 } }
    }

    /// The numbered batches a loaded collection holds, refusing a batch half there.
    fn batches_in(loaded: &Loaded) -> u64 {
        let held = loaded.entries.len() as u64;
        assert_eq!(held % 3, 0, "a batch is half there: {held} keys");
        let count = held / 3;
        for n in 1..=count {
            for part in 0..3u8 {
                let key = format!("batch/{n:04}/{part}").into_bytes();
                assert!(loaded.entries.iter().any(|(held, value)| held == &key && value == &n.to_be_bytes()), "batch {n} is not whole");
            }
        }
        assert_eq!(loaded.clock, Stamp { time: count, counter: 0 }, "the clock and the batches disagree");
        count
    }

    /// One operation the volatile backend holds until a sync.
    #[derive(Debug, Clone)]
    enum Pending {
        Write(u64, Vec<u8>),
        Length(u64),
    }

    /// What a test asks of the power, shared between the test and the backend.
    #[derive(Debug)]
    struct Power {
        /// Operations — writes, length changes, syncs — left before the power is cut; none: never.
        left: Option<u64>,
        /// Whether the next sync reports an error, dropping what it was to write.
        fail_sync: bool,
        /// Whether the power is off: every operation fails from then on.
        off: bool,
        /// The randomness of a cut.
        draw: Draw,
    }

    /// A backend that loses power (research R10): what redb writes waits in a volatile cache until it
    /// is synced, as on an SD card; a cut lets a random part of the cache reach the file — each write
    /// whole or cut short, in any order — and nothing more.
    #[derive(Debug)]
    struct Volatile {
        file: File,
        power: Arc<Mutex<Power>>,
        /// The file as redb sees it: the durable bytes with the cache over them.
        visible: Mutex<Vec<u8>>,
        cache: Mutex<Vec<Pending>>,
    }

    /// The error of every operation once the power is off.
    fn dark() -> BackendError {
        BackendError::Io(io::Error::other("the power is off"))
    }

    impl Volatile {
        /// The backend of the file at `path`, under `power`.
        fn new(path: &Path, power: Arc<Mutex<Power>>) -> io::Result<Volatile> {
            let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
            let visible = std::fs::read(path)?;
            Ok(Volatile { file, power, visible: Mutex::new(visible), cache: Mutex::new(Vec::new()) })
        }

        /// Writes one pending operation to the file, the write cut to `keep` bytes.
        fn land(&self, pending: &Pending, keep: usize) -> io::Result<()> {
            match pending {
                Pending::Write(offset, data) => self.file.write_all_at(&data[..keep.min(data.len())], *offset),
                Pending::Length(length) => self.file.set_len(*length),
            }
        }

        /// Cuts the power: a random part of the cache lands, in a random order, each write whole or
        /// cut short; then everything fails.
        fn cut(&self, power: &mut Power) {
            let mut cache = std::mem::take(&mut *self.cache.lock().unwrap());
            for at in (1..cache.len()).rev() {
                cache.swap(at, power.draw.below(at + 1));
            }
            for pending in &cache {
                if power.draw.next().is_multiple_of(2) {
                    continue;
                }
                let keep = match pending {
                    Pending::Write(_, data) if power.draw.next().is_multiple_of(2) => power.draw.below(data.len() + 1),
                    _ => usize::MAX,
                };
                let _ = self.land(pending, keep);
            }
            power.off = true;
        }

        /// Counts one operation against the plan, cutting the power when its count runs out.
        fn tick(&self) -> Result<(), BackendError> {
            let mut power = self.power.lock().unwrap();
            if power.off {
                return Err(dark());
            }
            match power.left {
                Some(0) => {
                    self.cut(&mut power);
                    Err(dark())
                }
                Some(left) => {
                    power.left = Some(left - 1);
                    Ok(())
                }
                None => Ok(()),
            }
        }
    }

    impl StorageBackend for Volatile {
        /// The length redb sees.
        fn len(&self) -> Result<u64, BackendError> {
            Ok(self.visible.lock().unwrap().len() as u64)
        }

        /// Reads what redb sees: the cache over the file.
        fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
            let visible = self.visible.lock().unwrap();
            let start = offset as usize;
            let bytes = visible.get(start..start + out.len()).ok_or_else(|| BackendError::Io(io::ErrorKind::UnexpectedEof.into()))?;
            out.copy_from_slice(bytes);
            Ok(())
        }

        /// Changes the length in the cache.
        fn set_len(&self, length: u64) -> Result<(), BackendError> {
            self.tick()?;
            self.visible.lock().unwrap().resize(length as usize, 0);
            self.cache.lock().unwrap().push(Pending::Length(length));
            Ok(())
        }

        /// Lands the cache in the file, or — when the test asked — fails and drops it.
        fn sync_data(&self) -> Result<(), BackendError> {
            self.tick()?;
            let cache = std::mem::take(&mut *self.cache.lock().unwrap());
            let mut power = self.power.lock().unwrap();
            if power.fail_sync {
                power.fail_sync = false;
                return Err(BackendError::Io(io::Error::other("the sync failed")));
            }
            for pending in &cache {
                self.land(pending, usize::MAX).map_err(BackendError::Io)?;
            }
            self.file.sync_data().map_err(BackendError::Io)
        }

        /// Writes into the cache.
        fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
            self.tick()?;
            let mut visible = self.visible.lock().unwrap();
            let end = offset as usize + data.len();
            if visible.len() < end {
                visible.resize(end, 0);
            }
            visible[offset as usize..end].copy_from_slice(data);
            self.cache.lock().unwrap().push(Pending::Write(offset, data.to_vec()));
            Ok(())
        }
    }

    /// The storage of the file at `path` on a volatile backend under `power`.
    fn volatile(path: &Path, power: &Arc<Mutex<Power>>) -> Result<DiskStorage, StorageError> {
        let power = power.clone();
        DiskStorage::with_opener(
            path.to_path_buf(),
            Box::new(move |at: &Path| {
                let backend = Volatile::new(at, power.clone()).map_err(|error| DatabaseError::Storage(error.into()))?;
                Builder::new().set_check_integrity_on_open(true).set_cache_size(CACHE).create_with_backend(backend)
            }),
        )
    }

    /// A hundred keys stored, the storage closed and opened again: every entry read back identical,
    /// with the clock; a second storage on the open file refused (FR-006, SC-001).
    #[test]
    fn what_was_stored_survives_a_restart() {
        let path = scratch("restart.redb");
        let collection = [7; 32];
        let mut storage = DiskStorage::open(&path).unwrap();
        let keep: Vec<_> = (0..100u32).map(|n| (format!("key/{n:03}").into_bytes(), vec![n as u8; 40])).collect();
        let batch = Batch { collection, keep: keep.clone(), drop: vec![], proofs_add: vec![(4, [vec![1, 2], vec![3]])], proofs_drop: vec![], clock: Stamp { time: 99, counter: 3 } };
        storage.store(batch).unwrap();
        assert!(matches!(DiskStorage::open(&path), Err(StorageError::InUse { .. })), "a second open of the file is refused");
        drop(storage);
        let mut storage = DiskStorage::open(&path).unwrap();
        let loaded = storage.load(&collection).unwrap();
        assert_eq!(loaded.entries, keep);
        assert_eq!(loaded.proofs, vec![(4, [vec![1, 2], vec![3]])]);
        assert_eq!(loaded.clock, Stamp { time: 99, counter: 3 });
        assert_eq!(storage.load(&[8; 32]).unwrap(), Loaded::default(), "another collection is apart");
        let drop_batch = Batch { collection, keep: vec![], drop: vec![b"key/000".to_vec()], proofs_add: vec![], proofs_drop: vec![4], clock: Stamp { time: 100, counter: 0 } };
        storage.store(drop_batch).unwrap();
        let loaded = storage.load(&collection).unwrap();
        assert_eq!(loaded.entries.len(), 99);
        assert!(loaded.proofs.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// A file of another format version is refused, naming the version.
    #[test]
    fn a_file_of_another_version_is_refused() {
        let path = scratch("version.redb");
        {
            let db = open_file(&path).unwrap();
            let mut write = db.begin_write().unwrap();
            write.open_table(FORMAT).unwrap().insert("version", 2).unwrap();
            write.set_durability(Durability::Immediate).unwrap();
            write.commit().unwrap();
        }
        match DiskStorage::open(&path) {
            Err(StorageError::Format { found: 2, expected: 1 }) => {}
            other => panic!("expected the version refused, got {other:?}"),
        }
        let _ = std::fs::remove_file(&path);
    }

    /// A thousand power cuts at random points while numbered batches are stored: after each, the file
    /// opens with every confirmed batch, and no batch half there (SC-002).
    #[test]
    fn a_power_cut_leaves_every_batch_whole_or_absent() {
        let collection = [9; 32];
        let path = scratch("cuts.redb");
        for round in 0..1000u64 {
            let _ = std::fs::remove_file(&path);
            let power = Arc::new(Mutex::new(Power { left: None, fail_sync: false, off: false, draw: Draw(0xc0ffee ^ round) }));
            let cut_after = power.lock().unwrap().draw.below(240) as u64;
            power.lock().unwrap().left = Some(cut_after);
            let mut confirmed = 0;
            if let Ok(mut storage) = volatile(&path, &power) {
                for n in 1..=40 {
                    if storage.store(numbered(collection, n)).is_err() {
                        break;
                    }
                    confirmed = n;
                }
            }
            let mut storage = DiskStorage::open(&path).unwrap_or_else(|error| panic!("round {round}: the file does not open after the cut: {error}"));
            let loaded = storage.load(&collection).unwrap_or_else(|error| panic!("round {round}: {error}"));
            let held = batches_in(&loaded);
            assert!(held >= confirmed, "round {round}: {confirmed} batches confirmed, {held} held");
            assert!(held <= confirmed + 1, "round {round}: {held} batches held, more than were stored");
        }
        let _ = std::fs::remove_file(&path);
    }

    /// A failed sync fails its batch and leaves what was stored before; the next batch is stored
    /// through a database opened anew.
    #[test]
    fn a_failed_sync_is_a_failed_batch() {
        let collection = [10; 32];
        let path = scratch("sync.redb");
        let power = Arc::new(Mutex::new(Power { left: None, fail_sync: false, off: false, draw: Draw(1) }));
        let mut storage = volatile(&path, &power).unwrap();
        storage.store(numbered(collection, 1)).unwrap();
        power.lock().unwrap().fail_sync = true;
        assert!(storage.store(numbered(collection, 2)).is_err());
        assert_eq!(batches_in(&storage.load(&collection).unwrap()), 1, "the failed batch is absent");
        storage.store(numbered(collection, 2)).unwrap();
        drop(storage);
        let mut storage = DiskStorage::open(&path).unwrap();
        assert_eq!(batches_in(&storage.load(&collection).unwrap()), 2);
        let _ = std::fs::remove_file(&path);
    }
}
