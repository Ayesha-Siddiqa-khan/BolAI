//! Phrase-by-phrase dictation for a locked (hands-free) session.
//!
//! When the user turns on `continuous_dictation`, a locked recording is cut at
//! each natural pause: the phrase is transcribed and pasted by the normal
//! pipeline, and a new recording starts straight after. Nothing is pasted until
//! a phrase is finished, so text already typed into another app never needs
//! retracting. Audio spoken while a phrase is being transcribed is not captured
//! (the pipeline records one phrase at a time).
//!
//! The cut is made with the same toggle input the CLI flags use, so the
//! coordinator keeps full control of the session state: a stop press, then a
//! second press that the coordinator remembers and starts once the pipeline has
//! drained.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use log::debug;
use tauri::{AppHandle, Manager};

use crate::managers::audio::AudioRecordingManager;
use crate::settings::get_settings;
use crate::TranscriptionCoordinator;

/// Silence after speech that ends a phrase.
const PAUSE: Duration = Duration::from_millis(900);
/// A phrase is cut after this long once speech starts, pause or not, so text
/// keeps appearing even when background noise hides the pauses.
const MAX_PHRASE: Duration = Duration::from_secs(6);
/// Frames quieter than this (RMS) are not counted as speech.
const SPEECH_RMS: f32 = 0.012;
/// A session with no speech at all for this long stops by itself.
const IDLE_STOP: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(100);

static LAST_SPEECH_MS: AtomicU64 = AtomicU64::new(0);
static FIRST_SPEECH_MS: AtomicU64 = AtomicU64::new(0);
static LOCKED: AtomicBool = AtomicBool::new(false);
/// The phrase being finished was cut by a pause (so a phrase follows it).
static CUT: AtomicBool = AtomicBool::new(false);
/// The previous pasted phrase was cut by a pause.
static CONTINUED: AtomicBool = AtomicBool::new(false);

fn epoch() -> &'static Instant {
    static E: OnceLock<Instant> = OnceLock::new();
    E.get_or_init(Instant::now)
}

fn now_ms() -> u64 {
    epoch().elapsed().as_millis() as u64 + 1
}

/// A frame that passed the recording's voice-activity filter arrived.
pub fn note_speech(frame: &[f32]) {
    if frame.is_empty() {
        return;
    }
    let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
    if rms < SPEECH_RMS {
        return;
    }
    let now = now_ms();
    // Remember when this phrase's speech began, for the length cap.
    let _ = FIRST_SPEECH_MS.compare_exchange(0, now, Ordering::Relaxed, Ordering::Relaxed);
    LAST_SPEECH_MS.store(now, Ordering::Relaxed);
}

/// The coordinator reports whether the running recording outlives its key.
pub fn set_locked(locked: bool) {
    LOCKED.store(locked, Ordering::Relaxed);
}

/// Prefixes a space when this phrase continues one cut by a pause.
pub fn decorate(text: String) -> String {
    if text.is_empty() {
        return text;
    }
    let lead = CONTINUED.load(Ordering::Relaxed);
    CONTINUED.store(CUT.swap(false, Ordering::Relaxed), Ordering::Relaxed);
    if lead {
        format!(" {text}")
    } else {
        text
    }
}

/// Starts watching a recording that has just begun.
pub fn watch(
    app: AppHandle,
    generation: u64,
    capture_generation: Arc<AtomicU64>,
    binding_id: String,
) {
    LAST_SPEECH_MS.store(0, Ordering::Relaxed);
    FIRST_SPEECH_MS.store(0, Ordering::Relaxed);
    let started = Instant::now();
    let spawned = std::thread::Builder::new()
        .name("continuous-dictation".into())
        .spawn(move || loop {
            std::thread::sleep(POLL);
            if capture_generation.load(Ordering::Acquire) != generation {
                return;
            }
            let Some(rm) = app.try_state::<Arc<AudioRecordingManager>>() else {
                return;
            };
            if !rm.is_recording() || !get_settings(&app).continuous_dictation {
                return;
            }
            if !LOCKED.load(Ordering::Relaxed) {
                continue;
            }
            let last = LAST_SPEECH_MS.load(Ordering::Relaxed);
            let now = now_ms();
            let Some(c) = app.try_state::<TranscriptionCoordinator>() else {
                return;
            };
            let first = FIRST_SPEECH_MS.load(Ordering::Relaxed);
            let paused = last != 0 && now.saturating_sub(last) >= PAUSE.as_millis() as u64;
            let too_long = first != 0 && now.saturating_sub(first) >= MAX_PHRASE.as_millis() as u64;
            if paused || too_long {
                debug!("Continuous dictation: cutting the phrase (paused={paused}, too_long={too_long})");
                CUT.store(true, Ordering::Relaxed);
                // Stop, then a press the coordinator holds until the pipeline
                // drains and starts the next phrase locked.
                c.send_external_input(&binding_id, "continuous");
                c.send_external_input(&binding_id, "continuous");
                return;
            }
            if last == 0 && started.elapsed() >= IDLE_STOP {
                debug!("Continuous dictation: no speech; stopping");
                c.send_external_input(&binding_id, "continuous");
                return;
            }
        });
    if let Err(e) = spawned {
        log::warn!("Could not start the continuous dictation watcher: {e}");
    }
}
