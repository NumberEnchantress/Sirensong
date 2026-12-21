//! Keep on this computer, steps 2 and 3: song details, whether songs are
//! saved, and the headers of albums, artists and podcasts, kept on disk so
//! what was asked once need not be asked again. Filled only by answers
//! Sirensong already gets; it reads nothing new.
//!
//! One file per account, `kept/<account>.log`: an 8-byte header (magic and
//! format version), then records of a length, a CRC-32 and JSON. Appends
//! only; a record cut short or failing its check ends the read there and the
//! file is cut back to the last good record. An unknown version is set aside
//! and started again, never misread.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use serde::{Deserialize, Serialize};

use crate::api::models::{Album, Artist, Show, Track};
use crate::settings::KeepLevel;

const MAGIC: &[u8; 6] = b"SSKEPT";
const VERSION: u16 = 1;
const HEADER: usize = 8;
/// Larger than any one song's details: a length past it is damage.
const MAX_RECORD: usize = 1 << 20;
const DAY: i64 = 24 * 60 * 60;
/// Under Keep more, what is kept is asked again when used after this long.
pub const RECHECK_AFTER: i64 = 30 * DAY;

/// Seconds since 1970, the store's clock.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k")]
enum Record {
    /// A song's details, as the Track endpoint gave them.
    #[serde(rename = "t")]
    Track {
        id: String,
        at: i64,
        track: Box<Track>,
    },
    /// Whether a song is saved, as Spotify said or as liked here.
    #[serde(rename = "s")]
    Saved { uri: String, at: i64, saved: bool },
    /// Refresh: everything kept before `at` is asked again when used.
    #[serde(rename = "r")]
    Refresh { at: i64 },
    /// An album page's header and first songs, as the Album endpoint gave them.
    #[serde(rename = "al")]
    Album {
        id: String,
        at: i64,
        album: Box<Album>,
    },
    /// An artist page's header (not its songs, albums or related artists).
    #[serde(rename = "ar")]
    Artist {
        id: String,
        at: i64,
        artist: Box<Artist>,
    },
    /// A podcast's header, without its episodes, which are always asked.
    #[serde(rename = "sh")]
    Show {
        id: String,
        at: i64,
        show: Box<Show>,
    },
    /// A page header let go, as a page refreshed by hand is asked again.
    #[serde(rename = "f")]
    Forget { page: PageKind, id: String },
}

/// A page header the store keeps, by kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageKind {
    #[serde(rename = "al")]
    Album,
    #[serde(rename = "ar")]
    Artist,
    #[serde(rename = "sh")]
    Show,
}

/// Held while any store file is read or written, so two threads for one
/// account (a level or account flipped quickly) never meet in its file.
static FILES: Mutex<()> = Mutex::new(());

fn files() -> std::sync::MutexGuard<'static, ()> {
    FILES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn encode(record: &Record) -> Vec<u8> {
    let json = serde_json::to_vec(record).unwrap_or_default();
    let mut out = Vec::with_capacity(json.len() + 8);
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(&json).to_le_bytes());
    out.extend_from_slice(&json);
    out
}

fn header() -> [u8; HEADER] {
    let mut header = [0; HEADER];
    header[..6].copy_from_slice(MAGIC);
    header[6..].copy_from_slice(&VERSION.to_le_bytes());
    header
}

/// What is kept for one account, in memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    tracks: HashMap<String, (Track, i64)>,
    saved: HashMap<String, (bool, i64)>,
    albums: HashMap<String, (Album, i64)>,
    artists: HashMap<String, (Artist, i64)>,
    shows: HashMap<String, (Show, i64)>,
    refreshed_at: Option<i64>,
    /// Records in the file, superseded ones too.
    records: usize,
    bytes: u64,
}

impl Data {
    fn apply(&mut self, record: Record) {
        match record {
            Record::Track { id, at, track } => {
                self.tracks.insert(id, (*track, at));
            }
            Record::Saved { uri, at, saved } => {
                self.saved.insert(uri, (saved, at));
            }
            Record::Refresh { at } => {
                self.refreshed_at = Some(self.refreshed_at.map_or(at, |was| was.max(at)));
            }
            Record::Album { id, at, album } => {
                self.albums.insert(id, (*album, at));
            }
            Record::Artist { id, at, artist } => {
                self.artists.insert(id, (*artist, at));
            }
            Record::Show { id, at, show } => {
                self.shows.insert(id, (*show, at));
            }
            Record::Forget { page, id } => {
                match page {
                    PageKind::Album => self.albums.remove(&id).is_some(),
                    PageKind::Artist => self.artists.remove(&id).is_some(),
                    PageKind::Show => self.shows.remove(&id).is_some(),
                };
            }
        }
    }

    fn pages(&self) -> usize {
        self.albums.len() + self.artists.len() + self.shows.len()
    }

    fn live(&self) -> usize {
        self.tracks.len()
            + self.saved.len()
            + self.pages()
            + usize::from(self.refreshed_at.is_some())
    }

    fn records(&self) -> Vec<Record> {
        let mut records: Vec<Record> = self
            .refreshed_at
            .map(|at| Record::Refresh { at })
            .into_iter()
            .collect();
        let mut tracks: Vec<_> = self.tracks.iter().collect();
        tracks.sort_by(|a, b| a.0.cmp(b.0));
        records.extend(tracks.into_iter().map(|(id, (track, at))| Record::Track {
            id: id.clone(),
            at: *at,
            track: Box::new(track.clone()),
        }));
        let mut saved: Vec<_> = self.saved.iter().collect();
        saved.sort_by(|a, b| a.0.cmp(b.0));
        records.extend(saved.into_iter().map(|(uri, (saved, at))| Record::Saved {
            uri: uri.clone(),
            at: *at,
            saved: *saved,
        }));
        records.extend(sorted(&self.albums).map(|(id, (album, at))| Record::Album {
            id: id.clone(),
            at: *at,
            album: Box::new(album.clone()),
        }));
        records.extend(
            sorted(&self.artists).map(|(id, (artist, at))| Record::Artist {
                id: id.clone(),
                at: *at,
                artist: Box::new(artist.clone()),
            }),
        );
        records.extend(sorted(&self.shows).map(|(id, (show, at))| Record::Show {
            id: id.clone(),
            at: *at,
            show: Box::new(show.clone()),
        }));
        records
    }

    fn stale(&self, at: i64) -> bool {
        self.refreshed_at.is_some_and(|refreshed| at <= refreshed)
    }

    /// Drops what has gone unread past the level's limit.
    fn expire(&mut self, level: KeepLevel, now: i64) -> bool {
        let Some(limit) = level.unused_for() else {
            return false;
        };
        let oldest = now - limit.as_secs() as i64;
        let before = self.live();
        self.tracks.retain(|_, (_, at)| *at >= oldest);
        self.saved.retain(|_, (_, at)| *at >= oldest);
        self.albums.retain(|_, (_, at)| *at >= oldest);
        self.artists.retain(|_, (_, at)| *at >= oldest);
        self.shows.retain(|_, (_, at)| *at >= oldest);
        before != self.live()
    }

    /// Whether what was kept at `at` needn't be asked again: song details and
    /// page headers follow the same rule.
    fn fresh(&self, at: i64, level: KeepLevel, now: i64) -> bool {
        let fresh = match level {
            KeepLevel::Standard => false,
            KeepLevel::More => now - at < RECHECK_AFTER,
            KeepLevel::Everything => true,
        };
        fresh && !self.stale(at)
    }
}

fn sorted<T>(map: &HashMap<String, T>) -> impl Iterator<Item = (&String, &T)> {
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries.into_iter()
}

/// Reads a store file. A damaged tail is cut off; an unknown version is
/// renamed aside. Missing is empty.
fn read(path: &Path) -> Data {
    let mut bytes = Vec::new();
    match std::fs::File::open(path).and_then(|mut file| file.read_to_end(&mut bytes)) {
        Ok(_) => {}
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                log::warn!("couldn't read the kept song details: {error}");
            }
            return Data::default();
        }
    }
    if bytes.len() < HEADER || &bytes[..6] != MAGIC {
        set_aside(path, "unrecognised");
        return Data::default();
    }
    let version = u16::from_le_bytes([bytes[6], bytes[7]]);
    if version != VERSION {
        set_aside(path, &format!("v{version}"));
        return Data::default();
    }
    let mut data = Data::default();
    let mut at = HEADER;
    while at < bytes.len() {
        let good = (|| {
            let head = bytes.get(at..at + 8)?;
            let len = u32::from_le_bytes(head[..4].try_into().ok()?) as usize;
            let crc = u32::from_le_bytes(head[4..].try_into().ok()?);
            if len > MAX_RECORD {
                return None;
            }
            let json = bytes.get(at + 8..at + 8 + len)?;
            if crc32(json) != crc {
                return None;
            }
            Some((serde_json::from_slice::<Record>(json), 8 + len))
        })();
        match good {
            Some((record, size)) => {
                // A record of a kind this version doesn't know is skipped.
                if let Ok(record) = record {
                    data.apply(record);
                }
                data.records += 1;
                at += size;
            }
            None => {
                log::warn!(
                    "the kept song details end in a damaged record; {} bytes dropped",
                    bytes.len() - at
                );
                if let Err(error) = std::fs::OpenOptions::new()
                    .write(true)
                    .open(path)
                    .and_then(|file| file.set_len(at as u64))
                {
                    log::warn!("couldn't cut the damaged record off: {error}");
                }
                break;
            }
        }
    }
    data.bytes = at as u64;
    data
}

fn set_aside(path: &Path, why: &str) {
    let aside = path.with_extension(format!("{why}.old"));
    log::warn!("the kept song details are in a form this version doesn't read; set aside");
    if let Err(error) = std::fs::rename(path, aside) {
        log::warn!("couldn't set the kept song details aside: {error}");
        let _ = std::fs::remove_file(path);
    }
}

/// Writes `data` whole to a new file and puts it in place.
fn rewrite(path: &Path, data: &mut Data) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let records = data.records();
    let mut out = header().to_vec();
    for record in &records {
        out.extend(encode(record));
    }
    let temp = path.with_extension("log.new");
    {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&out)?;
        file.sync_all()?;
    }
    std::fs::rename(&temp, path)?;
    data.records = records.len();
    data.bytes = out.len() as u64;
    Ok(())
}

fn append(path: &Path, bytes: &[u8]) -> std::io::Result<u64> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    // One write, so a reader sees the header and record together or not at all.
    let mut out = Vec::with_capacity(HEADER + bytes.len());
    if file.metadata()?.len() == 0 {
        out.extend_from_slice(&header());
    }
    out.extend_from_slice(bytes);
    file.write_all(&out)?;
    Ok(out.len() as u64)
}

/// Reads the file, drops what expired and compacts when most of it is
/// superseded. A Refresh stored while the clock ran ahead counts from now,
/// so what is kept from here on isn't stale until the clock catches up.
fn load(path: &Path, level: KeepLevel, now: i64) -> Data {
    let mut data = read(path);
    if let Some(at) = data.refreshed_at
        && at > now
    {
        data.refreshed_at = Some(now);
    }
    let expired = data.expire(level, now);
    let crowded = data.records > 2 * data.live() + 256;
    if (expired || crowded)
        && let Err(error) = rewrite(path, &mut data)
    {
        log::warn!("couldn't tidy the kept song details: {error}");
    }
    data
}

enum Job {
    Append(Vec<u8>),
    Clear,
}

/// The store for the signed-in account, while a level that keeps is chosen.
#[derive(Default)]
pub struct Kept {
    open: Option<Open>,
    /// An account whose store was cleared on the way out: it stays closed
    /// until another account, or none, is signed in, so answers that land
    /// before the sign-out finishes don't write it again.
    shut: Option<String>,
}

struct Open {
    account: String,
    path: PathBuf,
    data: Option<Data>,
    /// Records made while the file was still being read.
    pending: Vec<Record>,
    loaded: Receiver<Data>,
    jobs: Sender<Job>,
}

impl Kept {
    /// Opens the account's store when the level keeps and closes it when not;
    /// takes in what finished loading. Cheap enough for every frame.
    pub fn sync(&mut self, dir: &Path, account: Option<&str>, level: KeepLevel) {
        if self.shut.as_deref() != account {
            self.shut = None;
        }
        let want = account.filter(|_| level != KeepLevel::Standard && self.shut.is_none());
        if self.open.as_ref().map(|open| open.account.as_str()) != want {
            self.open = want.map(|account| Open::start(dir, account, level));
        }
        if let Some(open) = &mut self.open
            && open.data.is_none()
        {
            match open.loaded.try_recv() {
                Ok(mut data) => {
                    for record in open.pending.drain(..) {
                        data.apply(record);
                    }
                    open.data = Some(data);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => open.data = Some(Data::default()),
            }
        }
    }

    fn data(&self) -> Option<&Data> {
        self.open.as_ref()?.data.as_ref()
    }

    /// Whether the store is open but its file is still being read; what is
    /// asked meanwhile waits for it rather than going out.
    pub fn loading(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.data.is_none())
    }

    fn stale(&self, at: i64) -> bool {
        self.data().is_some_and(|data| data.stale(at))
    }

    /// A song's kept details when they needn't be asked again.
    pub fn track(&self, id: &str, level: KeepLevel, now: i64) -> Option<&Track> {
        let data = self.data()?;
        let (track, at) = data.tracks.get(id)?;
        data.fresh(*at, level, now).then_some(track)
    }

    /// An album's kept header when it needn't be asked again.
    pub fn album(&self, id: &str, level: KeepLevel, now: i64) -> Option<&Album> {
        let data = self.data()?;
        let (album, at) = data.albums.get(id)?;
        data.fresh(*at, level, now).then_some(album)
    }

    /// An artist's kept header when it needn't be asked again.
    pub fn artist(&self, id: &str, level: KeepLevel, now: i64) -> Option<&Artist> {
        let data = self.data()?;
        let (artist, at) = data.artists.get(id)?;
        data.fresh(*at, level, now).then_some(artist)
    }

    /// A podcast's kept header when it needn't be asked again.
    pub fn show(&self, id: &str, level: KeepLevel, now: i64) -> Option<&Show> {
        let data = self.data()?;
        let (show, at) = data.shows.get(id)?;
        data.fresh(*at, level, now).then_some(show)
    }

    /// When a song's kept details were read, for the "as of" date.
    pub fn track_read_at(&self, id: &str) -> Option<i64> {
        self.data()?.tracks.get(id).map(|(_, at)| *at)
    }

    /// Whether a song is saved, when that needn't be asked again.
    pub fn saved(
        &self,
        uri: &str,
        level: KeepLevel,
        likes_on_refresh: bool,
        now: i64,
    ) -> Option<bool> {
        let data = self.data()?;
        let (saved, at) = data.saved.get(uri)?;
        let fresh = match level {
            KeepLevel::Standard => false,
            KeepLevel::Everything if likes_on_refresh => true,
            _ => now - at < RECHECK_AFTER,
        };
        (fresh && !data.stale(*at)).then_some(*saved)
    }

    fn put(&mut self, record: Record) {
        let Some(open) = &mut self.open else {
            return;
        };
        let bytes = encode(&record);
        if let Some(data) = &mut open.data {
            data.records += 1;
            data.bytes += bytes.len() as u64;
            data.apply(record);
        } else {
            open.pending.push(record);
        }
        let _ = open.jobs.send(Job::Append(bytes));
    }

    pub fn put_track(&mut self, id: &str, track: &Track, now: i64) {
        let unchanged = self
            .data()
            .and_then(|data| data.tracks.get(id))
            .is_some_and(|(kept, at)| kept == track && now - at < DAY && !self.stale(*at));
        if !unchanged {
            self.put(Record::Track {
                id: id.to_owned(),
                at: now,
                track: Box::new(track.clone()),
            });
        }
    }

    pub fn put_saved(&mut self, uri: &str, saved: bool, now: i64) {
        if uri.starts_with("spotify:local") {
            return;
        }
        let unchanged = self
            .data()
            .and_then(|data| data.saved.get(uri))
            .is_some_and(|(kept, at)| *kept == saved && now - at < DAY && !self.stale(*at));
        if !unchanged {
            self.put(Record::Saved {
                uri: uri.to_owned(),
                at: now,
                saved,
            });
        }
    }

    /// Keeps an album page's header and the songs that came with it.
    pub fn put_album(&mut self, id: &str, album: &Album, now: i64) {
        let unchanged = self
            .data()
            .and_then(|data| data.albums.get(id))
            .is_some_and(|(kept, at)| kept == album && now - at < DAY && !self.stale(*at));
        if !unchanged {
            self.put(Record::Album {
                id: id.to_owned(),
                at: now,
                album: Box::new(album.clone()),
            });
        }
    }

    pub fn put_artist(&mut self, id: &str, artist: &Artist, now: i64) {
        let unchanged = self
            .data()
            .and_then(|data| data.artists.get(id))
            .is_some_and(|(kept, at)| kept == artist && now - at < DAY && !self.stale(*at));
        if !unchanged {
            self.put(Record::Artist {
                id: id.to_owned(),
                at: now,
                artist: Box::new(artist.clone()),
            });
        }
    }

    /// Keeps a podcast's header; its episodes are left out, as new ones come.
    pub fn put_show(&mut self, id: &str, show: &Show, now: i64) {
        let mut show = show.clone();
        show.episodes = None;
        let unchanged = self
            .data()
            .and_then(|data| data.shows.get(id))
            .is_some_and(|(kept, at)| *kept == show && now - at < DAY && !self.stale(*at));
        if !unchanged {
            self.put(Record::Show {
                id: id.to_owned(),
                at: now,
                show: Box::new(show),
            });
        }
    }

    /// A page refreshed by hand is asked again: its kept header is let go
    /// here, and the answer is kept in its place.
    /// Written to the file too, so it holds after a restart even if the
    /// answer never comes, and kept on top of the file while it loads.
    pub fn forget(&mut self, kind: PageKind, id: &str) {
        let kept = self.data().is_none_or(|data| match kind {
            PageKind::Album => data.albums.contains_key(id),
            PageKind::Artist => data.artists.contains_key(id),
            PageKind::Show => data.shows.contains_key(id),
        });
        if kept {
            self.put(Record::Forget {
                page: kind,
                id: id.to_owned(),
            });
        }
    }

    /// Everything kept is asked again when next used. Deletes nothing.
    pub fn refresh(&mut self, now: i64) {
        self.put(Record::Refresh { at: now });
    }

    /// Deletes the account's store.
    pub fn clear(&mut self) {
        if let Some(open) = &mut self.open {
            open.pending.clear();
            open.data = Some(Data::default());
            let _ = open.jobs.send(Job::Clear);
        }
    }

    /// Deletes the account's store as it signs out, and keeps it closed
    /// until the account changes.
    pub fn clear_and_close(&mut self) {
        self.clear();
        // Its writer deletes the file and ends: dropping the store closes
        // the queue behind the Clear.
        self.shut = self.open.take().map(|open| open.account);
    }

    /// Deletes every account's store, the open one too.
    pub fn clear_all(&mut self, dir: &Path) {
        self.clear();
        let open = self.open.as_ref().map(|open| open.path.clone());
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let _files = files();
        for path in entries.flatten().map(|entry| entry.path()) {
            if Some(&path) != open.as_ref()
                && path.is_file()
                && let Err(error) = std::fs::remove_file(&path)
            {
                log::warn!("couldn't delete kept song details: {error}");
            }
        }
    }

    /// Album, artist and podcast headers kept; `None` while closed or loading.
    pub fn pages(&self) -> Option<usize> {
        self.data().map(Data::pages)
    }

    /// Songs and saved checks kept, and the file's size; `None` while closed
    /// or loading.
    pub fn size(&self) -> Option<(usize, usize, u64)> {
        self.data()
            .map(|data| (data.tracks.len(), data.saved.len(), data.bytes))
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The store's file, for tests.
    #[cfg(test)]
    pub fn path(&self) -> Option<&Path> {
        self.open.as_ref().map(|open| open.path.as_path())
    }
}

/// The store file of an account in `dir`.
pub fn file(dir: &Path, account: &str) -> PathBuf {
    let name: String = account.bytes().map(|byte| format!("{byte:02x}")).collect();
    dir.join(format!("{name}.log"))
}

impl Open {
    fn start(dir: &Path, account: &str, level: KeepLevel) -> Self {
        let path = file(dir, account);
        let (loaded_tx, loaded) = mpsc::channel();
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let thread_path = path.clone();
        let spawned = std::thread::Builder::new()
            .name("kept-songs".into())
            .spawn(move || {
                let data = {
                    let _files = files();
                    load(&thread_path, level, now())
                };
                let _ = loaded_tx.send(data);
                for job in job_rx {
                    let _files = files();
                    let done = match job {
                        Job::Append(bytes) => append(&thread_path, &bytes).map(|_| ()),
                        Job::Clear => std::fs::remove_file(&thread_path).or_else(|error| {
                            if error.kind() == std::io::ErrorKind::NotFound {
                                Ok(())
                            } else {
                                Err(error)
                            }
                        }),
                    };
                    if let Err(error) = done {
                        log::warn!("couldn't write the kept song details: {error}");
                    }
                }
            });
        if let Err(error) = spawned {
            log::warn!("couldn't start keeping song details: {error}");
        }
        Self {
            account: account.to_owned(),
            path,
            data: None,
            pending: Vec::new(),
            loaded,
            jobs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sirensong-kept-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn song(id: &str) -> Track {
        Track {
            id: Some(id.into()),
            name: format!("Song {id}"),
            uri: format!("spotify:track:{id}"),
            duration_ms: 1000,
            ..Track::default()
        }
    }

    fn write(path: &Path, records: &[Record]) {
        let mut out = header().to_vec();
        for record in records {
            out.extend(encode(record));
        }
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn records_come_back_as_written_and_the_last_wins() {
        let dir = temp("roundtrip");
        let path = dir.join("a.log");
        write(
            &path,
            &[
                Record::Track {
                    id: "1".into(),
                    at: 5,
                    track: Box::new(song("1")),
                },
                Record::Saved {
                    uri: "spotify:track:1".into(),
                    at: 6,
                    saved: true,
                },
                Record::Saved {
                    uri: "spotify:track:1".into(),
                    at: 7,
                    saved: false,
                },
            ],
        );
        let data = read(&path);
        assert_eq!(data.tracks["1"], (song("1"), 5));
        assert_eq!(data.saved["spotify:track:1"], (false, 7));
        assert_eq!(data.records, 3);
        assert_eq!(data.bytes, std::fs::metadata(&path).unwrap().len());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_record_cut_short_is_dropped_and_cut_off_so_later_ones_read() {
        let dir = temp("cut");
        let path = dir.join("a.log");
        write(
            &path,
            &[Record::Track {
                id: "1".into(),
                at: 5,
                track: Box::new(song("1")),
            }],
        );
        let good = std::fs::metadata(&path).unwrap().len();
        let half = encode(&Record::Track {
            id: "2".into(),
            at: 5,
            track: Box::new(song("2")),
        });
        append(&path, &half[..half.len() / 2]).unwrap();
        let data = read(&path);
        assert_eq!(data.tracks.len(), 1);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), good);
        append(
            &path,
            &encode(&Record::Saved {
                uri: "u".into(),
                at: 1,
                saved: true,
            }),
        )
        .unwrap();
        assert_eq!(read(&path).saved["u"], (true, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_record_failing_its_check_ends_the_read_there() {
        let dir = temp("crc");
        let path = dir.join("a.log");
        write(
            &path,
            &[
                Record::Saved {
                    uri: "a".into(),
                    at: 1,
                    saved: true,
                },
                Record::Saved {
                    uri: "b".into(),
                    at: 1,
                    saved: true,
                },
            ],
        );
        let mut bytes = std::fs::read(&path).unwrap();
        let last = bytes.len() - 2;
        bytes[last] ^= 0xff;
        std::fs::write(&path, bytes).unwrap();
        let data = read(&path);
        assert!(data.saved.contains_key("a"));
        assert!(!data.saved.contains_key("b"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unknown_version_is_set_aside_not_read() {
        let dir = temp("version");
        let path = dir.join("a.log");
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&9u16.to_le_bytes());
        bytes.extend(encode(&Record::Saved {
            uri: "a".into(),
            at: 1,
            saved: true,
        }));
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(read(&path), Data::default());
        assert!(!path.exists());
        assert_eq!(std::fs::read(dir.join("a.v9.old")).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_crowded_file_is_compacted_to_what_is_live() {
        let dir = temp("compact");
        let path = dir.join("a.log");
        let records: Vec<Record> = (0..600)
            .map(|at| Record::Saved {
                uri: "a".into(),
                at,
                saved: at % 2 == 0,
            })
            .collect();
        write(&path, &records);
        let data = load(&path, KeepLevel::Everything, 1000);
        assert_eq!(data.records, 1);
        assert_eq!(read(&path).saved["a"], (false, 599));
        assert_eq!(data.bytes, std::fs::metadata(&path).unwrap().len());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keep_more_lets_records_go_after_180_days_and_everything_never() {
        let dir = temp("expire");
        let path = dir.join("a.log");
        let now = 400 * DAY;
        let records = [
            Record::Saved {
                uri: "old".into(),
                at: now - 181 * DAY,
                saved: true,
            },
            Record::Saved {
                uri: "new".into(),
                at: now - 179 * DAY,
                saved: true,
            },
        ];
        write(&path, &records);
        assert_eq!(load(&path, KeepLevel::Everything, now).saved.len(), 2);
        let data = load(&path, KeepLevel::More, now);
        assert!(!data.saved.contains_key("old"));
        assert!(data.saved.contains_key("new"));
        assert!(!read(&path).saved.contains_key("old"));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn opened(dir: &Path, level: KeepLevel) -> Kept {
        let mut kept = Kept::default();
        for _ in 0..500 {
            kept.sync(dir, Some("me"), level);
            if kept.size().is_some() {
                return kept;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the store didn't load");
    }

    #[test]
    fn page_headers_are_kept_by_the_same_rules_and_survive_a_restart() {
        let dir = temp("pages");
        let mut kept = opened(&dir, KeepLevel::More);
        let now = 100 * DAY;
        let album = Album {
            id: "al".into(),
            name: "An album".into(),
            ..Album::default()
        };
        let artist = Artist {
            id: "ar".into(),
            name: "An artist".into(),
            ..Artist::default()
        };
        let show = Show {
            id: "sh".into(),
            name: "A podcast".into(),
            episodes: Some(crate::api::models::Page::default()),
            ..Show::default()
        };
        kept.put_album("al", &album, now);
        kept.put_artist("ar", &artist, now);
        kept.put_show("sh", &show, now);
        assert_eq!(kept.pages(), Some(3));
        let later = now + RECHECK_AFTER + 1;
        assert_eq!(kept.album("al", KeepLevel::More, now + 1), Some(&album));
        assert_eq!(kept.album("al", KeepLevel::More, later), None);
        assert_eq!(
            kept.artist("ar", KeepLevel::Everything, later),
            Some(&artist)
        );
        assert_eq!(kept.artist("ar", KeepLevel::Standard, now), None);
        let kept_show = kept.show("sh", KeepLevel::Everything, later).unwrap();
        assert_eq!(kept_show.name, "A podcast");
        assert!(kept_show.episodes.is_none(), "episodes are always asked");
        let path = kept.path().unwrap().to_owned();
        drop(kept);
        for _ in 0..500 {
            if read(&path).shows.contains_key("sh") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut again = opened(&dir, KeepLevel::Everything);
        assert_eq!(
            again.album("al", KeepLevel::Everything, later),
            Some(&album)
        );
        assert_eq!(
            again.artist("ar", KeepLevel::Everything, later),
            Some(&artist)
        );
        again.refresh(now + 5);
        assert_eq!(again.album("al", KeepLevel::Everything, later), None);
        assert_eq!(again.show("sh", KeepLevel::Everything, later), None);
        again.clear();
        assert_eq!(again.pages(), Some(0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_with_page_headers_compacts_and_reads_back() {
        let dir = temp("pages-compact");
        let path = dir.join("a.log");
        let album = Album {
            id: "al".into(),
            name: "x".into(),
            ..Album::default()
        };
        let records: Vec<Record> = (0..600)
            .map(|at| Record::Album {
                id: "al".into(),
                at,
                album: Box::new(album.clone()),
            })
            .collect();
        write(&path, &records);
        let data = load(&path, KeepLevel::Everything, 700);
        assert_eq!(data.albums.len(), 1);
        assert_eq!(read(&path).records, 1, "compacted to the one live record");
        assert_eq!(read(&path).albums.get("al").map(|(_, at)| *at), Some(599));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn standard_keeps_nothing_and_opens_nothing() {
        let dir = temp("standard");
        let mut kept = Kept::default();
        kept.sync(&dir, Some("me"), KeepLevel::Standard);
        assert!(!kept.is_open());
        kept.put_saved("spotify:track:1", true, 10);
        assert_eq!(
            kept.saved("spotify:track:1", KeepLevel::Standard, false, 10),
            None
        );
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn freshness_follows_the_level_and_refresh() {
        let dir = temp("fresh");
        let mut kept = opened(&dir, KeepLevel::More);
        let now = 100 * DAY;
        kept.put_track("1", &song("1"), now);
        kept.put_saved("spotify:track:1", true, now);
        let later = now + RECHECK_AFTER + 1;
        assert_eq!(kept.track("1", KeepLevel::More, now + 1), Some(&song("1")));
        assert_eq!(kept.track("1", KeepLevel::More, later), None);
        assert_eq!(
            kept.track("1", KeepLevel::Everything, later),
            Some(&song("1"))
        );
        assert_eq!(kept.track("1", KeepLevel::Standard, now), None);
        assert_eq!(
            kept.saved("spotify:track:1", KeepLevel::Everything, false, later),
            None
        );
        assert_eq!(
            kept.saved("spotify:track:1", KeepLevel::Everything, true, later),
            Some(true)
        );
        kept.refresh(now + 5);
        assert_eq!(kept.track("1", KeepLevel::Everything, later), None);
        assert_eq!(
            kept.saved("spotify:track:1", KeepLevel::Everything, true, later),
            None
        );
        kept.put_track("1", &song("1"), now + 6);
        assert_eq!(
            kept.track("1", KeepLevel::Everything, later),
            Some(&song("1"))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_is_kept_is_there_after_a_restart_and_clear_deletes_it() {
        let dir = temp("restart");
        let mut kept = opened(&dir, KeepLevel::Everything);
        kept.put_track("1", &song("1"), 50);
        kept.put_saved("spotify:track:1", false, 50);
        let path = kept.path().unwrap().to_owned();
        drop(kept);
        // The writer finishes what was sent before it closes.
        for _ in 0..500 {
            if read(&path).saved.contains_key("spotify:track:1") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut again = opened(&dir, KeepLevel::Everything);
        assert_eq!(
            again.track("1", KeepLevel::Everything, 60),
            Some(&song("1"))
        );
        assert_eq!(
            again.saved("spotify:track:1", KeepLevel::Everything, true, 60),
            Some(false)
        );
        again.clear();
        assert_eq!(again.size(), Some((0, 0, 0)));
        for _ in 0..500 {
            if !path.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn records_made_while_loading_are_kept_on_top_of_the_file() {
        let dir = temp("pending");
        let path = file(&dir, "me");
        write(
            &path,
            &[Record::Saved {
                uri: "a".into(),
                at: 1,
                saved: true,
            }],
        );
        let mut kept = Kept::default();
        kept.sync(&dir, Some("me"), KeepLevel::Everything);
        kept.put_saved("a", false, 2);
        for _ in 0..500 {
            kept.sync(&dir, Some("me"), KeepLevel::Everything);
            if kept.size().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(kept.saved("a", KeepLevel::Everything, true, 3), Some(false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn another_account_or_standard_closes_the_store() {
        let dir = temp("switch");
        let mut kept = opened(&dir, KeepLevel::More);
        kept.put_saved("a", true, 1);
        kept.sync(&dir, Some("you"), KeepLevel::More);
        assert_eq!(kept.saved("a", KeepLevel::More, false, 2), None);
        kept.sync(&dir, Some("you"), KeepLevel::Standard);
        assert!(!kept.is_open());
        kept.sync(&dir, None, KeepLevel::More);
        assert!(!kept.is_open());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn wait_until(mut done: impl FnMut() -> bool) {
        for _ in 0..1000 {
            if done() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never happened");
    }

    /// A page refreshed by hand while the file is still being read stays let
    /// go once it is read, and after a restart.
    #[test]
    fn a_page_let_go_while_loading_stays_let_go() {
        let dir = temp("forget");
        let path = file(&dir, "me");
        let album = Album {
            id: "al".into(),
            name: "An album".into(),
            ..Album::default()
        };
        write(
            &path,
            &[Record::Album {
                id: "al".into(),
                at: 10,
                album: Box::new(album),
            }],
        );
        let mut kept = Kept::default();
        kept.sync(&dir, Some("me"), KeepLevel::Everything);
        kept.forget(PageKind::Album, "al");
        wait_until(|| {
            kept.sync(&dir, Some("me"), KeepLevel::Everything);
            kept.pages().is_some()
        });
        assert_eq!(kept.album("al", KeepLevel::Everything, 20), None);
        assert_eq!(kept.pages(), Some(0));
        drop(kept);
        wait_until(|| {
            let _files = files();
            !read(&path).albums.contains_key("al")
        });
        let again = opened(&dir, KeepLevel::Everything);
        assert_eq!(again.album("al", KeepLevel::Everything, 20), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Clear and sign out deletes the file and keeps the store shut while
    /// the sign-out finishes, so nothing writes the file again; another
    /// sign-in opens it.
    #[test]
    fn clearing_on_sign_out_keeps_the_store_shut_until_the_account_changes() {
        let dir = temp("shut");
        let mut kept = opened(&dir, KeepLevel::Everything);
        kept.put_saved("a", true, 1);
        let path = kept.path().unwrap().to_owned();
        kept.clear_and_close();
        assert!(!kept.is_open());
        kept.sync(&dir, Some("me"), KeepLevel::Everything);
        assert!(!kept.is_open(), "still signed in as the sign-out finishes");
        kept.put_saved("b", true, 2);
        wait_until(|| !path.exists());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!path.exists(), "nothing wrote it again");
        kept.sync(&dir, None, KeepLevel::Everything);
        kept.sync(&dir, Some("me"), KeepLevel::Everything);
        assert!(kept.is_open(), "signed in again");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A Refresh stored while the clock was ahead counts from now once read.
    #[test]
    fn a_refresh_from_a_clock_that_ran_ahead_counts_from_now() {
        let dir = temp("ahead");
        let path = dir.join("a.log");
        write(&path, &[Record::Refresh { at: 1000 }]);
        let data = load(&path, KeepLevel::Everything, 500);
        assert_eq!(data.refreshed_at, Some(500));
        assert!(!data.stale(501), "kept from now on is fresh");
        let data = load(&path, KeepLevel::Everything, 2000);
        assert_eq!(data.refreshed_at, Some(1000), "a past one stays");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Flipping the level back and forth starts a reader and a writer for
    /// the same file at once; the file stays whole.
    #[test]
    fn stores_opened_one_after_another_never_damage_the_file() {
        let dir = temp("flip");
        let path = file(&dir, "me");
        let mut kept = Kept::default();
        for n in 0..40 {
            kept.sync(&dir, Some("me"), KeepLevel::Everything);
            kept.put_saved(&format!("u{n}"), true, n);
            kept.sync(&dir, Some("me"), KeepLevel::Standard);
        }
        // Read under the same lock, as a reader racing a writer would cut.
        wait_until(|| {
            let _files = files();
            read(&path).saved.len() == 40
        });
        let _files = files();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(read(&path).bytes, bytes.len() as u64, "nothing cut off");
        let _ = std::fs::remove_dir_all(dir);
    }
}
