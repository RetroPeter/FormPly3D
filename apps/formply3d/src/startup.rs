//! How long the start took, step by step: written to the log, and shown with the frame rate
//! (Bildrate anzeigen), so a slow start can be told apart on the device itself. Steps done
//! beside the window (the shaders) are listed apart: the start does not wait for them.

use crate::i18n::Text;
use std::sync::Mutex;
use std::time::Instant;

/// The steps so far (what was done, milliseconds, whether beside the window), and when the last
/// one the window waited for ended.
struct Steps {
    done: Vec<(Text, u128, bool)>,
    last: Option<Instant>,
    frames: u8,
}

static STEPS: Mutex<Steps> = Mutex::new(Steps { done: Vec::new(), last: None, frames: 0 });

fn note(steps: &mut Steps, what: Text, ms: u128, beside: bool) {
    log::info!("Start: {} {ms} ms{}", what.de, if beside { " (nebenher)" } else { "" });
    steps.done.push((what, ms, beside));
}

/// Android: what passed before the app's own code ran (the system starting the process and
/// loading the program), as MainActivity measured it.
pub fn before(ms: u64) {
    if let Ok(mut s) = STEPS.lock() {
        // the activity starts anew: the times of an earlier start in this process are over
        s.done.clear();
        s.frames = 0;
        note(&mut s, Text::new("Android lädt die App", "Android loads the app"), u128::from(ms), false);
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
        note(&mut s, what, last.elapsed().as_millis(), false);
    }
}

/// `what`, begun at `started`, is done on a thread beside the window.
pub fn beside(what: Text, started: Instant) {
    if let Ok(mut s) = STEPS.lock() {
        note(&mut s, what, started.elapsed().as_millis(), true);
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

/// The steps in one line, with the sum of those the window waited for, for the overlay.
pub fn summary() -> String {
    let Ok(s) = STEPS.lock() else { return String::new() };
    let total: u128 = s.done.iter().filter(|(.., beside)| !beside).map(|(_, ms, _)| ms).sum();
    let aside = t!("nebenher", "beside");
    let steps: Vec<String> =
        s.done.iter().map(|(what, ms, beside)| if *beside { format!("{} {ms} ms ({aside})", what.get()) } else { format!("{} {ms} ms", what.get()) }).collect();
    format!("{} {total} ms: {}", t!("Start", "Start"), steps.join(" · "))
}
