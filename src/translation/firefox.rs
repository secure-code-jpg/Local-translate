use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::{Job, Language, MAX_SEGMENT_BYTES, MAX_SEGMENT_OUTPUT, State};
use crate::languages::ENGLISH;

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Route {
    pub source: Language,
    pub target: Language,
}

impl Route {
    fn covers(self, other: Self) -> bool {
        self == other
            || (self.source == other.source && other.target == ENGLISH)
            || (self.target == other.target && other.source == ENGLISH)
    }
}

pub struct Engine {
    loaded: Route,
    process: Child,
    socket: BufReader<UnixStream>,
}

impl Engine {
    pub fn start(source: Language, target: Language) -> io::Result<Self> {
        let root = if Path::new("/.flatpak-info").exists() {
            Path::new("/app/share/local-translate/firefox")
        } else {
            Path::new("assets/firefox")
        };
        let (parent, child) = UnixStream::pair()?;
        parent.set_read_timeout(Some(Duration::from_millis(50)))?;
        parent.set_write_timeout(Some(Duration::from_secs(1)))?;
        let process = Command::new(root.join("node"))
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .arg(root.join("translate.mjs"))
            .args(["v2", source.code, target.code])
            .stdin(OwnedFd::from(child.try_clone()?))
            .stdout(OwnedFd::from(child))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            loaded: Route { source, target },
            process,
            socket: BufReader::new(parent),
        })
    }

    pub fn can_serve(&self, route: Route) -> bool {
        // Keep at most one pivot route, including either of its direct legs.
        self.loaded.covers(route) || route.covers(self.loaded)
    }

    pub fn translate(&mut self, route: Route, text: &str, job: &Job) -> Result<String, State> {
        if !self.can_serve(route) || text.len() > MAX_SEGMENT_BYTES {
            return Err(State::Failed("Invalid translation request."));
        }
        let interrupt = self
            .socket
            .get_ref()
            .try_clone()
            .map_err(|_| State::Failed("Could not prepare translation cancellation."))?;
        job.set_interrupt(Some(interrupt));
        let result = self.exchange(route, text, job);
        // Unregister before checking cancellation so a late Stop cannot shut down
        // a socket that is already serving the next request.
        job.set_interrupt(None);
        if job.is_canceled() {
            return Err(State::Canceled);
        }
        if result.is_ok() && route.covers(self.loaded) {
            self.loaded = route;
        }
        result
    }

    fn exchange(&mut self, route: Route, text: &str, job: &Job) -> Result<String, State> {
        const FAILED: State =
            State::Failed("Firefox translation failed. Check the installed models.");
        if job.is_canceled() {
            return Err(State::Canceled);
        }
        let mut frame = [0; 4 + MAX_SEGMENT_BYTES + 1];
        frame[..2].copy_from_slice(route.source.code.as_bytes());
        frame[2..4].copy_from_slice(route.target.code.as_bytes());
        let end = 4 + text.len();
        frame[4..end].copy_from_slice(text.as_bytes());
        self.socket
            .get_mut()
            .write_all(&frame[..=end])
            .map_err(|_| FAILED)?;

        let deadline = Instant::now() + Duration::from_secs(30);
        let mut output = Vec::with_capacity(text.len() + 1);
        let mut reader = (&mut self.socket).take((MAX_SEGMENT_OUTPUT + 1) as u64);
        loop {
            if job.is_canceled() {
                return Err(State::Canceled);
            }
            if Instant::now() >= deadline {
                return Err(State::Failed("Firefox translation timed out."));
            }
            match reader.read_until(0, &mut output) {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(_) | Ok(0) => return Err(FAILED),
                Ok(_) => break,
            }
        }
        if output.pop() != Some(0) {
            return Err(FAILED);
        }
        let translated = String::from_utf8(output).map_err(|_| FAILED)?;
        if translated.trim().is_empty() || translated.contains(char::REPLACEMENT_CHARACTER) {
            return Err(FAILED);
        }
        Ok(translated)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
