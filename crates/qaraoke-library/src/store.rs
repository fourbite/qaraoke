//! The database on disk.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{
    Connection, ErrorCode, OptionalExtension, Row, ToSql, config::DbConfig, params, types::FromSql,
};

use crate::{
    digest::Digest,
    kept::{Files, Kept, Origin, Tuned},
    night::{Night, ROOM, SungSong},
    queue::{Queue, QueueEntry},
    scan::{Known, UNREAD, sizes_and_times},
    singers::{Singers, known_as},
    song::{SongDetails, SongSettings},
    sync::{self, Member, Shared, SyncFailure},
    taste::{Sung, Taste, TasteChange},
};

/// Each step brings the database from the version of its place to the next. Never change one that was
/// released. When a new reader understands more or refuses more, add a step that empties the fingerprints of the files it
/// may read in another way, but keeps `by ` at the start of one: without it, the songs of a plugin that is off would be
/// gone, and not out of reach.
const STEPS: &[&str] = &[
    "
    CREATE TABLE folders (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE) STRICT;
    CREATE TABLE scanned (
        path TEXT PRIMARY KEY,
        fingerprint TEXT NOT NULL,
        is_available INTEGER NOT NULL,
        title TEXT,
        artist TEXT,
        code TEXT,
        skip_reason TEXT,
        CHECK ((title IS NULL) <> (skip_reason IS NULL))
    ) STRICT;
    CREATE TABLE song_settings (
        path TEXT PRIMARY KEY,
        key INTEGER NOT NULL,
        speed INTEGER NOT NULL,
        has_guide_melody INTEGER NOT NULL,
        guide_channel INTEGER,
        lyric_offset_ms INTEGER NOT NULL,
        encoding TEXT
    ) STRICT;
    CREATE TABLE settings (name TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
    CREATE TABLE queue (place INTEGER PRIMARY KEY, path TEXT NOT NULL) STRICT;
",
    // The time is in seconds since 1970.
    "
    CREATE TABLE favourites (path TEXT PRIMARY KEY) STRICT;
    CREATE TABLE history (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL,
        sung_at INTEGER NOT NULL
    ) STRICT;
",
    // The time is when the name was used last.
    "
    ALTER TABLE queue ADD COLUMN singer TEXT;
    ALTER TABLE queue ADD COLUMN is_placed INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE history ADD COLUMN singer TEXT;
    CREATE TABLE singers (name TEXT PRIMARY KEY, used_at INTEGER NOT NULL) STRICT;
",
    // The next scan reads every song again, now with its lyrics.
    "
    ALTER TABLE scanned ADD COLUMN lyrics TEXT;
    UPDATE scanned SET fingerprint = '';
",
    // How much of the song was heard. Nobody knows that of the entries from before.
    "
    ALTER TABLE history ADD COLUMN seconds INTEGER NOT NULL DEFAULT 0;
",
    // The next scan reads the skipped files again. The reader takes more NCN songs now.
    "
    UPDATE scanned SET fingerprint = '' WHERE skip_reason IS NOT NULL;
",
    // From 1 to 100, and only next to a name.
    "
    ALTER TABLE history ADD COLUMN score INTEGER;
",
    // What is in the files of a song, and the songs that somebody made here. The next scan reads every song again
    // for the first of them. Without the index, each song that comes later goes through the whole history.
    "
    CREATE TABLE digests (path TEXT PRIMARY KEY, digest TEXT NOT NULL) STRICT;
    CREATE TABLE made_here (path TEXT PRIMARY KEY) STRICT;
    CREATE INDEX history_by_path ON history (path);
    UPDATE scanned SET fingerprint = '';
",
    // The reader refuses NCN songs now whose words come after the music. Only these have a code. Some were refused before
    // for words that are cut off, and get the right reason.
    "
    UPDATE scanned SET fingerprint = CASE WHEN fingerprint GLOB 'by *' THEN 'by ' ELSE '' END
        WHERE code IS NOT NULL OR skip_reason = 'words-cut-off';
",
    // The reader goes on after a start time that it cannot read, and finds notes and words behind it. A release has not
    // been here before, and reads every song again for the digests. So this is only for the skipped files of a build in
    // between.
    "
    UPDATE scanned SET fingerprint = CASE WHEN fingerprint GLOB 'by *' THEN 'by ' ELSE '' END
        WHERE skip_reason IS NOT NULL;
",
    // This computer among the ones that share a folder, with what it knew after the last look. The only row is not there
    // until somebody chooses a folder.
    "
    CREATE TABLE sharing (
        one INTEGER PRIMARY KEY CHECK (one = 1),
        folder TEXT NOT NULL,
        id INTEGER NOT NULL,
        notices TEXT NOT NULL,
        shared BLOB
    ) STRICT;
",
    // The song by which other computers know an entry, whether settings were there before this computer had a folder and
    // before anybody read their song, and the files that could not be deleted yet when the sharing ended.
    "
    ALTER TABLE history ADD COLUMN song TEXT;
    ALTER TABLE song_settings ADD COLUMN is_from_before INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE left_behind (folder TEXT NOT NULL, id INTEGER NOT NULL, PRIMARY KEY (folder, id)) STRICT;
",
    // The song for which all computers have these settings. Nothing for the ones that somebody chose since the last look. And
    // which songs were where at that look, to tell a file that moved from one that somebody edited.
    "
    ALTER TABLE song_settings ADD COLUMN song TEXT;
    CREATE TABLE last_look (path TEXT PRIMARY KEY, song TEXT NOT NULL) STRICT;
",
    // The numbers of the files in the folder that were good before, in the order in which they are read.
    "
    ALTER TABLE sharing ADD COLUMN good TEXT NOT NULL DEFAULT '';
",
    // The song for which a favourite was marked, because its file can get another name. The ones from before were marked for
    // the song of the last look, or for the one that is there.
    "
    ALTER TABLE favourites ADD COLUMN song TEXT;
    UPDATE favourites SET song = CASE WHEN path LIKE 'digest:%' THEN substr(path, 8) ELSE coalesce(
        (SELECT song FROM last_look WHERE path = favourites.path),
        (SELECT digest FROM digests WHERE path = favourites.path)) END;
",
    // How the files of each song looked from outside at the last look, to find it in one that cannot be read. And the files that
    // could not be read by then, because nothing moved there since: a song waits for some of them, and the others are old copies.
    "
    ALTER TABLE last_look ADD COLUMN fingerprint TEXT NOT NULL DEFAULT '';
    UPDATE last_look SET fingerprint = coalesce((SELECT fingerprint FROM scanned JOIN digests USING (path)
        WHERE path = last_look.path AND digest = last_look.song), '');
    CREATE TABLE last_unread (
        path TEXT PRIMARY KEY,
        fingerprint TEXT NOT NULL,
        is_awaited INTEGER NOT NULL
    ) STRICT;
",
];

/// The tables with something about a song that a scan cannot find again.
const KEPT: [&str; 4] = ["favourites", "history", "song_settings", "made_here"];

/// Without a folder nobody compares, and a favourite stays at the name of its file.
const MARKED: &str = "SELECT path, song FROM favourites
    WHERE song IS NOT NULL AND EXISTS (SELECT 1 FROM sharing WHERE shared IS NOT NULL)";

/// Settings that belong to the queue: who sings the next songs, and whether singers take turns.
const SINGER: &str = "queue_singer";
const TAKES_TURNS: &str = "queue_takes_turns";

/// What a scan found at a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scanned {
    pub path: PathBuf,
    /// Says whether the files changed.
    pub fingerprint: String,
    pub is_available: bool,
    pub content: Content,
}

/// What is in the files of a song.
pub(crate) struct InFiles {
    pub digest: Digest,
    /// Something was kept for it before it was here, and belongs to its path now. It is saved together with the song:
    /// the next scan does not look at a song again that is saved, and the rest would wait for good.
    pub awaited: Option<Meets>,
}

/// What a song that comes to a path finds there, next to what waits for it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Meets {
    /// How many entries of the history are at both places.
    pub twice: u32,
    /// Whether the settings at the path give way to the ones that wait.
    pub gives_way: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    Song(SongDetails),
    /// Not readable, with the reason.
    Skipped(String),
}

/// One thing to save. Saving it twice is the same as once.
pub(crate) enum Change {
    /// Whether the folder is in the library now.
    Folder(PathBuf, bool),
    /// What a scan found, with what is in the files when they could be read.
    Scanned(Scanned, Option<InFiles>),
    /// With a new fingerprint when there is a file that cannot be read.
    Available(PathBuf, bool, Option<String>),
    Gone(Vec<PathBuf>),
    SongSettings(PathBuf, Tuned),
    Setting(String, String),
    Queue(Queue),
    Taste(TasteChange),
}

/// Everything in the database.
#[derive(Default)]
pub(crate) struct Saved {
    pub folders: Vec<PathBuf>,
    /// The songs that something is kept for and that are not here yet.
    pub waiting: HashSet<Digest>,
    pub scanned: Vec<Scanned>,
    pub song_settings: HashMap<PathBuf, SongSettings>,
    pub settings: HashMap<String, String>,
    pub queue: Queue,
    pub taste: Taste,
    pub night: Night,
    pub singers: Singers,
    /// The one that this computer shares with others.
    pub shared_folder: Option<PathBuf>,
    /// The numbers of the files there that were good before.
    pub good_files: Vec<u32>,
    /// The files of this computer in folders that it does not share any more.
    pub left_behind: Vec<(PathBuf, u32)>,
}

/// Why the library cannot be opened. The database stays as it is.
#[derive(Debug)]
pub enum OpenError {
    /// Another Qaraoke has it open.
    InUse,
    /// A newer Qaraoke made it.
    Newer,
    Io(io::Error),
    Database(Box<dyn Error + Send + Sync>),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InUse => f.write_str("the library is open in another window of the app"),
            Self::Newer => f.write_str("the library was made by a newer version of the app"),
            Self::Io(error) => write!(f, "the folder of the library cannot be used: {error}"),
            Self::Database(error) => write!(f, "the library cannot be opened: {error}"),
        }
    }
}

impl Error for OpenError {}

impl From<io::Error> for OpenError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The only writer of the database.
pub(crate) struct Store {
    connection: Connection,
}

impl Store {
    /// Opens the database in a folder, or makes it. A damaged one is moved aside first, and its new
    /// path comes back too.
    pub fn open(folder: &Path) -> Result<(Self, Saved, Option<PathBuf>), OpenError> {
        fs::create_dir_all(folder)?;
        let path = folder.join("library.db");
        match Self::open_file(&path) {
            Ok((store, saved)) => Ok((store, saved, None)),
            Err(Fault::Damaged) => {
                let moved = move_aside(folder, &path)?;
                let (store, saved) = Self::open_file(&path)?;
                Ok((store, saved, Some(moved)))
            }
            Err(Fault::Other(error)) => Err(error),
        }
    }

    /// The same, but a damaged one stays where it is and is an error, for whoever cannot tell the user about it.
    pub fn open_sound(folder: &Path) -> Result<Self, OpenError> {
        fs::create_dir_all(folder)?;
        let (store, _) = Self::open_file(&folder.join("library.db"))?;
        Ok(store)
    }

    fn open_file(path: &Path) -> Result<(Self, Saved), Fault> {
        // SQLite takes an empty file for a new database and throws its log away.
        if fs::metadata(path).is_ok_and(|file| file.is_file() && file.len() == 0) {
            return Err(Fault::Damaged);
        }
        let mut connection = connect(path)?;
        update_schema(&mut connection)?;
        make_room(&mut connection)?;
        let store = Self { connection };
        let saved = store.load()?;
        // The database is fine, so closing may write the log into it.
        let no_checkpoint = DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE;
        store.connection.set_db_config(no_checkpoint, false)?;
        Ok((store, saved))
    }

    fn load(&self) -> rusqlite::Result<Saved> {
        let settings: HashMap<_, _> = self.by_name("SELECT name, value FROM settings")?;
        let (shared_folder, good_files) = self.shared_folder()?.unzip();
        Ok(Saved {
            queue: self.queue(&settings)?,
            settings,
            folders: self.rows("SELECT path FROM folders ORDER BY id", path)?,
            waiting: self.waiting()?,
            scanned: self.scanned()?,
            shared_folder,
            good_files: good_files.unwrap_or_default(),
            left_behind: self.left_behind()?,
            ..self.chosen()?
        })
    }

    /// The folder that is shared, with the numbers of its good files. All that the others know stays packed.
    fn shared_folder(&self) -> rusqlite::Result<Option<(PathBuf, Vec<u32>)>> {
        let sql = "SELECT folder AS path, good FROM sharing";
        let read = |row: &Row| {
            let good: String = row.get("good")?;
            Ok((path(row)?, numbers(&good)))
        };
        self.connection.query_row(sql, [], read).optional()
    }

    fn left_behind(&self) -> rusqlite::Result<Vec<(PathBuf, u32)>> {
        let sql = "SELECT folder AS path, id FROM left_behind";
        self.rows(sql, |row| Ok((path(row)?, row.get("id")?)))
    }

    /// Only what can come from another computer.
    pub fn chosen(&self) -> rusqlite::Result<Saved> {
        let singers = self.by_name("SELECT name, used_at FROM singers")?;
        Ok(Saved {
            singers: Singers::new(singers),
            taste: self.taste()?,
            night: self.night()?,
            song_settings: self.rows("SELECT * FROM song_settings", |row| {
                Ok((path(row)?, song_settings(row)?))
            })?,
            ..Saved::default()
        })
    }

    fn queue(&self, settings: &HashMap<String, String>) -> rusqlite::Result<Queue> {
        let sql = "SELECT path, singer, is_placed FROM queue ORDER BY place";
        let entries = self.rows(sql, |row| {
            let (singer, is_placed) = (row.get("singer")?, row.get("is_placed")?);
            Ok(QueueEntry::saved(path(row)?, singer, is_placed))
        })?;
        let singer = settings.get(SINGER).cloned();
        Ok(Queue::new(
            entries,
            singer,
            settings.contains_key(TAKES_TURNS),
        ))
    }

    fn taste(&self) -> rusqlite::Result<Taste> {
        // With `MAX`, SQLite takes the other columns from the row that has it.
        let history = "SELECT path, COUNT(*), MAX(id), sung_at FROM history GROUP BY path";
        let favourites = self.rows("SELECT path FROM favourites", path)?;
        let sung = self.rows(history, |row| {
            let (times, last, at) = (row.get(1)?, row.get(2)?, row.get(3)?);
            Ok((path(row)?, Sung { times, last, at }))
        })?;
        Ok(Taste::new(favourites, sung))
    }

    /// Reads the history from its end, and no further than the night begins.
    fn night(&self) -> rusqlite::Result<Night> {
        let sql = "SELECT * FROM history ORDER BY id DESC";
        let mut statement = self.connection.prepare(sql)?;
        let mut night = Night::default();
        for song in statement.query_map([], sung_song)? {
            if !night.put_before(song?) {
                break;
            }
        }
        Ok(night)
    }

    fn scanned(&self) -> rusqlite::Result<Vec<Scanned>> {
        self.rows("SELECT * FROM scanned", scanned)
    }

    /// What the next scan has to know. The lyrics of a large library would take long to read for this.
    pub fn known(&self) -> rusqlite::Result<HashMap<PathBuf, Known>> {
        let sql =
            "SELECT path, fingerprint, is_available, title IS NOT NULL AS is_song FROM scanned";
        self.rows(sql, |row| {
            let known = Known {
                fingerprint: row.get("fingerprint")?,
                is_song: row.get("is_song")?,
                is_available: row.get("is_available")?,
            };
            Ok((path(row)?, known))
        })
    }

    /// The encodings that the user chose.
    pub fn encodings(&self) -> rusqlite::Result<HashMap<PathBuf, String>> {
        let sql = "SELECT path, encoding FROM song_settings WHERE encoding IS NOT NULL";
        self.rows(sql, |row| Ok((path(row)?, row.get(1)?)))
    }

    /// The songs that something is kept for and that are not here yet.
    pub fn waiting(&self) -> rusqlite::Result<HashSet<Digest>> {
        let mut waiting = HashSet::new();
        for table in KEPT {
            let sql = format!("SELECT DISTINCT path FROM {table} WHERE path LIKE 'digest:%'");
            let paths: Vec<PathBuf> = self.rows(&sql, path)?;
            waiting.extend(paths.iter().filter_map(|path| Digest::waiting_at(path)));
        }
        Ok(waiting)
    }

    /// About a song that comes to this path. It may read all that is shared, so ask once for each song.
    pub fn meets(&self, path: &Path, digest: &Digest) -> rusqlite::Result<Meets> {
        let sql = "SELECT COUNT(*) FROM history WHERE path = ?2
            AND sung_at IN (SELECT sung_at FROM history WHERE path = ?1)";
        let waiting = digest.waiting_path();
        let paths = params![text(path), text(&waiting)];
        let twice = self.connection.query_row(sql, paths, |row| row.get(0))?;
        let gives_way = gives_way(&self.connection, path, digest)?;
        Ok(Meets { twice, gives_way })
    }

    pub fn kept(&self) -> rusqlite::Result<Kept> {
        Ok(Kept {
            favourites: self.rows("SELECT path FROM favourites", path)?,
            history: self.rows("SELECT * FROM history ORDER BY id", sung_song)?,
            song_settings: self.rows("SELECT * FROM song_settings", |row| {
                Ok((path(row)?, tuned(row)?))
            })?,
            made_here: self.rows("SELECT path FROM made_here", path)?,
            singers: self.by_name("SELECT name, used_at FROM singers")?,
            settings: self.by_name("SELECT name, value FROM settings")?,
        })
    }

    pub fn files(&self) -> rusqlite::Result<Files> {
        files(&self.connection)
    }

    /// Puts this in the place of everything that is kept, and adds a folder when there is one. All of it or nothing. The
    /// favourites that came with a backup are also given alone, each at the song itself.
    pub fn replace_kept(
        &mut self,
        kept: &Kept,
        favourites: &BTreeSet<PathBuf>,
        folder: Option<&Path>,
    ) -> rusqlite::Result<()> {
        let transaction = self.connection.transaction()?;
        save_kept(&transaction, kept)?;
        share_favourites(&transaction, favourites)?;
        if let Some(folder) = folder {
            save(&transaction, &Change::Folder(folder.to_owned(), true))?;
        }
        transaction.commit()
    }

    /// This computer among the ones that share a folder. `None` when nobody chose one.
    pub fn member(&self) -> rusqlite::Result<Option<Member>> {
        member(&self.connection)
    }

    /// Saves what came of bringing everything together, or nothing. In the middle of a scan, the look before still counts as the
    /// last one.
    pub fn save_together(
        &mut self,
        before: &Kept,
        after: &Kept,
        member: &Member,
        files: &Files,
    ) -> Result<(), SyncFailure> {
        let shared = pack(member)?;
        let transaction = self.connection.transaction()?;
        save_difference(&transaction, before, after)?;
        // Before the member, which says whether this is the first look.
        save_marked(&transaction, files.is_partial)?;
        save_member(&transaction, member, shared)?;
        if !files.is_partial {
            save_last_look(&transaction, files)?;
        }
        Ok(transaction.commit()?)
    }

    /// Saves what a last look made of everything, and ends the sharing. The file of this computer is still in the folder.
    /// That is remembered until [`Store::forget_left`].
    pub fn stop_sharing(&mut self, before: &Kept, after: &Kept) -> rusqlite::Result<()> {
        let transaction = self.connection.transaction()?;
        save_difference(&transaction, before, after)?;
        transaction.execute_batch(
            "INSERT OR IGNORE INTO left_behind SELECT folder, id FROM sharing;
             DELETE FROM sharing;
             DELETE FROM last_look;
             DELETE FROM last_unread;
             UPDATE song_settings SET is_from_before = 0, song = NULL;",
        )?;
        transaction.commit()
    }

    pub fn forget_left(&self, folder: &Path, id: u32) -> rusqlite::Result<()> {
        let sql = "DELETE FROM left_behind WHERE folder = ? AND id = ?";
        run(&self.connection, sql, params![text(folder), id])
    }

    pub fn forget_all_left(&self) -> rusqlite::Result<()> {
        run(&self.connection, "DELETE FROM left_behind", params![])
    }

    fn by_name<T: FromSql, C: FromIterator<(String, T)>>(&self, sql: &str) -> rusqlite::Result<C> {
        self.rows(sql, |row| Ok((row.get(0)?, row.get(1)?)))
    }

    fn rows<T, C: FromIterator<T>>(
        &self,
        sql: &str,
        read: impl FnMut(&Row) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<C> {
        rows(&self.connection, sql, read)
    }

    /// Saves all of the changes or none.
    pub fn save<'a>(
        &mut self,
        changes: impl IntoIterator<Item = &'a Change>,
    ) -> rusqlite::Result<()> {
        let transaction = self.connection.transaction()?;
        for change in changes {
            save(&transaction, change)?;
        }
        transaction.commit()
    }

    /// Makes saving fail, as a full disk does.
    #[cfg(test)]
    pub fn refuse_changes(&self, refuse: bool) {
        let pragma = self.connection.pragma_update(None, "query_only", refuse);
        pragma.unwrap();
    }
}

fn rows<T, C: FromIterator<T>>(
    db: &Connection,
    sql: &str,
    read: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> rusqlite::Result<C> {
    db.prepare(sql)?.query_map([], read)?.collect()
}

/// The songs of the last look that are in a file now which cannot be read, as far as its size and time say that, and these files.
/// Only a song that waited by then can be in one that looked the same at the last look.
fn unread(db: &Connection) -> rusqlite::Result<(HashMap<Digest, String>, Vec<PathBuf>)> {
    let files = may_have_songs(db)?;
    if files.is_empty() {
        return Ok(Default::default());
    }
    let looks = files.iter();
    let looks: HashSet<_> = looks
        .map(|(_, file, is_new)| (sizes_and_times(file), *is_new))
        .collect();
    let sql = "SELECT path, fingerprint, song FROM last_look WHERE fingerprint <> ''";
    let last: Vec<(PathBuf, String, String)> = rows(db, sql, path_and_two)?;
    let songs = last.into_iter().filter(|(path, file, _)| {
        let is_there = |is_new| looks.contains(&(sizes_and_times(file), is_new));
        is_there(true) || Digest::waiting_at(path).is_some() && is_there(false)
    });
    let songs = songs.filter_map(|(_, file, song)| Some((Digest::from_text(&song)?, file)));
    let songs: HashMap<_, _> = songs.collect();
    let found: HashSet<_> = songs.values().map(|file| sizes_and_times(file)).collect();
    let awaited = files.iter();
    let awaited = awaited.filter(|(_, file, _)| found.contains(&sizes_and_times(file)));
    let awaited = awaited.map(|(path, ..)| path.clone()).collect();
    Ok((songs, awaited))
}

/// The files that cannot be read and may have a song of the last look, each with whether that is new since then. One that looked
/// the same there already is a copy, or another song with the same size and time, when no song waited for it.
fn may_have_songs(db: &Connection) -> rusqlite::Result<Vec<(PathBuf, String, bool)>> {
    let unread: Vec<(PathBuf, String, bool)> = rows(db, &unread_files(), path_and_two)?;
    if unread.is_empty() {
        return Ok(unread);
    }
    let sql = "SELECT path, fingerprint, 0 FROM last_look UNION ALL SELECT * FROM last_unread";
    let old: Vec<(PathBuf, String, bool)> = rows(db, sql, path_and_two)?;
    let old = old.iter();
    let old: HashMap<_, _> = old
        .map(|(path, file, is_awaited)| ((path, sizes_and_times(file)), *is_awaited))
        .collect();
    let files = unread.iter().filter_map(|(path, file, _)| {
        let is_awaited = old.get(&(path, sizes_and_times(file)));
        let may_have = is_awaited.is_none_or(|is_awaited| *is_awaited);
        may_have.then(|| (path.clone(), file.clone(), is_awaited.is_none()))
    });
    Ok(files.collect())
}

/// Asks for the files that are there and cannot be read. No song waits for them so far.
fn unread_files() -> String {
    format!("SELECT path, fingerprint, 0 FROM scanned WHERE fingerprint LIKE '%{UNREAD}'")
}

fn path_and_two<A: FromSql, B: FromSql>(row: &Row) -> rusqlite::Result<(PathBuf, A, B)> {
    Ok((path(row)?, row.get(1)?, row.get(2)?))
}

fn files(db: &Connection) -> rusqlite::Result<Files> {
    let (unread, awaited) = unread(db)?;
    Ok(Files {
        digests: songs_at(db, "SELECT path, digest FROM digests")?,
        here: rows(db, "SELECT path FROM scanned", path)?,
        away: rows(db, "SELECT path FROM scanned WHERE NOT is_available", path)?,
        is_partial: false,
        is_last: false,
        unread,
        awaited,
        last_look: songs_at(db, "SELECT path, song FROM last_look")?,
        marked: songs_at(db, MARKED)?,
    })
}

fn songs_at(db: &Connection, sql: &str) -> rusqlite::Result<HashMap<PathBuf, Digest>> {
    let songs: Vec<_> = rows(db, sql, |row| Ok((path(row)?, row.get::<_, String>(1)?)))?;
    let songs = songs.into_iter();
    let songs = songs.filter_map(|(path, song)| Some((path, Digest::from_text(&song)?)));
    Ok(songs.collect())
}

/// It finds each row by its path. All files can have a new time at once, as on a copy of a drive.
const LOOK_AT_SONGS: &str = "INSERT OR REPLACE INTO last_look (path, song, fingerprint)
    SELECT path, digest, scanned.fingerprint FROM digests JOIN scanned USING (path)
    WHERE is_available
        AND NOT EXISTS (SELECT 1 FROM last_look AS last WHERE last.path = scanned.path
            AND last.song = digest AND last.fingerprint = scanned.fingerprint)";

/// Writes down which song is where, for the next look. About a file out of reach, the last one still counts. A song that seems
/// to be in a file which cannot be read is at no path, and stays known by itself until somebody can read that, or finds the song
/// elsewhere.
fn save_last_look(db: &Connection, files: &Files) -> rusqlite::Result<()> {
    let gone = "DELETE FROM last_look WHERE path NOT IN (SELECT path FROM scanned)";
    run(db, gone, params![])?;
    run(db, LOOK_AT_SONGS, params![])?;
    for (song, fingerprint) in &files.unread {
        let sql = "INSERT INTO last_look (path, song, fingerprint) VALUES (?, ?, ?)";
        let path = song.waiting_path();
        run(db, sql, params![text(&path), song.as_str(), fingerprint])?;
    }
    let found = "DELETE FROM last_look WHERE path LIKE 'digest:%'
        AND song IN (SELECT digest FROM digests JOIN scanned USING (path) WHERE is_available)";
    run(db, found, params![])?;
    save_last_unread(db, &files.awaited)
}

/// Writes down which files could not be read at this look, and in which of them a song may be.
fn save_last_unread(db: &Connection, awaited: &[PathBuf]) -> rusqlite::Result<()> {
    run(db, "DELETE FROM last_unread", params![])?;
    let new = format!("INSERT INTO last_unread {}", unread_files());
    run(db, &new, params![])?;
    run_each(
        db,
        "UPDATE last_unread SET is_awaited = 1 WHERE path = ?",
        awaited,
    )
}

/// From now on, each favourite is marked for the song that is in its file now. At the first look all of them went along for
/// that one. Later, the ones out of reach still wait, and in the middle of a scan all do.
fn save_marked(db: &Connection, is_partial: bool) -> rusqlite::Result<()> {
    let sql = "UPDATE favourites SET song = digests.digest FROM digests
        WHERE digests.path = favourites.path
            AND (NOT EXISTS (SELECT 1 FROM sharing WHERE shared IS NOT NULL)
                OR NOT ?1 AND favourites.path IN (SELECT path FROM scanned WHERE is_available))";
    run(db, sql, params![is_partial])
}

/// Opens the file and checks that SQLite can read all of it.
fn connect(path: &Path) -> Result<Connection, Fault> {
    let connection = Connection::open(path)?;
    // Closing would write the log into a database that turns out to be damaged.
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    // Time for a Qaraoke that is closing. The user waits too.
    connection.busy_timeout(Duration::from_secs(1))?;
    // A kill loses nothing. When the power fails, the last changes may be lost.
    connection.execute_batch(
        "PRAGMA locking_mode = EXCLUSIVE;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA secure_delete = ON;
         PRAGMA checkpoint_fullfsync = ON;",
    )?;
    let check: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if check == "ok" {
        Ok(connection)
    } else {
        Err(Fault::Damaged)
    }
}

fn save(db: &Connection, change: &Change) -> rusqlite::Result<()> {
    match change {
        Change::Folder(path, is_in) => {
            let add = "INSERT OR IGNORE INTO folders (path) VALUES (?)";
            let remove = "DELETE FROM folders WHERE path = ?";
            add_or_remove(db, path, *is_in, [add, remove])
        }
        Change::Scanned(scanned, files) => save_scanned(db, scanned, files.as_ref()),
        Change::Available(path, is_available, unread) => {
            let sql = "UPDATE scanned SET is_available = ?, fingerprint = coalesce(?, fingerprint)
                WHERE path = ?";
            run(db, sql, params![is_available, unread, text(path)])
        }
        Change::Gone(paths) => save_gone(db, paths),
        Change::SongSettings(path, tuned) => save_song_settings(db, path, tuned),
        Change::Setting(name, value) => save_setting(db, name, Some(value)),
        Change::Queue(queue) => save_queue(db, queue),
        Change::Taste(change) => save_taste(db, change),
    }
}

fn run(db: &Connection, sql: &str, values: &[&dyn ToSql]) -> rusqlite::Result<()> {
    db.execute(sql, values).map(|_| ())
}

fn add_or_remove(
    db: &Connection,
    path: &Path,
    is_in: bool,
    [add, remove]: [&str; 2],
) -> rusqlite::Result<()> {
    run(db, if is_in { add } else { remove }, params![text(path)])
}

/// Runs it once for each path.
fn run_each(db: &Connection, sql: &str, paths: &[PathBuf]) -> rusqlite::Result<()> {
    let mut paths = paths.iter();
    paths.try_for_each(|path| run(db, sql, params![text(path)]))
}

/// The digest stays when something is kept for the song.
fn save_gone(db: &Connection, paths: &[PathBuf]) -> rusqlite::Result<()> {
    run_each(db, "DELETE FROM scanned WHERE path = ?", paths)?;
    let kept = KEPT.map(|table| format!(" UNION SELECT path FROM {table}"));
    let sql = format!(
        "DELETE FROM digests WHERE path NOT IN (SELECT path FROM scanned{})",
        kept.concat()
    );
    run(db, &sql, params![])
}

/// Whether the settings at this path are older than the ones that wait for the song that is there now. Nobody chose them
/// here since the last look.
fn gives_way(db: &Connection, path: &Path, song: &Digest) -> rusqlite::Result<bool> {
    let sql = "SELECT * FROM song_settings WHERE path = ?1
        AND EXISTS (SELECT 1 FROM song_settings WHERE path = ?2)";
    let waiting = song.waiting_path();
    let here = db.query_row(sql, params![text(path), text(&waiting)], tuned);
    let origin = here.optional()?.map(|tuned| tuned.origin);
    // What the other computers know takes long to read, and is not needed for most songs.
    let Some(origin) = origin.filter(|origin| *origin != Origin::Chosen) else {
        return Ok(false);
    };
    let shared = member(db)?.and_then(|member| member.shared);
    Ok(shared.is_some_and(|shared| match origin {
        Origin::SharedFor(before) => shared.moved(&before, song).is_none(),
        _ => true,
    }))
}

/// Moves what was kept for a song to its path. What is there already stays, but for settings that are older.
fn save_found(
    db: &Connection,
    path: &Path,
    song: &Digest,
    gives_way: bool,
) -> rusqlite::Result<()> {
    let waiting = song.waiting_path();
    let (path, waiting) = (text(path), text(&waiting));
    // Of two that are the same, the other computers may know only the one that goes.
    let known_as = "UPDATE history SET song = (SELECT other.song FROM history AS other
            WHERE other.path = ?2 AND other.sung_at = history.sung_at)
        WHERE path = ?1 AND song IS NULL
            AND sung_at IN (SELECT sung_at FROM history WHERE path = ?2)";
    run(db, known_as, params![path, waiting])?;
    let twice = "DELETE FROM history WHERE path = ?2
        AND sung_at IN (SELECT sung_at FROM history WHERE path = ?1)";
    run(db, twice, params![path, waiting])?;
    if gives_way {
        // What somebody chose since that was asked stays.
        let sql =
            "DELETE FROM song_settings WHERE path = ? AND (is_from_before OR song IS NOT NULL)";
        run(db, sql, params![path])?;
    }
    // The mark that is here may be the one of a song that had this name before. Now it is also the one that waited.
    let marked = "UPDATE favourites SET song = ?1
        WHERE path = ?2 AND EXISTS (SELECT 1 FROM favourites WHERE path = ?3)";
    run(db, marked, params![song.as_str(), path, waiting])?;
    for table in KEPT {
        let sql = format!("UPDATE OR IGNORE {table} SET path = ?1 WHERE path = ?2");
        run(db, &sql, params![path, waiting])?;
        let sql = format!("DELETE FROM {table} WHERE path = ?");
        run(db, &sql, params![waiting])?;
    }
    Ok(())
}

fn save_kept(db: &Connection, kept: &Kept) -> rusqlite::Result<()> {
    // Nobody marks them now, and the ones that were here stay marked for their song.
    let before = rows(db, "SELECT path FROM favourites", path)?;
    save_favourites_difference(db, &before, &kept.favourites)?;
    for table in KEPT.iter().filter(|table| **table != "favourites") {
        run(db, &format!("DELETE FROM {table}"), params![])?;
    }
    let mut changes = changes(kept);
    changes.try_for_each(|change| save(db, &change))
}

/// What to save for all of it but the favourites, with new ids for the history. The library is closed, and [`make_room`]
/// puts them apart when it opens.
fn changes(kept: &Kept) -> impl Iterator<Item = Change> {
    let made_here = kept.made_here.iter().cloned().map(TasteChange::MadeHere);
    let history = (1..).zip(kept.history.iter().cloned());
    let history = history.map(|(id, song)| TasteChange::Sung(SungSong { id, ..song }));
    let singers = kept.singers.iter();
    let singers = singers.map(|(name, at)| TasteChange::Singer(name.clone(), *at));
    let taste = made_here.chain(history).chain(singers);

    let songs = kept.song_settings.clone().into_iter();
    let songs = songs.map(|(path, tuned)| Change::SongSettings(path, tuned));
    let settings = kept.settings.clone().into_iter();
    let settings = settings.map(|(name, value)| Change::Setting(name, value));
    taste.map(Change::Taste).chain(songs).chain(settings)
}

fn save_scanned(
    db: &Connection,
    scanned: &Scanned,
    files: Option<&InFiles>,
) -> rusqlite::Result<()> {
    if let Some(files) = files {
        save_in_files(db, &scanned.path, files)?;
    }
    let (details, reason) = match &scanned.content {
        Content::Song(details) => (Some(details), None),
        Content::Skipped(reason) => (None, Some(reason)),
    };
    run(
        db,
        "INSERT OR REPLACE INTO scanned VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            text(&scanned.path),
            scanned.fingerprint,
            scanned.is_available,
            details.map(|details| &details.title),
            details.and_then(|details| details.artist.as_ref()),
            details.and_then(|details| details.code.as_ref()),
            reason,
            details.map(|details| &details.lyrics),
        ],
    )
}

/// What is in the files at this path from now on. What belongs to the song of before is noted first.
fn save_in_files(
    db: &Connection,
    path: &Path,
    InFiles { digest, awaited }: &InFiles,
) -> rusqlite::Result<()> {
    // The entries from before the song was edited stay the same ones for the other computers and for a backup.
    let keep = "UPDATE history SET song = (SELECT digest FROM digests WHERE path = ?1)
        WHERE path = ?1 AND song IS NULL";
    run(db, keep, params![text(path)])?;
    bring_mark(db, path, digest)?;
    let sql = "INSERT OR REPLACE INTO digests VALUES (?, ?)";
    run(db, sql, params![text(path), digest.as_str()])?;
    // Nobody had read the song when it was marked.
    let marked = "UPDATE favourites SET song = ? WHERE path = ? AND song IS NULL";
    run(db, marked, params![digest.as_str(), text(path)])?;
    if let Some(meets) = awaited {
        save_found(db, path, digest, meets.gives_way)?;
    }
    Ok(())
}

/// Another song is in the file at this path from now on, and it may be the one of before after an edit. When that one is a
/// favourite which got this name since the last look, its mark is still at the old name. It comes here, so that the next look
/// finds it where the edit is. It stays where it is when a file of the song is marked itself.
fn bring_mark(db: &Connection, path: &Path, now: &Digest) -> rusqlite::Result<()> {
    // The cross join reads the one row about the sharing first, so without a folder this ends there.
    let sql = "SELECT digest FROM sharing CROSS JOIN digests AS old
        WHERE shared IS NOT NULL AND old.path = ?1 AND digest <> ?2
        AND digest IN (SELECT song FROM favourites)
        AND NOT EXISTS (SELECT 1 FROM last_look AS last WHERE last.path = old.path AND last.song = digest)
        AND NOT EXISTS (SELECT 1 FROM favourites JOIN scanned USING (path) JOIN digests USING (path)
            WHERE digests.digest = old.digest)";
    let values = params![text(path), now.as_str()];
    let before = db.query_row(sql, values, |row| row.get::<_, String>(0));
    let before = before.optional()?;
    let Some(before) = before.and_then(|song| Digest::from_text(&song)) else {
        return Ok(());
    };
    // Somebody may have taken it away since. This takes long to read, and is not needed for most songs.
    let shared = member(db)?.and_then(|member| member.shared);
    if shared.is_some_and(|shared| shared.favourites.contains_key(&before)) {
        let sql = "INSERT OR IGNORE INTO favourites (path, song) VALUES (?, ?)";
        run(db, sql, params![text(path), before.as_str()])?;
    }
    Ok(())
}

fn save_song_settings(
    db: &Connection,
    path: &Path,
    Tuned { settings, origin }: &Tuned,
) -> rusqlite::Result<()> {
    let song = match origin {
        Origin::SharedFor(song) => Some(song.as_str()),
        Origin::Chosen | Origin::FromBefore => None,
    };
    run(
        db,
        "INSERT OR REPLACE INTO song_settings
            (path, key, speed, has_guide_melody, guide_channel, lyric_offset_ms, encoding,
                is_from_before, song)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            text(path),
            settings.key,
            settings.speed,
            settings.has_guide_melody,
            settings.guide_channel,
            settings.lyric_offset_ms,
            settings.encoding,
            *origin == Origin::FromBefore,
            song,
        ],
    )
}

/// Without a value, the setting goes.
fn save_setting(db: &Connection, name: &str, value: Option<&str>) -> rusqlite::Result<()> {
    match value {
        Some(value) => {
            let sql = "INSERT OR REPLACE INTO settings VALUES (?, ?)";
            run(db, sql, params![name, value])
        }
        None => run(db, "DELETE FROM settings WHERE name = ?", params![name]),
    }
}

fn save_queue(db: &Connection, queue: &Queue) -> rusqlite::Result<()> {
    run(db, "DELETE FROM queue", params![])?;
    let sql = "INSERT INTO queue (path, singer, is_placed) VALUES (?, ?, ?)";
    for entry in queue.entries() {
        run(
            db,
            sql,
            params![text(&entry.path), entry.singer, entry.is_placed],
        )?;
    }
    save_setting(db, SINGER, queue.singer())?;
    save_setting(db, TAKES_TURNS, queue.takes_turns().then_some("on"))
}

fn save_taste(db: &Connection, change: &TasteChange) -> rusqlite::Result<()> {
    match change {
        TasteChange::Favourite(path, is_favourite) => save_favourite(db, path, *is_favourite),
        TasteChange::Sung(song) => {
            let sql =
                "INSERT OR REPLACE INTO history (id, path, singer, sung_at, seconds, score, song)
                VALUES (?, ?, ?, ?, ?, ?, ?)";
            let SungSong {
                id,
                path,
                singer,
                at,
                seconds,
                score,
                song,
            } = song;
            let song = song.as_ref().map(Digest::as_str);
            let entry = params![id, text(path), singer, at, seconds, score, song];
            run(db, sql, entry)
        }
        // An entry that was cleared in the meantime does not come back.
        TasteChange::Heard(id, seconds) => {
            let sql = "UPDATE history SET seconds = ? WHERE id = ?";
            run(db, sql, params![seconds, id])
        }
        // A name that was deleted in the meantime takes the score along.
        TasteChange::Score(id, score) => {
            let sql = "UPDATE history SET score = ? WHERE id = ? AND singer IS NOT NULL";
            run(db, sql, params![score, id])
        }
        TasteChange::ClearHistory(unseen) => clear_history(db, unseen),
        TasteChange::Singer(name, at) => {
            let sql = "INSERT OR REPLACE INTO singers VALUES (?, ?)";
            run(db, sql, params![name, at])
        }
        TasteChange::ForgetSinger(name, queue) => forget_singer(db, name, queue),
        TasteChange::MadeHere(path) => {
            let sql = "INSERT OR IGNORE INTO made_here VALUES (?)";
            run(db, sql, params![text(path)])
        }
    }
}

fn put_favourite(db: &Connection, path: &Path, is_favourite: bool) -> rusqlite::Result<()> {
    if !is_favourite {
        let sql = "DELETE FROM favourites WHERE path = ?";
        return run(db, sql, params![text(path)]);
    }
    let song = song_at(db, path)?;
    let song = song.as_ref().map(Digest::as_str);
    let sql = "INSERT OR IGNORE INTO favourites (path, song) VALUES (?, ?)";
    run(db, sql, params![text(path), song])
}

fn save_favourite(db: &Connection, path: &Path, is_favourite: bool) -> rusqlite::Result<()> {
    let sql = "SELECT song FROM favourites WHERE path = ?";
    let marked = db.query_row(sql, params![text(path)], |row| row.get(0));
    let marked: Option<String> = marked.optional()?.flatten();
    let marked = marked.and_then(|song| Digest::from_text(&song));
    put_favourite(db, path, is_favourite)?;
    share(db, |shared, computer| {
        if is_favourite {
            mark_favourite(db, path, shared, computer)
        } else {
            take_favourite(db, path, marked.as_ref(), shared)
        }
    })
}

/// The song is one from now on, also when its file gets another name before the next look.
fn mark_favourite(
    db: &Connection,
    path: &Path,
    shared: &mut Shared,
    computer: u32,
) -> rusqlite::Result<()> {
    let song = song_at(db, path)?;
    if let Some((song, mut random)) = song.zip(sync::random().ok()) {
        shared.mark_favourite(song, computer, &mut random);
    }
    Ok(())
}

/// The favourites of a backup go along with their songs from now on, whatever names their files have at the next look.
fn share_favourites(db: &Connection, favourites: &BTreeSet<PathBuf>) -> rusqlite::Result<()> {
    share(db, |shared, computer| {
        let songs = || {
            let paths = favourites.iter();
            paths.filter_map(|path| Digest::waiting_at(path))
        };
        let random = sync::random().into_iter();
        random.for_each(|mut random| shared.bring_favourites(songs(), computer, &mut random));
        Ok(())
    })
}

/// The song is no favourite any more on the other computers either, unless another copy of it still is one here. The mark at
/// this path was made for the song `marked`.
fn take_favourite(
    db: &Connection,
    path: &Path,
    marked: Option<&Digest>,
    shared: &mut Shared,
) -> rusqlite::Result<()> {
    let Some(song) = song_at(db, path)? else {
        return Ok(());
    };
    // A mark at a name that the file had before is no copy.
    let sql = "DELETE FROM favourites WHERE path NOT IN (SELECT path FROM scanned)
        AND (song = ?1 OR path IN (SELECT path FROM digests WHERE digest = ?1))";
    run(db, sql, params![song.as_str()])?;
    let sql = "SELECT COUNT(*) FROM favourites JOIN scanned USING (path) JOIN digests USING (path)
        WHERE digest = ?";
    let copies: u32 = db.query_row(sql, params![song.as_str()], |row| row.get(0))?;
    if copies == 0 {
        shared.take_favourite(&song, marked.filter(|marked| **marked != song));
    }
    Ok(())
}

/// What is in the files of the song at this path, also of one that is not here yet.
fn song_at(db: &Connection, path: &Path) -> rusqlite::Result<Option<Digest>> {
    let sql = "SELECT digest FROM digests WHERE path = ?";
    let digest = db.query_row(sql, params![text(path)], |row| row.get::<_, String>(0));
    let digest = digest.optional()?;
    let digest = digest.and_then(|digest| Digest::from_text(&digest));
    Ok(digest.or_else(|| Digest::waiting_at(path)))
}

/// Leaves the entries with these ids, which came from another computer in this moment.
fn clear_history(db: &Connection, unseen: &BTreeSet<i64>) -> rusqlite::Result<()> {
    share(db, |shared, _| {
        // The ones that stay here go in again at the next look.
        shared.clear_history();
        Ok(())
    })?;
    let ids: Vec<i64> = rows(db, "SELECT id FROM history", |row| row.get(0))?;
    let seen = ids.into_iter().filter(|id| !unseen.contains(id));
    remove_sung(db, seen)
}

fn remove_sung(db: &Connection, mut ids: impl Iterator<Item = i64>) -> rusqlite::Result<()> {
    ids.try_for_each(|id| run(db, "DELETE FROM history WHERE id = ?", params![id]))
}

/// Tells the other computers that somebody marked a favourite or took something away here. They hear of everything else by
/// itself. Does nothing when no folder is shared.
fn share(
    db: &Connection,
    change: impl FnOnce(&mut Shared, u32) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    let Some(mut member) = member(db)? else {
        return Ok(());
    };
    let computer = member.id;
    let shared = member.shared.as_mut();
    shared.map(|shared| change(shared, computer)).transpose()?;
    // What is taken away always fits: it goes from one list to another one that is counted with it, and the few writes that an
    // edit brings have room that others cannot fill. A mark without room is seen at the next look, which says so.
    let shared = pack(&member).ok();
    shared.map_or(Ok(()), |shared| save_member(db, &member, shared))
}

fn member(db: &Connection) -> rusqlite::Result<Option<Member>> {
    let read = |row: &Row| {
        let notices: String = row.get("notices")?;
        let good: String = row.get("good")?;
        let shared: Option<Vec<u8>> = row.get("shared")?;
        Ok(Member {
            folder: row.get::<_, String>("folder").map(PathBuf::from)?,
            id: row.get("id")?,
            notices: numbers(&notices),
            good: numbers(&good),
            // Nobody else writes it. Should it be unreadable all the same, the next look is like the first one.
            shared: shared.and_then(|shared| Shared::from_bytes(&shared).ok()),
        })
    };
    db.query_row("SELECT * FROM sharing", [], read).optional()
}

fn numbers<C: FromIterator<u32>>(text: &str) -> C {
    text.split_whitespace().flat_map(str::parse).collect()
}

fn pack(member: &Member) -> Result<Option<Vec<u8>>, SyncFailure> {
    let shared = member.shared.as_ref();
    let shared = shared.map(|shared| shared.to_bytes(Vec::new())).transpose();
    shared.map_err(|_| SyncFailure::TooLarge)
}

fn save_member(db: &Connection, member: &Member, shared: Option<Vec<u8>>) -> rusqlite::Result<()> {
    let notices: Vec<_> = member.notices.iter().map(u32::to_string).collect();
    let good: Vec<_> = member.good.iter().map(u32::to_string).collect();
    let (folder, notices, good) = (text(&member.folder), notices.join(" "), good.join(" "));
    let values = params![folder, member.id, notices, good, shared];
    let sql = "INSERT OR REPLACE INTO sharing (one, folder, id, notices, good, shared)
        VALUES (1, ?, ?, ?, ?, ?)";
    run(db, sql, values)
}

/// Saves only what is not the same, and tells no other computer that something was taken away.
fn save_difference(db: &Connection, before: &Kept, after: &Kept) -> rusqlite::Result<()> {
    save_favourites_difference(db, &before.favourites, &after.favourites)?;
    for (path, is_made_here) in changed(&before.made_here, &after.made_here) {
        let add = "INSERT OR IGNORE INTO made_here VALUES (?)";
        let remove = "DELETE FROM made_here WHERE path = ?";
        add_or_remove(db, path, is_made_here, [add, remove])?;
    }
    save_settings_difference(db, &before.song_settings, &after.song_settings)?;
    save_names_difference(db, &before.singers, &after.singers)?;
    save_names_in_queue(db, &before.singers, &after.singers)?;
    save_history_difference(db, &before.history, &after.history)
}

fn save_favourites_difference(
    db: &Connection,
    before: &BTreeSet<PathBuf>,
    after: &BTreeSet<PathBuf>,
) -> rusqlite::Result<()> {
    let mut changed = changed(before, after);
    changed.try_for_each(|(path, is_favourite)| put_favourite(db, path, is_favourite))
}

fn save_settings_difference(
    db: &Connection,
    before: &BTreeMap<PathBuf, Tuned>,
    after: &BTreeMap<PathBuf, Tuned>,
) -> rusqlite::Result<()> {
    for path in before.keys().filter(|path| !after.contains_key(*path)) {
        let sql = "DELETE FROM song_settings WHERE path = ?";
        run(db, sql, params![text(path)])?;
    }
    let mut new = after
        .iter()
        .filter(|(path, tuned)| before.get(*path) != Some(tuned));
    new.try_for_each(|(path, tuned)| save_song_settings(db, path, tuned))
}

fn save_names_difference(
    db: &Connection,
    before: &HashMap<String, i64>,
    after: &HashMap<String, i64>,
) -> rusqlite::Result<()> {
    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        run(db, "DELETE FROM singers WHERE name = ?", params![name])?;
    }
    let mut new = after
        .iter()
        .filter(|(name, at)| before.get(*name) != Some(at));
    new.try_for_each(|(name, at)| save_taste(db, &TasteChange::Singer(name.clone(), *at)))
}

/// The interface does the same to its queue later, and the app may end before that. Of two ways to write one name the queue
/// takes the one that stays. A name that is in neither list stays as it is.
fn save_names_in_queue(
    db: &Connection,
    before: &HashMap<String, i64>,
    after: &HashMap<String, i64>,
) -> rusqlite::Result<()> {
    let gone = before.keys().map(|name| (known_as(name), None));
    let here = after.keys().map(|name| (known_as(name), Some(name)));
    let mut names: HashMap<_, _> = gone.chain(here).collect();
    // Names in which nobody sees anything are not one name.
    names.remove("");
    let written = |singer: &String| names.get(&known_as(singer)).copied();
    let sql = "SELECT DISTINCT singer FROM queue WHERE singer IS NOT NULL";
    let singers: Vec<String> = rows(db, sql, |row| row.get(0))?;
    for singer in singers {
        if let Some(name) = written(&singer) {
            let sql = "UPDATE queue SET singer = ? WHERE singer = ?";
            run(db, sql, params![name, singer])?;
        }
    }
    let sql = "SELECT name, value FROM settings";
    let settings: HashMap<String, String> = rows(db, sql, |row| Ok((row.get(0)?, row.get(1)?)))?;
    let next = settings.get(SINGER).and_then(written);
    next.map_or(Ok(()), |name| {
        save_setting(db, SINGER, name.map(String::as_str))
    })
}

fn save_history_difference(
    db: &Connection,
    before: &[SungSong],
    after: &[SungSong],
) -> rusqlite::Result<()> {
    let mut old: HashMap<_, _> = before.iter().map(|sung| (sung.id, sung)).collect();
    for sung in after {
        if old.remove(&sung.id) != Some(sung) {
            save_taste(db, &TasteChange::Sung(sung.clone()))?;
        }
    }
    remove_sung(db, old.into_keys())
}

/// What came and what went, each with whether it is there now.
fn changed<'a>(
    before: &'a BTreeSet<PathBuf>,
    after: &'a BTreeSet<PathBuf>,
) -> impl Iterator<Item = (&'a PathBuf, bool)> {
    let gone = before.difference(after).map(|path| (path, false));
    gone.chain(after.difference(before).map(|path| (path, true)))
}

/// The songs stay in the history, without the scores.
fn forget_singer(db: &Connection, name: &str, queue: &Queue) -> rusqlite::Result<()> {
    share(db, |shared, _| {
        shared.forget_name(name);
        Ok(())
    })?;
    run(db, "DELETE FROM singers WHERE name = ?", params![name])?;
    let sql = "UPDATE history SET singer = NULL, score = NULL WHERE singer = ?";
    run(db, sql, params![name])?;
    save_queue(db, queue)
}

/// A scan skips names that are not Unicode, so nothing is lost here for a song.
fn text(path: &Path) -> std::borrow::Cow<'_, str> {
    path.to_string_lossy()
}

fn path(row: &Row) -> rusqlite::Result<PathBuf> {
    row.get::<_, String>("path").map(PathBuf::from)
}

fn sung_song(row: &Row) -> rusqlite::Result<SungSong> {
    let song: Option<String> = row.get("song")?;
    Ok(SungSong {
        id: row.get("id")?,
        path: path(row)?,
        singer: row.get("singer")?,
        at: row.get("sung_at")?,
        seconds: row.get("seconds")?,
        score: row.get("score")?,
        song: song.and_then(|song| Digest::from_text(&song)),
    })
}

fn scanned(row: &Row) -> rusqlite::Result<Scanned> {
    let content = match row.get("skip_reason")? {
        Some(reason) => Content::Skipped(reason),
        None => Content::Song(details(row)?),
    };
    Ok(Scanned {
        path: path(row)?,
        fingerprint: row.get("fingerprint")?,
        is_available: row.get("is_available")?,
        content,
    })
}

fn details(row: &Row) -> rusqlite::Result<SongDetails> {
    Ok(SongDetails {
        title: row.get("title")?,
        artist: row.get("artist")?,
        code: row.get("code")?,
        // A song from an older version has none until it is read again.
        lyrics: row.get::<_, Option<_>>("lyrics")?.unwrap_or_default(),
    })
}

fn tuned(row: &Row) -> rusqlite::Result<Tuned> {
    let song: Option<String> = row.get("song")?;
    let song = song.and_then(|song| Digest::from_text(&song));
    let origin = if row.get("is_from_before")? {
        Origin::FromBefore
    } else {
        song.map_or(Origin::Chosen, Origin::SharedFor)
    };
    Ok(Tuned {
        settings: song_settings(row)?,
        origin,
    })
}

fn song_settings(row: &Row) -> rusqlite::Result<SongSettings> {
    Ok(SongSettings {
        key: row.get("key")?,
        speed: row.get("speed")?,
        has_guide_melody: row.get("has_guide_melody")?,
        guide_channel: row.get("guide_channel")?,
        lyric_offset_ms: row.get("lyric_offset_ms")?,
        encoding: row.get("encoding")?,
    })
}

fn update_schema(connection: &mut Connection) -> Result<(), Fault> {
    let version: i32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let version = usize::try_from(version).map_err(|_| Fault::Damaged)?;
    let steps = STEPS.get(version..).ok_or(Fault::Other(OpenError::Newer))?;
    let transaction = connection.transaction()?;
    for step in steps {
        transaction.execute_batch(step)?;
    }
    transaction.pragma_update(None, "user_version", STEPS.len() as i32)?;
    Ok(transaction.commit()?)
}

/// Puts the ids of the history [`ROOM`] apart again, in their order. The ones from before there was room are not, and
/// neither are the entries that came from another computer. Nobody knows an id yet when the library opens.
fn make_room(connection: &mut Connection) -> rusqlite::Result<()> {
    let sql = "SELECT EXISTS (SELECT 1 FROM history WHERE id % ? <> 0)";
    if !connection.query_row(sql, params![ROOM], |row| row.get(0))? {
        return Ok(());
    }
    let transaction = connection.transaction()?;
    // Below zero first, where none of them is in the way of another.
    transaction.execute_batch(
        "UPDATE history SET id = -places.place FROM
            (SELECT id AS old, ROW_NUMBER() OVER (ORDER BY id) AS place FROM history) AS places
            WHERE history.id = places.old;",
    )?;
    let sql = "UPDATE history SET id = -id * ?";
    run(&transaction, sql, params![ROOM])?;
    transaction.commit()
}

/// Why a database file cannot be used.
enum Fault {
    /// It will never open again.
    Damaged,
    Other(OpenError),
}

impl From<Fault> for OpenError {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Damaged => Self::Database("it is damaged".into()),
            Fault::Other(error) => error,
        }
    }
}

impl From<rusqlite::Error> for Fault {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
                Self::Other(OpenError::InUse)
            }
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => Self::Damaged,
            _ if is_part_missing(&error) => Self::Damaged,
            // What the user chose is in there, so without a sure sign of damage it stays.
            _ => Self::Other(OpenError::Database(error.into())),
        }
    }
}

/// Whether a table or a column is not there. SQLite has no code of its own for this, only the text.
fn is_part_missing(error: &rusqlite::Error) -> bool {
    let text = error.to_string();
    matches!(error, rusqlite::Error::InvalidColumnName(_))
        || text.starts_with("no such table: ")
        || text.starts_with("no such column: ")
}

/// Renames the database and its log to a name that is free.
fn move_aside(folder: &Path, database: &Path) -> io::Result<PathBuf> {
    let log = |database: &Path| {
        let mut name = database.as_os_str().to_owned();
        name.push("-wal");
        PathBuf::from(name)
    };
    let moved = (1..)
        .map(|number| folder.join(format!("library-damaged-{number}.db")))
        .find(|path| !path.exists() && !log(path).exists())
        .expect("a number is free");
    // The log goes first. Left alone, it would be taken for the log of the new database.
    match fs::rename(log(database), log(&moved)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => fs::rename(database, &moved)?,
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use rusqlite::StatementStatus;

    use super::*;

    /// So much work SQLite has with a look at so many songs whose files all got another time.
    fn work_for(songs: u32) -> i32 {
        let db = Connection::open_in_memory().unwrap();
        STEPS
            .iter()
            .for_each(|step| db.execute_batch(step).unwrap());
        let sql = "WITH RECURSIVE song (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM song WHERE n < ?)
            INSERT INTO scanned (path, fingerprint, is_available, title) SELECT n, 'new', 1, n FROM song";
        run(&db, sql, params![songs]).unwrap();
        db.execute_batch(
            "INSERT INTO digests SELECT path, path FROM scanned;
             INSERT INTO last_look SELECT path, path, 'old' FROM scanned;",
        )
        .unwrap();
        let mut look = db.prepare(LOOK_AT_SONGS).unwrap();
        assert_eq!(look.execute([]).unwrap(), songs as usize);
        look.get_status(StatementStatus::VmStep)
    }

    #[test]
    fn a_look_at_twice_as_many_songs_with_new_times_is_twice_the_work() {
        let [few, many] = [500, 1000].map(work_for);
        assert!(many < few * 5 / 2, "{few} {many}");
    }
}
