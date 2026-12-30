//! Pictures given to folders (round 182): copied from a file the user
//! picks, bounded to [`SIDE`] pixels and kept as PNG in the state folder,
//! `folder-pictures/<folder id>.png`, on this computer only. Nothing here
//! is ever sent anywhere.
//!
//! A picture belongs to its folder's id, so a rename or a move keeps it,
//! and a folder removed keeps its file, so Undo of the removal finds it.
//! Setting or removing one is a step for Undo: the picture it replaced or
//! removed is kept aside in `folder-pictures/kept/` while a step can bring
//! it back, and goes once none can. Nothing is kept aside from an earlier
//! run, as Undo starts empty.
//!
//! The disk is written in order on a thread of its own, never the UI's,
//! which a quit waits for a little; a folder's file is only ever replaced
//! whole, so a quit part way leaves its old picture or its new one. What is
//! drawn is held here, so a change shows at once.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use image::ImageFormat;

/// The longest side of a picture kept, in pixels.
pub const SIDE: u32 = 512;

/// The URIs the pictures are drawn by start with this.
const SCHEME: &str = "bytes://folder-picture/";

/// Decodes the image in `bytes` (JPEG or PNG, as a playlist's cover), makes
/// it no larger than [`SIDE`] on its longer side and encodes it as PNG.
pub fn prepare(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let image = crate::playlist_cover::bounded_decode(bytes)?;
    let image = if image.width() > SIDE || image.height() > SIDE {
        image.thumbnail(SIDE, SIDE)
    } else {
        image
    };
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image.into_rgba8())
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| "Couldn't encode this image. Try another file.".to_string())?;
    Ok(png.into_inner())
}

/// Reads the file at `path` and prepares its picture.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    prepare(&crate::playlist_cover::read_bytes(path)?)
}

/// A picture read back from the disk, to draw: as it is when it is a PNG
/// no larger than [`prepare`] makes, otherwise prepared again within the
/// same bounds as a file picked (20 MB, 8192 pixels a side), so a file
/// put there by hand never makes egui decode without bounds. `None` when
/// it is no picture or can't be read.
fn usable(path: &Path) -> Option<Arc<[u8]>> {
    let bytes = crate::playlist_cover::read_bytes(path).ok()?;
    if bytes.is_empty() || bytes.len() > crate::playlist_cover::MAX_FILE {
        return None;
    }
    let small = image::guess_format(&bytes).ok() == Some(ImageFormat::Png)
        && image::ImageReader::with_format(std::io::Cursor::new(&bytes), ImageFormat::Png)
            .into_dimensions()
            .is_ok_and(|(width, height)| width <= SIDE && height <= SIDE);
    if small {
        return Some(Arc::from(bytes));
    }
    prepare(&bytes).ok().map(Arc::from)
}

/// The longest folder id a picture can be kept for, in bytes: in hex it
/// still fits a file name on every disk.
pub const LONGEST_ID: usize = 100;

/// Whether Windows keeps `stem` for a device, whatever follows it after a
/// dot: `con`, `prn`, `aux`, `nul`, `com0`–`com9` and `lpt0`–`lpt9`, in
/// any case.
fn reserved(stem: &str) -> bool {
    let stem = stem.split('.').next().unwrap_or(stem).to_ascii_lowercase();
    match stem.as_bytes() {
        b"con" | b"prn" | b"aux" | b"nul" => true,
        [b'c', b'o', b'm', digit] | [b'l', b'p', b't', digit] => digit.is_ascii_digit(),
        _ => false,
    }
}

/// The file name a folder's picture is kept under: the id itself when it
/// is plain lower-case letters, digits, `-` and `_` (as Spotify's are) and
/// no name Windows keeps for a device, otherwise `~` and its bytes in hex,
/// so no id can reach outside the folder or meet another on a disk that
/// ignores case. `None` for an id longer than [`LONGEST_ID`].
pub fn file_name(folder: &str) -> Option<String> {
    if folder.is_empty() || folder.len() > LONGEST_ID {
        return None;
    }
    let plain = !reserved(folder)
        && folder.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        });
    let stem = if plain {
        folder.to_string()
    } else {
        let hex: String = folder.bytes().map(|byte| format!("{byte:02x}")).collect();
        format!("~{hex}")
    };
    Some(format!("{stem}.png"))
}

/// The folder id a file name from [`file_name`] was made from.
fn folder_of(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".png")?;
    let folder = match stem.strip_prefix('~') {
        Some(hex) => {
            if hex.len() % 2 != 0 {
                return None;
            }
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
                .collect::<Option<Vec<u8>>>()?;
            String::from_utf8(bytes).ok()?
        }
        None => stem.to_string(),
    };
    (file_name(&folder).as_deref() == Some(name)).then_some(folder)
}

/// Whether `name` is what `fastframe_file::write` writes a picture into
/// before it takes the picture's place, `.<file name>.<process>.<count>.tmp`:
/// left behind only by a run that ended part way.
fn unfinished_write(name: &str) -> bool {
    let Some(rest) = name
        .strip_prefix('.')
        .and_then(|rest| rest.strip_suffix(".tmp"))
    else {
        return false;
    };
    let mut parts = rest.rsplitn(3, '.');
    let (Some(count), Some(process), Some(picture)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    [count, process]
        .iter()
        .all(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        && folder_of(picture).is_some()
}

/// A picture as it is drawn.
#[derive(Clone)]
struct Shown {
    uri: String,
    bytes: Arc<[u8]>,
}

/// What the disk's thread is asked to do, in order.
enum Job {
    /// Replaces a file whole: a quit part way leaves the old one.
    Write(PathBuf, Arc<[u8]>),
    /// Copies a file, if it is there, to the second path; with none there,
    /// nothing is left at the second path either. The first stays as it
    /// is, so a quit before what follows still finds it.
    Copy(PathBuf, PathBuf),
    /// Moves a file, if it is there, replacing what is at the second path.
    Move(PathBuf, PathBuf),
    Remove(PathBuf),
    RemoveAll(PathBuf),
    /// Copies a picture kept aside back to its folder's file and reads it
    /// for drawing; with none to read there, the folder's file goes and it
    /// is drawn with none.
    Restore {
        from: PathBuf,
        to: PathBuf,
        folder: String,
        token: u64,
    },
    /// Answers once everything before it is done.
    #[cfg(test)]
    Flush(mpsc::Sender<()>),
}

/// A picture read back for Undo or Redo.
struct Restored {
    folder: String,
    token: u64,
    bytes: Option<Arc<[u8]>>,
}

/// Every folder's picture, as drawn and as kept on the disk.
pub struct Pictures {
    dir: PathBuf,
    shown: HashMap<String, Shown>,
    /// Each shown picture's URI by folder id, for the views: kept up as
    /// pictures change, so a frame only takes another hold of it.
    uris: Arc<HashMap<String, String>>,
    /// The newest change to each folder's picture, so a picture read back
    /// for an earlier one never covers a later one.
    tokens: HashMap<String, u64>,
    /// Counts URIs, tokens and the files kept aside.
    next: u64,
    /// The files kept aside for Undo, by number.
    kept: BTreeSet<u64>,
    /// URIs whose pictures are no longer drawn, for egui to forget.
    stale: Vec<String>,
    jobs: Option<mpsc::Sender<Job>>,
    restored: Option<mpsc::Receiver<Restored>>,
    /// The disk's thread, waited for a little when the pictures go.
    writer: Option<std::thread::JoinHandle<()>>,
    waker: crate::backend::Waker,
}

/// How long a quit waits for the pictures still being written.
const QUIT_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// A change of a folder's picture: the numbers of the files kept aside
/// with what it had before and after, `None` for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub folder: String,
    pub before: Option<u64>,
    pub after: Option<u64>,
}

impl Pictures {
    /// The pictures kept in `dir`, read now. What an earlier run kept
    /// aside for its Undo goes, and so does any picture it was part way
    /// through writing when it ended.
    pub fn load(dir: PathBuf, waker: &crate::backend::Waker) -> Self {
        let mut pictures = Self {
            dir,
            shown: HashMap::new(),
            uris: Arc::default(),
            tokens: HashMap::new(),
            next: 0,
            kept: BTreeSet::new(),
            stale: Vec::new(),
            jobs: None,
            restored: None,
            writer: None,
            waker: waker.clone(),
        };
        let mut unfinished = Vec::new();
        for entry in std::fs::read_dir(&pictures.dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if unfinished_write(name) {
                unfinished.push(entry.path());
                continue;
            }
            let Some(folder) = folder_of(name) else {
                continue;
            };
            match usable(&entry.path()) {
                Some(bytes) => pictures.show(&folder, bytes),
                None => log::debug!("a folder's picture could not be read"),
            }
        }
        for path in unfinished {
            pictures.send(Job::Remove(path));
        }
        let kept = pictures.kept_dir();
        if kept.exists() {
            pictures.send(Job::RemoveAll(kept));
        }
        pictures
    }

    fn kept_dir(&self) -> PathBuf {
        self.dir.join("kept")
    }

    fn kept_file(&self, number: u64) -> PathBuf {
        self.kept_dir().join(format!("{number}.png"))
    }

    fn file(&self, folder: &str) -> Option<PathBuf> {
        file_name(folder).map(|name| self.dir.join(name))
    }

    /// The URI the folder's picture is drawn by, if it has one.
    pub fn uri(&self, folder: &str) -> Option<&str> {
        self.shown.get(folder).map(|shown| shown.uri.as_str())
    }

    pub fn has(&self, folder: &str) -> bool {
        self.shown.contains_key(folder)
    }

    /// Every folder's picture's URI, by folder id, for a view to draw.
    pub fn uris(&self) -> Arc<HashMap<String, String>> {
        self.uris.clone()
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Draws `bytes` as the folder's picture from the next frame.
    fn show(&mut self, folder: &str, bytes: Arc<[u8]>) {
        let uri = format!("{SCHEME}{}.png", self.number());
        Arc::make_mut(&mut self.uris).insert(folder.to_string(), uri.clone());
        if let Some(old) = self.shown.insert(folder.to_string(), Shown { uri, bytes }) {
            self.stale.push(old.uri);
        }
    }

    fn hide(&mut self, folder: &str) {
        if let Some(old) = self.shown.remove(folder) {
            Arc::make_mut(&mut self.uris).remove(folder);
            self.stale.push(old.uri);
        }
    }

    /// A change made now: whatever was being read back for the folder is
    /// no longer wanted.
    fn touch(&mut self, folder: &str) -> u64 {
        let token = self.number();
        self.tokens.insert(folder.to_string(), token);
        token
    }

    fn send(&mut self, job: Job) {
        let jobs = self.jobs.get_or_insert_with(|| {
            let (jobs, queue) = mpsc::channel::<Job>();
            let (answers, restored) = mpsc::channel();
            let waker = self.waker.clone();
            let spawned = std::thread::Builder::new()
                .name("folder-pictures".into())
                .spawn(move || work(&queue, &answers, &waker));
            match spawned {
                Ok(writer) => self.writer = Some(writer),
                Err(_) => log::warn!("could not start the folder pictures' writer"),
            }
            self.restored = Some(restored);
            jobs
        });
        let _ = jobs.send(job);
    }

    /// Makes `bytes`, a PNG from [`prepare`], the folder's picture. The
    /// change, to keep for Undo, unless the folder's id can't name a file
    /// (see [`file_name`]).
    pub fn set(&mut self, folder: &str, bytes: Vec<u8>) -> Option<Change> {
        let file = self.file(folder)?;
        let bytes: Arc<[u8]> = Arc::from(bytes);
        self.touch(folder);
        // Whatever the file holds when the disk comes to it, even a picture
        // still being read back for Undo, is copied aside first; the file
        // itself is only ever replaced whole.
        let before = self.number();
        self.kept.insert(before);
        self.send(Job::Copy(file.clone(), self.kept_file(before)));
        let after = self.number();
        self.kept.insert(after);
        self.send(Job::Write(self.kept_file(after), bytes.clone()));
        self.send(Job::Write(file, bytes.clone()));
        self.show(folder, bytes);
        Some(Change {
            folder: folder.to_string(),
            before: Some(before),
            after: Some(after),
        })
    }

    /// Takes the folder's picture away. The change, to keep for Undo, if it
    /// had one.
    pub fn remove(&mut self, folder: &str) -> Option<Change> {
        let file = self.file(folder)?;
        self.has(folder).then_some(())?;
        self.touch(folder);
        let before = self.number();
        self.kept.insert(before);
        self.send(Job::Move(file, self.kept_file(before)));
        self.hide(folder);
        Some(Change {
            folder: folder.to_string(),
            before: Some(before),
            after: None,
        })
    }

    /// Gives the folder the picture kept aside as `kept`, or none: Undo or
    /// Redo of a [`Change`]. The picture shows once it is read back; if
    /// nothing can be read there, the folder has none.
    pub fn restore(&mut self, folder: &str, kept: Option<u64>) {
        let Some(file) = self.file(folder) else {
            return;
        };
        let token = self.touch(folder);
        match kept.filter(|number| self.kept.contains(number)) {
            Some(number) => self.send(Job::Restore {
                from: self.kept_file(number),
                to: file,
                folder: folder.to_string(),
                token,
            }),
            None => {
                self.hide(folder);
                self.send(Job::Remove(file));
            }
        }
    }

    /// Lets go of the files kept aside that no step can bring back any
    /// more: those `wanted` says no to.
    pub fn keep_only(&mut self, wanted: impl Fn(u64) -> bool) {
        // Nothing is gathered while every file is still wanted.
        let gone: Vec<u64> = self
            .kept
            .iter()
            .copied()
            .filter(|number| !wanted(*number))
            .collect();
        for number in gone {
            self.kept.remove(&number);
            let file = self.kept_file(number);
            self.send(Job::Remove(file));
        }
    }

    /// Whether anything is kept aside, so the caller can skip looking.
    pub fn keeps_any(&self) -> bool {
        !self.kept.is_empty()
    }

    /// Once a frame, before anything draws: pictures read back come in,
    /// egui forgets those no longer drawn and holds those that are.
    pub fn frame(&mut self, ctx: &egui::Context) {
        let restored: Vec<Restored> = self
            .restored
            .as_ref()
            .map(|restored| restored.try_iter().collect())
            .unwrap_or_default();
        for answer in restored {
            if self.tokens.get(&answer.folder) != Some(&answer.token) {
                continue;
            }
            match answer.bytes {
                Some(bytes) => self.show(&answer.folder, bytes),
                None => self.hide(&answer.folder),
            }
        }
        for uri in self.stale.drain(..) {
            ctx.forget_image(&uri);
        }
        for shown in self.shown.values() {
            ctx.include_bytes(shown.uri.clone(), shown.bytes.clone());
        }
    }

    /// Ends the disk's thread once it has done what it was given, waiting
    /// no longer than `wait`: at quit, so a picture being written is
    /// written. A change after this starts it again.
    pub fn finish(&mut self, wait: std::time::Duration) {
        self.jobs = None;
        let Some(writer) = self.writer.take() else {
            return;
        };
        let until = std::time::Instant::now() + wait;
        while !writer.is_finished() {
            if std::time::Instant::now() >= until {
                log::warn!("folder pictures were still being written at quit");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = writer.join();
    }

    /// Waits until the disk holds every change made so far.
    #[cfg(test)]
    pub fn flush(&mut self) {
        let (done, wait) = mpsc::channel();
        self.send(Job::Flush(done));
        let _ = wait.recv_timeout(std::time::Duration::from_secs(10));
    }

    /// The files kept aside now, by number.
    #[cfg(test)]
    pub fn kept(&self) -> &BTreeSet<u64> {
        &self.kept
    }

    /// The folder's picture's bytes as drawn.
    #[cfg(test)]
    pub fn bytes(&self, folder: &str) -> Option<Arc<[u8]>> {
        self.shown.get(folder).map(|shown| shown.bytes.clone())
    }

    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// From now on the jobs wait in the queue returned, for a test to do
    /// one at a time with [`run`].
    #[cfg(test)]
    fn hold_jobs(&mut self) -> mpsc::Receiver<Job> {
        let (jobs, queue) = mpsc::channel();
        self.jobs = Some(jobs);
        queue
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        self.finish(QUIT_WAIT);
    }
}

/// The disk's thread: does each job in turn until the pictures are dropped.
fn work(
    queue: &mpsc::Receiver<Job>,
    answers: &mpsc::Sender<Restored>,
    waker: &crate::backend::Waker,
) {
    for job in queue {
        run(job, answers, waker);
    }
}

/// Does one job on the disk. Paths are never logged.
fn run(job: Job, answers: &mpsc::Sender<Restored>, waker: &crate::backend::Waker) {
    match job {
        Job::Write(path, bytes) => {
            if fastframe_file::write(&path, &bytes[..]).is_err() {
                log::warn!("a folder's picture could not be written");
            }
        }
        Job::Copy(from, to) => {
            if let Some(parent) = to.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::remove_file(&to);
            if from.exists() && std::fs::copy(&from, &to).is_err() {
                log::warn!("a folder's picture could not be kept aside");
            }
        }
        Job::Move(from, to) => {
            if let Some(parent) = to.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::remove_file(&to);
            if from.exists() && std::fs::rename(&from, &to).is_err() {
                log::warn!("a folder's picture could not be kept aside");
            }
        }
        Job::Remove(path) => {
            let _ = std::fs::remove_file(path);
        }
        Job::RemoveAll(path) => {
            let _ = std::fs::remove_dir_all(path);
        }
        Job::Restore {
            from,
            to,
            folder,
            token,
        } => {
            let bytes = usable(&from);
            match &bytes {
                Some(bytes) => {
                    if fastframe_file::write(&to, &bytes[..]).is_err() {
                        log::warn!("a folder's picture could not be written");
                    }
                }
                // Nothing to bring back: the folder has no picture, now
                // and at the next start.
                None => {
                    let _ = std::fs::remove_file(&to);
                }
            }
            let _ = answers.send(Restored {
                folder,
                token,
                bytes,
            });
            waker.wake();
        }
        #[cfg(test)]
        Job::Flush(done) => {
            let _ = done.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
        let pixels = image::RgbImage::from_pixel(width, height, image::Rgb(colour));
        let mut bytes = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spotifast-folder-pictures-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_picture_is_bounded_and_kept_as_png() {
        let big = prepare(&png(2000, 1000, [200, 30, 60])).unwrap();
        assert_eq!(image::guess_format(&big).unwrap(), ImageFormat::Png);
        let decoded = image::load_from_memory(&big).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (512, 256));
        // A small one keeps its size.
        let small = image::load_from_memory(&prepare(&png(40, 30, [1, 2, 3])).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (40, 30));
        assert!(prepare(b"not an image").is_err());
        assert!(prepare(b"GIF89a").is_err());
    }

    #[test]
    fn file_names_stay_in_the_folder_and_come_back_as_ids() {
        assert_eq!(
            file_name("0a1b2c3d4e5f6789").as_deref(),
            Some("0a1b2c3d4e5f6789.png")
        );
        assert_eq!(file_name("big1-inner").as_deref(), Some("big1-inner.png"));
        for odd in ["../x", "a/b", "A", "f1.png", "é", ".", "C:"] {
            let name = file_name(odd).unwrap();
            assert!(name.starts_with('~'), "{odd} -> {name}");
            assert!(!name.contains(['/', '\\', ':']));
            assert_eq!(folder_of(&name).as_deref(), Some(odd));
        }
        assert_eq!(file_name(""), None);
        assert_eq!(file_name(&"a".repeat(101)), None);
        assert_eq!(folder_of("f1.png").as_deref(), Some("f1"));
        // Only names this module makes are pictures.
        for other in [
            "F1.png",
            "~zz.png",
            "~6.png",
            "f1.jpg",
            "kept",
            ".f1.png.tmp",
        ] {
            assert_eq!(folder_of(other), None, "{other}");
        }
        // A write a run ended part way through is known by its name.
        assert!(unfinished_write(".f1.png.4242.7.tmp"));
        assert!(unfinished_write(".~4131.png.1.0.tmp"));
        for other in [
            ".f1.png.tmp",
            ".F1.png.1.2.tmp",
            ".f1.png.x.2.tmp",
            "f1.png.1.2.tmp",
        ] {
            assert!(!unfinished_write(other), "{other}");
        }
    }

    /// Names Windows keeps for devices, which no file can have whatever
    /// follows the dot, are kept in hex like any other odd id.
    #[test]
    fn device_names_are_never_file_names() {
        for device in [
            "con", "prn", "aux", "nul", "com1", "com9", "com0", "lpt1", "lpt9",
        ] {
            let name = file_name(device).unwrap();
            assert!(name.starts_with('~'), "{device} -> {name}");
            assert_eq!(folder_of(&name).as_deref(), Some(device));
            assert_eq!(folder_of(&format!("{device}.png")), None);
        }
        assert_eq!(file_name("con").as_deref(), Some("~636f6e.png"));
        assert!(reserved("CON") && reserved("Nul.txt") && reserved("com3.png"));
        for plain in ["cons", "com10", "lpt", "comx", "icon", "f1"] {
            assert_eq!(file_name(plain), Some(format!("{plain}.png")), "{plain}");
        }
    }

    #[test]
    fn set_remove_and_restore_keep_the_files_in_step() {
        let dir = temp("steps");
        let waker = crate::backend::Waker::default();
        let mut pictures = Pictures::load(dir.clone(), &waker);
        let red = prepare(&png(8, 8, [255, 0, 0])).unwrap();
        let blue = prepare(&png(8, 8, [0, 0, 255])).unwrap();
        let first = pictures.set("f1", red.clone()).unwrap();
        let second = pictures.set("f1", blue.clone()).unwrap();
        pictures.flush();
        assert_eq!(std::fs::read(dir.join("f1.png")).unwrap(), blue);
        // Before the first there was nothing to copy aside.
        let aside = |number: Option<u64>| dir.join("kept").join(format!("{}.png", number.unwrap()));
        assert!(!aside(first.before).exists());
        assert_eq!(std::fs::read(aside(second.before)).unwrap(), red);
        assert_eq!(pictures.kept().len(), 4);

        // Undo of the second brings the red one back, from the file aside.
        pictures.restore("f1", second.before);
        pictures.flush();
        let ctx = egui::Context::default();
        pictures.frame(&ctx);
        assert_eq!(pictures.bytes("f1").as_deref(), Some(&red[..]));
        assert_eq!(std::fs::read(dir.join("f1.png")).unwrap(), red);

        let removed = pictures.remove("f1").unwrap();
        assert!(!pictures.has("f1"));
        pictures.flush();
        assert!(!dir.join("f1.png").exists());
        // Undo of the removal.
        pictures.restore("f1", removed.before);
        pictures.flush();
        pictures.frame(&ctx);
        assert!(pictures.has("f1"));

        // A later run reads the picture and nothing aside.
        drop(pictures);
        let mut again = Pictures::load(dir.clone(), &waker);
        assert_eq!(again.bytes("f1").as_deref(), Some(&red[..]));
        again.flush();
        assert!(!dir.join("kept").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_aside_go_when_no_step_wants_them() {
        let dir = temp("aside");
        let mut pictures = Pictures::load(dir.clone(), &crate::backend::Waker::default());
        let change = pictures
            .set("f1", prepare(&png(4, 4, [9, 9, 9])).unwrap())
            .unwrap();
        let after = change.after.unwrap();
        pictures.flush();
        assert!(dir.join("kept").join(format!("{after}.png")).exists());
        pictures.keep_only(|_| false);
        pictures.flush();
        assert!(!pictures.keeps_any());
        assert!(!dir.join("kept").join(format!("{after}.png")).exists());
        // The folder's own picture stays.
        assert!(dir.join("f1.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_late_read_never_covers_a_newer_change() {
        let dir = temp("late");
        let mut pictures = Pictures::load(dir.clone(), &crate::backend::Waker::default());
        let red = prepare(&png(4, 4, [255, 0, 0])).unwrap();
        let blue = prepare(&png(4, 4, [0, 0, 255])).unwrap();
        let green = prepare(&png(4, 4, [0, 255, 0])).unwrap();
        pictures.set("f1", red);
        let second = pictures.set("f1", blue).unwrap();
        // Undo asks for the red one back, then a new picture comes first.
        pictures.restore("f1", second.before);
        pictures.set("f1", green.clone());
        pictures.flush();
        pictures.frame(&egui::Context::default());
        assert_eq!(pictures.bytes("f1").as_deref(), Some(&green[..]));
        assert_eq!(std::fs::read(dir.join("f1.png")).unwrap(), green);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A quit at any point of setting a picture leaves the folder's file
    /// whole, the old picture or the new, and a later run shows it.
    #[test]
    fn a_quit_while_a_picture_is_written_keeps_the_old_one() {
        let dir = temp("quit");
        let waker = crate::backend::Waker::default();
        let file = dir.join("f1.png");
        let red = prepare(&png(4, 4, [255, 0, 0])).unwrap();
        let blue = prepare(&png(4, 4, [0, 0, 255])).unwrap();
        let mut pictures = Pictures::load(dir.clone(), &waker);
        pictures.set("f1", red.clone());
        pictures.flush();
        let queue = pictures.hold_jobs();
        pictures.set("f1", blue.clone());
        let (answers, _restored) = mpsc::channel();
        let jobs: Vec<Job> = queue.try_iter().collect();
        assert!(jobs.len() >= 2);
        for (done, job) in jobs.into_iter().enumerate() {
            let on_disk = std::fs::read(&file).unwrap();
            assert!(on_disk == red || on_disk == blue, "after {done} jobs");
            // A run starting now, as after a quit here.
            let mut next = Pictures::load(dir.clone(), &waker);
            let shown = next.bytes("f1").unwrap();
            assert!(
                shown[..] == red[..] || shown[..] == blue[..],
                "after {done} jobs"
            );
            next.finish(QUIT_WAIT);
            drop(next);
            run(job, &answers, &waker);
        }
        assert_eq!(std::fs::read(&file).unwrap(), blue);
        drop(pictures);

        // Dropped at quit, the writer finishes what it was given first.
        let mut pictures = Pictures::load(dir.clone(), &waker);
        pictures.set("f1", red.clone());
        drop(pictures);
        assert_eq!(std::fs::read(&file).unwrap(), red);

        // A write a run ended part way through goes at the next start.
        let left = dir.join(".f1.png.1.2.tmp");
        std::fs::write(&left, b"half").unwrap();
        let mut again = Pictures::load(dir.clone(), &waker);
        again.flush();
        assert!(!left.exists());
        assert_eq!(again.bytes("f1").as_deref(), Some(&red[..]));
        drop(again);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Undo with nothing to read aside takes the folder's picture away,
    /// for this run and the next.
    #[test]
    fn a_restore_with_nothing_aside_leaves_no_picture() {
        let dir = temp("unreadable");
        let waker = crate::backend::Waker::default();
        let file = dir.join("f1.png");
        let ctx = egui::Context::default();
        let mut pictures = Pictures::load(dir.clone(), &waker);
        let first = pictures
            .set("f1", prepare(&png(4, 4, [1, 2, 3])).unwrap())
            .unwrap();
        let second = pictures
            .set("f1", prepare(&png(4, 4, [3, 2, 1])).unwrap())
            .unwrap();
        pictures.flush();
        // What was kept aside is spoilt.
        let aside = dir
            .join("kept")
            .join(format!("{}.png", second.before.unwrap()));
        std::fs::write(&aside, b"not a picture").unwrap();
        pictures.restore("f1", second.before);
        pictures.flush();
        pictures.frame(&ctx);
        assert!(!pictures.has("f1"));
        assert!(!file.exists());
        // Undo of the first set, with nothing there before it, likewise.
        pictures.restore("f1", second.after);
        pictures.flush();
        pictures.frame(&ctx);
        assert!(pictures.has("f1"));
        pictures.restore("f1", first.before);
        pictures.flush();
        pictures.frame(&ctx);
        assert!(!pictures.has("f1"));
        assert!(!file.exists());
        drop(pictures);
        assert!(!Pictures::load(dir.clone(), &waker).has("f1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A picture set while Undo is still reading one back is set over
    /// that one, so its own Undo brings that one back, not none.
    #[test]
    fn a_picture_set_during_a_read_back_keeps_that_one_for_undo() {
        let dir = temp("inflight");
        let waker = crate::backend::Waker::default();
        let ctx = egui::Context::default();
        let red = prepare(&png(4, 4, [255, 0, 0])).unwrap();
        let blue = prepare(&png(4, 4, [0, 0, 255])).unwrap();
        let mut pictures = Pictures::load(dir.clone(), &waker);
        pictures.set("f1", red.clone());
        let removed = pictures.remove("f1").unwrap();
        pictures.restore("f1", removed.before);
        assert!(!pictures.has("f1"), "not read back yet");
        let change = pictures.set("f1", blue.clone()).unwrap();
        pictures.flush();
        pictures.frame(&ctx);
        assert_eq!(pictures.bytes("f1").as_deref(), Some(&blue[..]));
        pictures.restore("f1", change.before);
        pictures.flush();
        pictures.frame(&ctx);
        assert_eq!(pictures.bytes("f1").as_deref(), Some(&red[..]));
        assert_eq!(std::fs::read(dir.join("f1.png")).unwrap(), red);
        drop(pictures);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file put there by hand that is too large to draw as it is, is
    /// bounded like a picked one; one that is no picture is not shown.
    #[test]
    fn pictures_read_at_start_are_bounded() {
        let dir = temp("bounded");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f1.png"), png(1500, 300, [5, 6, 7])).unwrap();
        std::fs::write(dir.join("f2.png"), b"not a picture").unwrap();
        std::fs::write(
            dir.join("f3.png"),
            vec![0; crate::playlist_cover::MAX_FILE + 1],
        )
        .unwrap();
        let pictures = Pictures::load(dir.clone(), &crate::backend::Waker::default());
        let big = pictures.bytes("f1").unwrap();
        let decoded = image::load_from_memory(&big).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (SIDE, 102));
        assert!(!pictures.has("f2"));
        assert!(!pictures.has("f3"));
        assert_eq!(pictures.uris().len(), 1);
        drop(pictures);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
