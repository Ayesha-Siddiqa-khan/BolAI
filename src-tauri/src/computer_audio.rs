//! Transcribes what the computer is playing (a video, a call, any program) and
//! audio or video files, with whichever speech model is selected.
//!
//! Computer audio is captured as a loopback of the default output device (an
//! input stream on an output device), so no microphone is involved. It is cut
//! into phrases at pauses; each phrase is transcribed on its own thread, so
//! capture carries on while the model works.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use log::{info, warn};
use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::audio_toolkit::{decode_audio_file, resample_to_16k};
use crate::managers::transcription::TranscriptionManager;
use crate::settings::get_settings;

const EVENT: &str = "computer-audio";
/// Quiet this long after speech ends a phrase.
const PAUSE_SECONDS: f32 = 0.7;
/// A phrase is cut here even without a pause, so text keeps coming.
const MAX_PHRASE_SECONDS: f32 = 12.0;
/// Phrases shorter than this are noise, not speech.
const MIN_PHRASE_SECONDS: f32 = 0.4;
/// Blocks quieter than this (RMS) are silence. Playback is clean, so low.
const SILENCE_RMS: f32 = 0.004;
/// A file is decoded in pieces no longer than this, cut at quiet points.
const FILE_PIECE: usize = 20 * 16_000;

#[derive(Serialize, Clone, Default)]
struct Update {
    /// A newly transcribed phrase.
    text: Option<String>,
    error: Option<String>,
    /// Phrases (or file pieces) still waiting for the model.
    pending: usize,
    /// Nothing more will arrive.
    done: bool,
}

/// The running capture, if any: setting the flag stops it.
static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Cuts a stream of mono audio into phrases.
struct Segmenter {
    rate: u32,
    audio: Vec<f32>,
    heard: bool,
    quiet: usize,
}

impl Segmenter {
    fn new(rate: u32) -> Self {
        Self {
            rate,
            audio: Vec::new(),
            heard: false,
            quiet: 0,
        }
    }

    fn samples(&self, seconds: f32) -> usize {
        (seconds * self.rate as f32) as usize
    }

    /// Add a block; returns a phrase when one just ended.
    fn push(&mut self, block: &[f32]) -> Option<Vec<f32>> {
        if rms(block) < SILENCE_RMS {
            if !self.heard {
                return None; // leading silence is not kept
            }
            self.quiet += block.len();
        } else {
            self.heard = true;
            self.quiet = 0;
        }
        self.audio.extend_from_slice(block);
        if self.quiet >= self.samples(PAUSE_SECONDS)
            || self.audio.len() >= self.samples(MAX_PHRASE_SECONDS)
        {
            return self.take();
        }
        None
    }

    /// Whatever is buffered, if long enough to be speech.
    fn take(&mut self) -> Option<Vec<f32>> {
        let phrase = std::mem::take(&mut self.audio);
        let voiced = phrase.len().saturating_sub(self.quiet);
        self.heard = false;
        self.quiet = 0;
        (voiced >= self.samples(MIN_PHRASE_SECONDS)).then_some(phrase)
    }
}

/// Split 16 kHz audio into pieces of at most `max` samples, cutting at the
/// quietest tenth of a second in each piece's last third.
fn split_at_quiet(samples: &[f32], max: usize) -> Vec<&[f32]> {
    let mut pieces = Vec::new();
    let mut rest = samples;
    let window = (max / 200).max(1);
    while rest.len() > max {
        let from = max * 2 / 3;
        let cut = (from..max.saturating_sub(window))
            .step_by(window)
            .min_by(|&a, &b| rms(&rest[a..a + window]).total_cmp(&rms(&rest[b..b + window])))
            .map_or(max, |at| at + window / 2);
        let (piece, left) = rest.split_at(cut);
        pieces.push(piece);
        rest = left;
    }
    if !rest.is_empty() {
        pieces.push(rest);
    }
    pieces
}

fn transcribe(app: &AppHandle, samples: Vec<f32>) -> Result<String, String> {
    let manager = app.state::<Arc<TranscriptionManager>>();
    manager.initiate_model_load(false);
    manager
        .transcribe(samples)
        .map(|t| t.trim().to_string())
        .map_err(|e| e.to_string())
}

fn send(app: &AppHandle, update: Update) {
    let _ = app.emit(EVENT, update);
}

/// Where each phrase goes besides the app's own text box.
struct Destination {
    /// Typed into whichever other app has the cursor.
    type_into_apps: bool,
    file: Option<PathBuf>,
}

fn deliver(app: &AppHandle, to: &Destination, text: &str) {
    if let Some(path) = &to.file {
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut f| writeln!(f, "{text}"));
        if let Err(e) = written {
            send(
                app,
                Update {
                    error: Some(format!("Could not write to the text file: {e}")),
                    ..Default::default()
                },
            );
        }
    }
    if !to.type_into_apps {
        return;
    }
    // BOL AI's own window already shows the text; typing it there would double it.
    let ours = app
        .get_webview_window("main")
        .is_some_and(|w| w.is_focused().unwrap_or(false));
    if ours {
        return;
    }
    let mut text = text.to_string();
    if !get_settings(app).append_trailing_space {
        text.push(' ');
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(e) = crate::utils::paste(text, handle) {
            warn!("Could not type computer audio text: {e}");
        }
    });
}

pub fn is_running() -> bool {
    RUNNING.lock().is_ok_and(|r| r.is_some())
}

/// A finished session releases the slot only if no newer one has taken it.
/// Returns whether no newer one has.
fn finish(session: &Arc<AtomicBool>) -> bool {
    let Ok(mut running) = RUNNING.lock() else {
        return true;
    };
    match running.as_ref() {
        Some(current) if !Arc::ptr_eq(current, session) => false,
        _ => {
            *running = None;
            true
        }
    }
}

pub fn stop() {
    if let Some(flag) = RUNNING.lock().ok().and_then(|mut r| r.take()) {
        flag.store(true, Ordering::Release);
    }
}

/// Start capturing the default output device. Returns once audio is flowing
/// or with the reason it cannot.
pub fn start(app: AppHandle, type_into_apps: bool, file: Option<PathBuf>) -> Result<(), String> {
    let stop_flag = Arc::new(AtomicBool::new(false));
    {
        let mut running = RUNNING.lock().map_err(|_| "capture lock poisoned")?;
        if running.is_some() {
            return Err("Computer audio is already being transcribed".into());
        }
        *running = Some(stop_flag.clone());
    }

    let (phrases, queue) = mpsc::channel::<(Vec<f32>, u32)>();
    let pending = Arc::new(AtomicUsize::new(0));
    let (ready, started) = mpsc::channel::<Result<(), String>>();

    // The stream is not `Send` everywhere, so one thread owns it for its life.
    let capture_pending = pending.clone();
    let session = stop_flag.clone();
    std::thread::spawn(move || capture(stop_flag, phrases, capture_pending, ready));

    let to = Destination {
        type_into_apps,
        file,
    };
    std::thread::spawn(move || {
        for (phrase, rate) in queue {
            let result = resample_to_16k(&phrase, rate)
                .map_err(|e| e.to_string())
                .and_then(|samples| transcribe(&app, samples));
            let left = pending.fetch_sub(1, Ordering::AcqRel).saturating_sub(1);
            let update = match result {
                Ok(text) => {
                    if !text.is_empty() {
                        deliver(&app, &to, &text);
                    }
                    Update {
                        text: (!text.is_empty()).then_some(text),
                        pending: left,
                        ..Default::default()
                    }
                }
                Err(e) => Update {
                    error: Some(e),
                    pending: left,
                    ..Default::default()
                },
            };
            send(&app, update);
        }
        // The capture thread has ended, however it ended.
        if finish(&session) {
            send(
                &app,
                Update {
                    done: true,
                    ..Default::default()
                },
            );
        }
    });

    let outcome = started
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|_| Err("The sound device did not respond".into()));
    if outcome.is_err() {
        stop();
    }
    outcome
}

fn capture(
    stop_flag: Arc<AtomicBool>,
    phrases: mpsc::Sender<(Vec<f32>, u32)>,
    pending: Arc<AtomicUsize>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let (blocks, incoming) = mpsc::channel::<Vec<f32>>();
    let opened = (|| -> Result<_, String> {
        let device = rodio::cpal::default_host()
            .default_output_device()
            .ok_or("No sound output device was found")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let rate = config.sample_rate();
        let channels = usize::from(config.channels()).max(1);
        let format = config.sample_format();
        if format != rodio::cpal::SampleFormat::F32 {
            return Err(format!("Unsupported sound format: {format}"));
        }
        let stream = device
            .build_input_stream(
                config.into(),
                move |data: &[f32], _: &_| {
                    let mono = data
                        .chunks_exact(channels)
                        .map(|f| f.iter().sum::<f32>() / channels as f32)
                        .collect();
                    let _ = blocks.send(mono);
                },
                |e| warn!("Computer audio stream error: {e}"),
                None,
            )
            .map_err(|e| format!("Cannot capture computer audio: {e}"))?;
        stream.play().map_err(|e| e.to_string())?;
        Ok((stream, rate))
    })();
    let (stream, rate) = match opened {
        Ok(ok) => ok,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    info!("Capturing computer audio at {rate} Hz");

    let mut segmenter = Segmenter::new(rate);
    let emit = |phrase: Vec<f32>| {
        pending.fetch_add(1, Ordering::AcqRel);
        let _ = phrases.send((phrase, rate));
    };
    let mut last_audio = Instant::now();
    while !stop_flag.load(Ordering::Acquire) {
        match incoming.recv_timeout(Duration::from_millis(100)) {
            Ok(block) => {
                last_audio = Instant::now();
                if let Some(phrase) = segmenter.push(&block) {
                    emit(phrase);
                }
            }
            // Loopback delivers nothing at all while nothing is playing.
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if last_audio.elapsed().as_secs_f32() >= PAUSE_SECONDS {
                    if let Some(phrase) = segmenter.take() {
                        emit(phrase);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(stream);
    if let Some(phrase) = segmenter.take() {
        emit(phrase);
    }
}

/// Transcribe a whole audio or video file, reporting each piece as it is done.
pub fn transcribe_file(app: &AppHandle, path: &Path) -> Result<(), String> {
    let samples = decode_audio_file(path).map_err(|e| e.to_string())?;
    let pieces = split_at_quiet(&samples, FILE_PIECE);
    let total = pieces.len();
    for (i, piece) in pieces.into_iter().enumerate() {
        if rms(piece) < SILENCE_RMS {
            continue;
        }
        let text = transcribe(app, piece.to_vec())?;
        send(
            app,
            Update {
                text: (!text.is_empty()).then_some(text),
                pending: total - i - 1,
                ..Default::default()
            },
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_ends_a_phrase_and_silence_alone_never_does() {
        let mut s = Segmenter::new(1000);
        let loud = [0.1f32; 100];
        let quiet = [0.0f32; 100];
        for _ in 0..50 {
            assert!(s.push(&quiet).is_none());
        }
        for _ in 0..10 {
            assert!(s.push(&loud).is_none());
        }
        let phrase = (0..7).find_map(|_| s.push(&quiet)).expect("a phrase");
        assert_eq!(phrase.len(), 1700);
        assert!(s.take().is_none());
    }

    #[test]
    fn long_audio_is_cut_in_the_quiet_spot_without_losing_samples() {
        let mut audio = vec![0.5f32; 3000];
        audio[800..850].fill(0.0);
        let pieces = split_at_quiet(&audio, 1000);
        assert!(pieces.iter().all(|p| p.len() <= 1000));
        assert!((800..850).contains(&pieces[0].len()));
        assert_eq!(pieces.iter().map(|p| p.len()).sum::<usize>(), 3000);
    }
}
