use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread;

use rustix::fs::{Mode, OFlags, open};
use winit::window::Window;

use crate::translation::MAX_INPUT;
use crate::ui::repaint_for_worker;

pub(super) enum Action {
    Open,
    Export(Arc<str>),
}

pub(super) enum Outcome {
    Opened(String),
    Exported,
    Canceled,
}

type Reply = Result<Outcome, &'static str>;

#[derive(Default)]
pub(super) enum Dialog {
    #[default]
    Idle,
    Requested(Action),
    Busy(mpsc::Receiver<Reply>),
}

impl Dialog {
    pub fn launch(
        &mut self,
        window: &Arc<Window>,
        context: &egui::Context,
    ) -> Result<(), &'static str> {
        if !matches!(self, Self::Requested(_)) {
            return Ok(());
        }
        let Self::Requested(action) = std::mem::take(self) else {
            return Ok(());
        };
        let window = Arc::clone(window);
        let repaint = context.clone();
        let (send, receive) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("text-file".into())
            .spawn(move || {
                let reply = action.run(&window);
                if send.send(reply).is_ok() {
                    repaint_for_worker(&repaint);
                }
            })
            .map_err(|_| "Could not start the file chooser.")?;
        *self = Self::Busy(receive);
        Ok(())
    }

    pub fn poll(&mut self) -> Option<Reply> {
        let Self::Busy(receive) = self else {
            return None;
        };
        let reply = match receive.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err("File chooser stopped."),
        };
        *self = Self::Idle;
        Some(reply)
    }
}

impl Action {
    fn run(self, window: &Window) -> Reply {
        let dialog = rfd::FileDialog::new()
            .set_parent(window)
            .add_filter("Plain text", &["txt"]);
        match self {
            Self::Open => match dialog.set_title("Open source text").pick_file() {
                Some(path) => read_text(&path).map(Outcome::Opened),
                None => Ok(Outcome::Canceled),
            },
            Self::Export(text) => match dialog
                .set_title("Export translation")
                .set_file_name("translation.txt")
                .save_file()
            {
                Some(path) => {
                    write_text(&path, &text)?;
                    Ok(Outcome::Exported)
                }
                None => Ok(Outcome::Canceled),
            },
        }
    }
}

// Check the opened descriptor, without following a final symlink or blocking
// on a FIFO. Do not truncate an existing destination before the checks.
const FLAGS: OFlags = OFlags::CLOEXEC
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOCTTY);

fn read_text(path: &Path) -> Result<String, &'static str> {
    const ERROR: &str = "Could not open the text file.";
    let file = File::from(open(path, FLAGS | OFlags::RDONLY, Mode::empty()).map_err(|_| ERROR)?);
    if !file.metadata().map_err(|_| ERROR)?.is_file() {
        return Err("Choose a regular text file.");
    }
    let mut bytes = Vec::new();
    // Allow a UTF-8 BOM and read one extra byte to distinguish overflow.
    file.take((MAX_INPUT + 4) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ERROR)?;
    if bytes.starts_with(b"\xef\xbb\xbf") {
        bytes.drain(..3);
    }
    if bytes.len() > MAX_INPUT {
        return Err("File exceeds the 20,000-byte limit.");
    }
    let text = String::from_utf8(bytes).map_err(|_| "Choose a UTF-8 text file.")?;
    if text.contains('\0') {
        return Err("Choose a plain text file.");
    }
    Ok(text)
}

fn write_text(path: &Path, text: &str) -> Result<(), &'static str> {
    const ERROR: &str = "Could not save the translation.";
    let fd = open(
        path,
        FLAGS | OFlags::WRONLY | OFlags::CREATE,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(|_| ERROR)?;
    let mut file = File::from(fd);
    let meta = file.metadata().map_err(|_| ERROR)?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err("Choose a regular file without other links.");
    }
    file.write_all(text.as_bytes()).map_err(|_| ERROR)?;
    file.set_len(text.len() as u64).map_err(|_| ERROR)?;
    file.sync_all().map_err(|_| ERROR)
}

#[test]
fn text_files_are_bounded_and_reject_links() -> std::io::Result<()> {
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    let dir = std::env::temp_dir().join(format!("plain-translate-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let path = dir.join("text.txt");
    let link = dir.join("link.txt");
    fs::write(&path, [0xff])?;
    assert!(read_text(&path).is_err());
    fs::write(&path, vec![b'a'; MAX_INPUT + 1])?;
    assert!(read_text(&path).is_err());
    write_text(&path, "Café").map_err(std::io::Error::other)?;
    symlink(&path, &link)?;
    assert!(read_text(&link).is_err());
    assert!(write_text(&link, "changed").is_err());
    assert_eq!(read_text(&path).as_deref(), Ok("Café"));
    fs::remove_file(link)?;
    fs::remove_file(path)?;
    fs::remove_dir(dir)
}
