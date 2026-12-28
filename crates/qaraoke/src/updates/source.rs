//! Where the list of versions and the packages are.

use std::{
    fs::File,
    io::{self, Read},
    path::PathBuf,
    time::Duration,
};

use ureq::Agent;

/// The files of the release that GitHub calls the latest. Their address says nothing about who asks.
const RELEASES: &str = "https://github.com/fourbite/qaraoke/releases/latest/download";

/// For each step until the first byte comes. Nobody waits for it, but the look of the next day does.
const PATIENCE: Duration = Duration::from_secs(30);

/// For a whole file, also with a slow network.
const PATIENCE_FOR_FILE: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug)]
pub enum Source {
    /// The address before the name of a file.
    Web(String),
    /// To try an update without a release.
    Folder(PathBuf),
}

impl Default for Source {
    fn default() -> Self {
        Self::Web(RELEASES.to_owned())
    }
}

impl Source {
    /// The file with this name, or `None` when there is none.
    pub fn open(&self, name: &str) -> io::Result<Option<Box<dyn Read>>> {
        match self {
            Self::Web(address) => open_web(address, name),
            Self::Folder(folder) => match File::open(folder.join(name)) {
                Ok(file) => Ok(Some(Box::new(file))),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            },
        }
    }
}

fn open_web(address: &str, name: &str) -> io::Result<Option<Box<dyn Read>>> {
    let agent: Agent = Agent::config_builder()
        // GitHub sends the request on to another address, which must not be a weaker one.
        .https_only(address.starts_with("https:"))
        .user_agent("Qaraoke")
        .timeout_resolve(Some(PATIENCE))
        .timeout_connect(Some(PATIENCE))
        .timeout_recv_response(Some(PATIENCE))
        .timeout_recv_body(Some(PATIENCE_FOR_FILE))
        .build()
        .into();
    match agent.get(format!("{address}/{name}")).call() {
        Ok(answer) => Ok(Some(Box::new(answer.into_body().into_reader()))),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(error) => Err(io::Error::other(error)),
    }
}
