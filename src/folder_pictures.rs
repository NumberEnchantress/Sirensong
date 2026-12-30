//! Pictures given to folders (round 180): copied from a file the user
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
//! The disk is written in order on a thread of its own, never the UI's;
//! what is drawn is held here, so a change shows at once.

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

/// The file name a folder's picture is kept under: the id itself when it
/// is plain lower-case letters, digits, `-` and `_` (as Spotify's are),
/// otherwise `~` and its bytes in hex, so no id can reach outside the
/// folder or meet another on a disk that ignores case.
pub fn file_name(folder: &str) -> Option<String> {
    if folder.is_empty() || folder.len() > 100 {
        return None;
    }
    let plain = folder.bytes().all(|byte| {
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

/// A picture as it is drawn.
#[derive(Clone)]
struct Shown {
    uri: String,
    bytes: Arc<[u8]>,
}

/// What the disk's thread is asked to do, in order.
enum Job {
    Write(PathBuf, Arc<[u8]>),
    /// Moves a file, if it is there, replacing what is at the second path.
    Move(PathBuf, PathBuf),
    Remove(PathBuf),
    RemoveAll(PathBuf),
    /// Copies a picture kept aside back to its folder's file and reads it
    /// for drawing.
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
    waker: crate::backend::Waker,
}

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
    /// aside for its Undo goes.
    pub fn load(dir: PathBuf, waker: &crate::backend::Waker) -> Self {
        let mut pictures = Self {
            dir,
            shown: HashMap::new(),
            tokens: HashMap::new(),
            next: 0,
            kept: BTreeSet::new(),
            stale: Vec::new(),
            jobs: None,
            restored: None,
            waker: waker.clone(),
        };
        for entry in std::fs::read_dir(&pictures.dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name();
            let Some(folder) = name.to_str().and_then(folder_of) else {
                continue;
            };
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            match std::fs::read(entry.path()) {
                Ok(bytes) if !bytes.is_empty() => {
                    pictures.show(&folder, Arc::from(bytes));
                }
                _ => log::debug!("a folder's picture could not be read"),
            }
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
    pub fn uris(&self) -> HashMap<String, String> {
        self.shown
            .iter()
            .map(|(folder, shown)| (folder.clone(), shown.uri.clone()))
            .collect()
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Draws `bytes` as the folder's picture from the next frame.
    fn show(&mut self, folder: &str, bytes: Arc<[u8]>) {
        let uri = format!("{SCHEME}{}.png", self.number());
        if let Some(old) = self.shown.insert(folder.to_string(), Shown { uri, bytes }) {
            self.stale.push(old.uri);
        }
    }

    fn hide(&mut self, folder: &str) {
        if let Some(old) = self.shown.remove(folder) {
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
            if spawned.is_err() {
                log::warn!("could not start the folder pictures' writer");
            }
            self.restored = Some(restored);
            jobs
        });
        let _ = jobs.send(job);
    }

    /// Makes `bytes`, a PNG from [`prepare`], the folder's picture. The
    /// change, to keep for Undo, unless the folder's id can't name a file.
    pub fn set(&mut self, folder: &str, bytes: Vec<u8>) -> Option<Change> {
        let file = self.file(folder)?;
        let bytes: Arc<[u8]> = Arc::from(bytes);
        self.touch(folder);
        let before = self.keep_aside(folder, &file);
        let after = self.number();
        self.kept.insert(after);
        self.send(Job::Write(self.kept_file(after), bytes.clone()));
        self.send(Job::Write(file, bytes.clone()));
        self.show(folder, bytes);
        Some(Change {
            folder: folder.to_string(),
            before,
            after: Some(after),
        })
    }

    /// Takes the folder's picture away. The change, to keep for Undo, if it
    /// had one.
    pub fn remove(&mut self, folder: &str) -> Option<Change> {
        let file = self.file(folder)?;
        self.has(folder).then_some(())?;
        self.touch(folder);
        let before = self.keep_aside(folder, &file);
        self.hide(folder);
        Some(Change {
            folder: folder.to_string(),
            before,
            after: None,
        })
    }

    /// Moves the folder's picture file aside, if it has one, and gives its
    /// number there.
    fn keep_aside(&mut self, folder: &str, file: &Path) -> Option<u64> {
        if !self.has(folder) {
            return None;
        }
        let number = self.number();
        self.kept.insert(number);
        self.send(Job::Move(file.to_path_buf(), self.kept_file(number)));
        Some(number)
    }

    /// Gives the folder the picture kept aside as `kept`, or none: Undo or
    /// Redo of a [`Change`]. The picture shows once it is read back.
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

    /// Lets go of the files kept aside that no step in `wanted` can bring
    /// back any more.
    pub fn keep_only(&mut self, wanted: &BTreeSet<u64>) {
        let gone: Vec<u64> = self.kept.difference(wanted).copied().collect();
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
}

/// The disk's thread: does each job in turn until the pictures are dropped.
/// Paths are never logged.
fn work(
    queue: &mpsc::Receiver<Job>,
    answers: &mpsc::Sender<Restored>,
    waker: &crate::backend::Waker,
) {
    for job in queue {
        match job {
            Job::Write(path, bytes) => {
                if fastframe_file::write(&path, &bytes[..]).is_err() {
                    log::warn!("a folder's picture could not be written");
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
                let bytes = std::fs::read(&from).ok().filter(|bytes| !bytes.is_empty());
                if let Some(bytes) = &bytes
                    && fastframe_file::write(&to, bytes).is_err()
                {
                    log::warn!("a folder's picture could not be written");
                }
                let _ = answers.send(Restored {
                    folder,
                    token,
                    bytes: bytes.map(Arc::from),
                });
                waker.wake();
            }
            #[cfg(test)]
            Job::Flush(done) => {
                let _ = done.send(());
            }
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
    }

    #[test]
    fn set_remove_and_restore_keep_the_files_in_step() {
        let dir = temp("steps");
        let waker = crate::backend::Waker::default();
        let mut pictures = Pictures::load(dir.clone(), &waker);
        let red = prepare(&png(8, 8, [255, 0, 0])).unwrap();
        let blue = prepare(&png(8, 8, [0, 0, 255])).unwrap();
        let first = pictures.set("f1", red.clone()).unwrap();
        assert_eq!(first.before, None);
        let second = pictures.set("f1", blue.clone()).unwrap();
        assert!(second.before.is_some());
        pictures.flush();
        assert_eq!(std::fs::read(dir.join("f1.png")).unwrap(), blue);
        assert_eq!(pictures.kept().len(), 3);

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
        pictures.keep_only(&BTreeSet::new());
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
}
