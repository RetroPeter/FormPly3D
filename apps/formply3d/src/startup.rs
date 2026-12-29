//! How long the start took, step by step: written to the log, and shown with the frame rate
//! (Bildrate anzeigen), so a slow start can be told apart on the device itself.

use crate::i18n::Text;
use std::sync::Mutex;
use std::time::Instant;

/// The steps so far (what was done, milliseconds), and when the last one ended.
struct Steps {
    done: Vec<(Text, u128)>,
    last: Option<Instant>,
    frames: u8,
}

static STEPS: Mutex<Steps> = Mutex::new(Steps { done: Vec::new(), last: None, frames: 0 });

fn note(steps: &mut Steps, what: Text, ms: u128) {
    log::info!("Start: {} {ms} ms", what.de);
    steps.done.push((what, ms));
}

/// Android: what passed before the app's own code ran (the system starting the process and
/// loading the program), as MainActivity measured it.
pub fn before(ms: u64) {
    if let Ok(mut s) = STEPS.lock() {
        // the activity starts anew: the times of an earlier start in this process are over
        s.done.clear();
        s.frames = 0;
        note(&mut s, Text::new("Android lädt die App", "Android loads the app"), u128::from(ms));
    }
}

/// The app's own start begins: the steps are timed from here.
pub fn begin() {
    if let Ok(mut s) = STEPS.lock() {
        s.last = Some(Instant::now());
    }
}

/// `what` is done: the time since the step before it.
pub fn step(what: Text) {
    if let Ok(mut s) = STEPS.lock()
        && let Some(last) = s.last.replace(Instant::now())
    {
        note(&mut s, what, last.elapsed().as_millis());
    }
}

/// Called at the top of every frame: when the second one begins, the first is on the screen.
pub fn frame() {
    let first_shown = STEPS.lock().is_ok_and(|mut s| {
        s.frames = s.frames.saturating_add(1);
        s.frames == 2
    });
    if first_shown {
        step(Text::new("Erstes Bild", "First frame"));
    }
}

/// The steps in one line, with their sum, for the overlay.
pub fn summary() -> String {
    let Ok(s) = STEPS.lock() else { return String::new() };
    let total: u128 = s.done.iter().map(|(_, ms)| ms).sum();
    let steps: Vec<String> = s.done.iter().map(|(what, ms)| format!("{} {ms} ms", what.get())).collect();
    format!("{} {total} ms: {}", t!("Start", "Start"), steps.join(" · "))
}
