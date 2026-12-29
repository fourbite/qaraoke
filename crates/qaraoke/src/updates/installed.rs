//! The app as Velopack installed it, and the package that takes its place. The places of all files, the lock and what the
//! updater is told are the ones of Velopack 1.2.161.

use std::{
    ffi::OsString,
    fs,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{NoUpdates, Source, UpdateTrouble, Updates};
#[cfg(target_os = "macos")]
use super::{bundle, signature};

const ID: &str = "dev.fourbite.qaraoke";

/// Is there from the end of an app until the next start that is not in the way of the updater.
const INSTALLING: &str = "installing";

/// Where apps belong on macOS.
const APPLICATIONS: &str = "/Applications";

/// The package for the updater.
#[cfg(target_os = "macos")]
const CHECKED: &str = "checked.nupkg";

/// Longer than the updater ever needs. It waits up to a minute for the app to end.
const PATIENCE: Duration = Duration::from_secs(90);

/// The list has a few hundred bytes for each version.
const LONGEST_LIST: u64 = 1 << 20;

/// The app that this program is part of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// What is replaced, or the folder that has what is. On Linux it is one file, the AppImage.
    root: PathBuf,
    /// What starts the app that is there now, also after it was replaced.
    program: PathBuf,
    updater: PathBuf,
    /// Where the updater looks for packages and for its lock.
    packages: PathBuf,
    version: Version,
    /// The kind of app: its system, and whether it has a certificate.
    channel: String,
}

impl Found {
    /// `None` for a program that Velopack did not install, such as one that was just built.
    pub fn new(program: &Path, variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let folder = program.parent()?;
        let above = folder.parent()?;
        let places = Places::of(program, folder, above, variable)?;
        let (version, channel) = about(folder, above)?;
        places.updater.exists().then_some(Self {
            root: places.root,
            program: places.program,
            updater: places.updater,
            packages: places.packages,
            version,
            channel,
        })
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Somebody may open the app again while the updater still replaces it. The updater would end the app on Windows,
    /// in the middle of a song, so this waits before there is a window. Gives whether the app is another one now.
    pub fn wait_for_updater(&self) -> bool {
        let end = Instant::now() + PATIENCE;
        let mut has_waited = false;
        while self.packages.join(INSTALLING).exists() && self.lock().is_none() {
            if Instant::now() > end {
                return false;
            }
            has_waited = true;
            thread::sleep(Duration::from_millis(100));
        }
        has_waited
    }

    /// Nobody replaces an app that holds this. Another Qaraoke that is open has it already.
    fn lock(&self) -> Option<File> {
        fs::create_dir_all(&self.packages).ok()?;
        let mut options = File::options();
        let options = options.read(true).write(true).create(true).truncate(false);
        let lock = options.open(self.packages.join(".velopack_lock")).ok()?;
        take(&lock).then_some(lock)
    }

    /// Why the updater could not put another app in the place of this one, if it could not.
    fn obstacle(&self, applications: &Path) -> Option<NoUpdates> {
        let place = if cfg!(windows) {
            // untested: here, the CI on Windows runs it
            Some(&*self.root)
        } else {
            self.root.parent()
        };
        if place.is_some_and(|place| self.can_be_replaced_in(place)) {
            None
        } else if cfg!(target_os = "macos") && self.can_be_replaced_in(applications) {
            // untested: here, the CI on macOS runs it
            Some(NoUpdates::Misplaced)
        } else {
            Some(NoUpdates::Fixed)
        }
    }

    /// Whether the updater could put another app in this place without asking for a password. It moves folders, which
    /// does not work from one drive to another, or in a folder that somebody else looks after.
    fn can_be_replaced_in(&self, place: &Path) -> bool {
        let test = place.join(format!(".qaraoke-{}", std::process::id()));
        let is_writable = File::create(&test).is_ok() && fs::remove_file(&test).is_ok();
        is_writable && are_on_one_drive(place, &self.packages)
    }
}

/// Where Velopack has the parts of an app. It differs on each system.
struct Places {
    root: PathBuf,
    program: PathBuf,
    updater: PathBuf,
    packages: PathBuf,
}

impl Places {
    #[cfg(target_os = "macos")]
    fn of(
        program: &Path,
        folder: &Path,
        contents: &Path,
        _: impl Fn(&str) -> Option<OsString>,
    ) -> Option<Self> {
        let caches = std::env::home_dir()?.join("Library/Caches/velopack");
        Some(Self {
            root: contents.parent()?.to_owned(),
            program: program.to_owned(),
            updater: folder.join("UpdateMac"),
            packages: caches.join(ID).join("packages"),
        })
    }

    #[cfg(windows)]
    fn of(
        program: &Path,
        _: &Path,
        root: &Path,
        _: impl Fn(&str) -> Option<OsString>,
    ) -> Option<Self> {
        Some(Self {
            root: root.to_owned(),
            program: program.to_owned(),
            updater: root.join("Update.exe"),
            packages: root.join("packages"),
        })
    }

    /// The program is in the AppImage of now, and goes away with it. Velopack itself would keep the packages in a folder
    /// that all people on the computer share.
    #[cfg(target_os = "linux")]
    fn of(
        program: &Path,
        folder: &Path,
        _: &Path,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Option<Self> {
        let image = app_image(program, variable)?;
        let caches = crate::system::xdg_folder("XDG_CACHE_HOME", ".cache")?;
        Some(Self {
            root: image.clone(),
            program: image,
            updater: folder.join("UpdateNix"),
            packages: caches.join("velopack").join(ID).join("packages"),
        })
    }
}

/// The file that this program came out of. Its start program says which one it is, and where it is open. Another
/// AppImage says so to all it starts, such as an editor to its terminal, and that one is not ours to replace.
#[cfg(target_os = "linux")]
fn app_image(program: &Path, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let open_at = fs::canonicalize(variable("APPDIR")?).ok()?;
    let image = PathBuf::from(variable("APPIMAGE")?);
    let is_ours = fs::canonicalize(program).ok()?.starts_with(open_at);
    (is_ours && image.is_absolute() && image.is_file()).then_some(image)
}

/// The kind of lock that the updater takes too. On Linux, the one of the standard library is another kind, and the two
/// would not notice each other.
#[cfg(target_os = "linux")]
fn take(file: &File) -> bool {
    use std::os::fd::AsRawFd;

    // SAFETY: zeros are a whole file from its start, and the kind is set below.
    let mut lock: libc::flock = unsafe { std::mem::zeroed() };
    lock.l_type = libc::F_WRLCK as _;
    // SAFETY: the file is open, and the call only reads the struct.
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_OFD_SETLK, &lock) == 0 }
}

#[cfg(not(target_os = "linux"))]
fn take(file: &File) -> bool {
    file.try_lock().is_ok()
}

#[cfg(unix)]
fn are_on_one_drive(one: &Path, other: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    let drive = |path: &Path| path.metadata().map(|about| about.dev()).ok();
    drive(one).is_some() && drive(one) == drive(other)
}

/// On Windows, one is inside the other.
#[cfg(not(unix))]
fn are_on_one_drive(_: &Path, _: &Path) -> bool {
    true
}

/// The version and the channel, from the file that Velopack puts beside the program, or on macOS into the resources.
fn about(folder: &Path, contents: &Path) -> Option<(Version, String)> {
    let places = [folder, &contents.join("Resources")].map(|place| place.join("sq.version"));
    let about = places
        .iter()
        .find_map(|file| fs::read_to_string(file).ok())?;
    let version = Version::parse(tag(&about, "version")?).ok()?;
    Some((version, tag(&about, "channel")?.to_owned()))
}

/// The text between the two marks with this name. The file is from our own app, and has each only once.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, text) = text.split_once(&format!("<{name}>"))?;
    let (text, _) = text.split_once(&format!("</{name}>"))?;
    Some(text.trim())
}

/// It becomes the name of a file here, and must not be the one of another.
fn is_package_name(name: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || ".-_+".contains(c);
    name.starts_with(ID) && name.ends_with("-full.nupkg") && name.chars().all(is_plain)
}

/// A version in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Package {
    version: Version,
    file: String,
    size: u64,
    sha256: String,
}

impl Package {
    fn new(about: &Value) -> Option<Self> {
        let text = |name| about.get(name).and_then(Value::as_str);
        let is_ours = text("PackageId") == Some(ID) && text("Type") == Some("Full");
        Some(Self {
            version: Version::parse(text("Version").filter(|_| is_ours)?).ok()?,
            file: text("FileName")
                .filter(|name| is_package_name(name))?
                .to_owned(),
            size: about.get("Size")?.as_u64()?,
            sha256: text("SHA256")?.to_owned(),
        })
    }

    /// The newest version in the list that is newer than this one.
    fn newest(list: &str, than: &Version) -> Result<Option<Self>, UpdateTrouble> {
        let list: Value = serde_json::from_str(list).map_err(|_| UpdateTrouble::NoList)?;
        let all = list.get("Assets").and_then(Value::as_array);
        let all = all.ok_or(UpdateTrouble::NoList)?;
        let newer = all.iter().filter_map(Self::new);
        let newer = newer.filter(|package| package.version > *than);
        Ok(newer.max_by(|one, other| one.version.cmp(&other.version)))
    }

    fn is(&self, file: &Path) -> bool {
        let is_size = file.metadata().is_ok_and(|about| about.len() == self.size);
        is_size && sha256(file).is_ok_and(|sum| sum.eq_ignore_ascii_case(&self.sha256))
    }
}

fn sha256(file: &Path) -> io::Result<String> {
    let mut file = File::open(file)?;
    let mut sum = Sha256::new();
    let mut part = vec![0; 1 << 16];
    loop {
        match file.read(&mut part)? {
            0 => break,
            length => sum.update(&part[..length]),
        }
    }
    let sum = sum.finalize();
    Ok(sum.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The app while it is open. No updater replaces it in that time, because this holds the lock of Velopack. The end of
/// the program gives it back, and nothing before.
pub struct Installed {
    app: Found,
    source: Source,
    is_on: AtomicBool,
    /// Only one of them writes the file.
    fetching: Mutex<()>,
    ready: Mutex<Option<PathBuf>>,
    _lock: File,
}

impl Installed {
    pub fn new(app: Found, source: Source) -> Result<Self, NoUpdates> {
        let lock = app.lock();
        if lock.is_some() {
            let _ = fs::remove_file(app.packages.join(INSTALLING));
        }
        // This comes first, because it is still true when the other Qaraoke is closed.
        if let Some(obstacle) = app.obstacle(Path::new(APPLICATIONS)) {
            return Err(obstacle);
        }
        Ok(Self {
            _lock: lock.ok_or(NoUpdates::Second)?,
            app,
            source,
            is_on: AtomicBool::new(false),
            fetching: Mutex::default(),
            ready: Mutex::default(),
        })
    }

    fn is_on(&self) -> bool {
        self.is_on.load(Ordering::Relaxed)
    }

    fn ready(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.ready.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` when there is no list for this kind of app.
    fn list(&self) -> Result<Option<String>, UpdateTrouble> {
        let name = format!("releases.{}.json", self.app.channel);
        let list = self.source.open(&name);
        let Some(list) = list.map_err(|_| UpdateTrouble::NoList)? else {
            return Ok(None);
        };
        let mut text = String::new();
        let read = list.take(LONGEST_LIST).read_to_string(&mut text);
        read.map_err(|_| UpdateTrouble::NoList)?;
        Ok(Some(text))
    }

    /// Gives whether the whole file came. It did not when updates were turned off meanwhile.
    fn load(&self, package: &Package, to: &Path) -> Result<bool, UpdateTrouble> {
        let from = self.source.open(&package.file);
        let from = from.ok().flatten().ok_or(UpdateTrouble::NotLoaded)?;
        // One more than there should be, to see that there is more.
        let mut from = from.take(package.size.saturating_add(1));
        let mut to = File::create(to).map_err(|_| UpdateTrouble::NotKept)?;
        let mut part = vec![0; 1 << 16];
        loop {
            if !self.is_on() {
                return Ok(false);
            }
            let length = from.read(&mut part).map_err(|_| UpdateTrouble::NotLoaded)?;
            if length == 0 {
                return Ok(true);
            }
            let written = to.write_all(&part[..length]);
            written.map_err(|_| UpdateTrouble::NotKept)?;
        }
    }

    /// Loads the package, if it is not there from the last time, and gives its place. `None` when updates were turned
    /// off meanwhile.
    fn get(&self, package: &Package) -> Result<Option<PathBuf>, UpdateTrouble> {
        let file = self.app.packages.join(&package.file);
        if package.is(&file) {
            return Ok(Some(file));
        }
        let partial = file.with_extension("partial");
        let loaded = self.load(package, &partial).and_then(|is_whole| {
            if is_whole && !package.is(&partial) {
                return Err(UpdateTrouble::Changed);
            }
            Ok(is_whole)
        });
        if loaded != Ok(true) {
            let _ = fs::remove_file(&partial);
            return loaded.map(|_| None);
        }
        fs::rename(&partial, &file).map_err(|_| UpdateTrouble::NotKept)?;
        Ok(Some(file))
    }

    /// Deletes all packages but these, and what is left of a download that was cut off.
    fn tidy(&self, keep: Option<[&Path; 2]>) {
        let files = fs::read_dir(&self.app.packages).into_iter().flatten();
        for file in files.filter_map(|file| Some(file.ok()?.path())) {
            let ending = file.extension().and_then(|ending| ending.to_str());
            if matches!(ending, Some("nupkg" | "partial"))
                && !keep.is_some_and(|keep| keep.contains(&&*file))
            {
                let _ = fs::remove_file(file);
            }
        }
    }

    /// Looks whether the app in the package is from the people who made this one, and gives the package for the
    /// updater. That one is made from what was looked at, because the updater could read another app out of a
    /// package that somebody made for this.
    #[cfg(target_os = "macos")]
    fn check(&self, file: &Path, package: &Package) -> Option<PathBuf> {
        let folder = self.app.packages.join("unpacked");
        let _ = fs::remove_dir_all(&folder);
        let checked = self.app.packages.join(CHECKED);
        let is_right = |app: &Path| self.is_right_app(app, package);
        let is_made = bundle::repack(file, &folder, &checked, is_right).is_ok();
        let _ = fs::remove_dir_all(&folder);
        is_made.then_some(checked)
    }

    /// Also an older version has a right signature, so the one in the app has to be the one in the list.
    #[cfg(target_os = "macos")]
    fn is_right_app(&self, app: &Path, package: &Package) -> bool {
        let is_signed = signature::requirement_of(&self.app.root)
            .is_some_and(|requirement| signature::is_signed(app, &requirement));
        let about = about(&app.join("Contents/MacOS"), &app.join("Contents"));
        is_signed && about.is_some_and(|(version, _)| version == package.version)
    }

    /// There is no certificate for Windows yet, so the SHA-256 is all there is.
    #[cfg(not(target_os = "macos"))]
    fn check(&self, file: &Path, _: &Package) -> Option<PathBuf> {
        Some(file.to_owned())
    }
}

impl Updates for Installed {
    fn set_on(&self, is_on: bool) {
        self.is_on.store(is_on, Ordering::Relaxed);
    }

    fn fetch(&self) -> Result<bool, UpdateTrouble> {
        let one = self.fetching.lock();
        let _one = one.unwrap_or_else(PoisonError::into_inner);
        if !self.is_on() {
            return Ok(false);
        }
        let list = self.list()?;
        let newest = list.map(|list| Package::newest(&list, &self.app.version));
        let Some(package) = newest.transpose()?.flatten() else {
            *self.ready() = None;
            self.tidy(None);
            return Ok(false);
        };
        let Some(file) = self.get(&package)? else {
            return Ok(false);
        };
        // Until it is checked, nothing is ready.
        *self.ready() = None;
        let Some(checked) = self.check(&file, &package) else {
            self.tidy(None);
            return Err(UpdateTrouble::NotSigned);
        };
        self.tidy(Some([&file, &checked]));
        *self.ready() = Some(checked);
        Ok(true)
    }

    fn install(&self) {
        let ready = self.ready().take();
        // Windows ends everything in a moment then, also an updater that has moved only one of two folders.
        let Some(package) = ready.filter(|_| self.is_on() && !is_system_ending()) else {
            return;
        };
        let _ = File::create(self.app.packages.join(INSTALLING));
        let mut updater = Command::new(&self.app.updater);
        updater
            .args(["apply", "--silent", "--norestart", "--waitPid"])
            .arg(std::process::id().to_string())
            .arg("--package")
            .arg(package);
        // The other systems have only one place for them.
        #[cfg(target_os = "linux")]
        updater
            .arg("--rootDir")
            .arg(&self.app.root)
            .arg("--packageDir")
            .arg(&self.app.packages)
            .arg("--log")
            .arg(self.app.packages.join("log"));
        // It says nothing to anybody. When it fails, this version stays and the next start tries again.
        let _ = updater
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

#[cfg(windows)]
fn is_system_ending() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};

    // SAFETY: it takes a number and gives one.
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// On macOS the two apps change places in one step, and on Linux one file takes the place of another.
#[cfg(not(windows))]
fn is_system_ending() -> bool {
    false
}

#[cfg(test)]
mod tests;
