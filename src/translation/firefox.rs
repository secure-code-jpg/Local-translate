use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::{Job, Language, MAX_SEGMENT_OUTPUT, State};

pub struct Engine {
    pair: (Language, Language),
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
            .args([source.code, target.code])
            .stdin(OwnedFd::from(child.try_clone()?))
            .stdout(OwnedFd::from(child))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            pair: (source, target),
            process,
            socket: BufReader::new(parent),
        })
    }

    pub fn matches(&self, source: Language, target: Language) -> bool {
        self.pair == (source, target)
    }

    pub fn translate(&mut self, text: &str, job: &Job) -> Result<String, State> {
        const FAILED: State =
            State::Failed("Firefox translation failed. Check the installed models.");
        let stream = self.socket.get_mut();
        stream.write_all(text.as_bytes()).map_err(|_| FAILED)?;
        stream.write_all(&[0]).map_err(|_| FAILED)?;

        let deadline = Instant::now() + Duration::from_secs(30);
        let mut output = Vec::new();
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
