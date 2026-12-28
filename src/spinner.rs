//! A small animation for steps that wait for the network.

use std::io::{IsTerminal, Write};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// The classic Windows console has no font for the dots.
const FRAMES: &[&str] = if cfg!(windows) {
    &["|", "/", "-", "\\"]
} else {
    &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]
};

/// Quick steps finish before the animation starts, so they don't flicker.
const DELAY: Duration = Duration::from_millis(200);
const FRAME: Duration = Duration::from_millis(80);

/// Runs until it is dropped, then clears its line. Drop it before printing or
/// asking anything.
pub struct Spinner(Option<(Sender<()>, JoinHandle<()>)>);

impl Spinner {
    /// Shows nothing when the output isn't a terminal, as in scripts.
    pub fn start(message: &'static str) -> Self {
        let is_dumb = std::env::var_os("TERM").is_some_and(|term| term == "dumb");
        if is_dumb || !std::io::stderr().is_terminal() {
            return Spinner(None);
        }
        let (stop, stopped) = mpsc::channel();
        let thread = thread::spawn(move || {
            let waiting = |time| stopped.recv_timeout(time) == Err(RecvTimeoutError::Timeout);
            if !waiting(DELAY) {
                return;
            }
            let mut out = std::io::stderr();
            for frame in FRAMES.iter().cycle() {
                let _ = write!(out, "\r{frame} {message}...");
                let _ = out.flush();
                if !waiting(FRAME) {
                    break;
                }
            }
            let _ = write!(out, "\r{:width$}\r", "", width = message.len() + 5);
            let _ = out.flush();
        });
        Spinner(Some((stop, thread)))
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        if let Some((stop, thread)) = self.0.take() {
            drop(stop);
            let _ = thread.join();
        }
    }
}
