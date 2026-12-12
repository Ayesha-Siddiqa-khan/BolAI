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

use log::{debug, info, warn};
use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::audio_toolkit::{audio::decode::Resampled, decode_audio_file};
use crate::managers::transcription::{ModelLoadTiming, TranscriptionManager};
use crate::settings::{get_settings, ComputerAudioOutputMode};
use crate::translation;

#[cfg(windows)]
mod pinned_target;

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
    /// Its translation, when the chosen output mode asks for one.
    translation: Option<String>,
    error: Option<String>,
    no_playback: bool,
    /// Phrases (or file pieces) still waiting for the model.
    pending: usize,
    /// Nothing more will arrive.
    done: bool,
    /// The output stream has started.
    recording: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_load: Option<ModelLoadTiming>,
    #[cfg(windows)]
    #[serde(skip_serializing_if = "Option::is_none")]
    typing_target: Option<TypingTargetStatus>,
}

#[cfg(windows)]
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum TypingTargetStatus {
    Waiting,
    Locked,
    Unavailable,
}

#[derive(Default)]
struct CaptureSession {
    media_file: bool,
    stopped: AtomicBool,
    recording: AtomicBool,
    received_playback: AtomicBool,
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ComputerAudioStatus {
    Idle,
    Preparing,
    Recording,
}

static RUNNING: Mutex<Option<Arc<CaptureSession>>> = Mutex::new(None);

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
    vad_enabled: bool,
    continuation: bool,
}

impl Segmenter {
    fn new(rate: u32, vad_enabled: bool) -> Self {
        Self {
            rate,
            audio: Vec::new(),
            heard: false,
            quiet: 0,
            vad_enabled,
            continuation: false,
        }
    }

    fn samples(&self, seconds: f32) -> usize {
        (seconds * self.rate as f32) as usize
    }

    /// Add a block; returns a phrase when one just ended.
    fn push(&mut self, block: &[f32]) -> Option<Vec<f32>> {
        if block.is_empty() {
            return None;
        }
        if self.vad_enabled && rms(block) < SILENCE_RMS {
            if !self.heard {
                return None; // leading silence is not kept
            }
            self.quiet += block.len();
        } else {
            self.heard = true;
            self.quiet = 0;
        }
        self.audio.extend_from_slice(block);
        if self.vad_enabled && self.quiet >= self.samples(PAUSE_SECONDS) {
            return self.take();
        }
        let limit = self.samples(MAX_PHRASE_SECONDS);
        if self.audio.len() >= limit {
            // Keep leftover samples for the next phrase. Prefer a nearby quiet
            // seam when silence detection is available.
            let cut = if self.vad_enabled {
                let window = self.samples(0.04).max(1);
                (limit.saturating_sub(self.samples(0.45))..limit.saturating_sub(window))
                    .step_by(window)
                    .filter(|&at| rms(&self.audio[at..at + window]) < SILENCE_RMS)
                    .next_back()
                    .map_or(limit, |at| at + window / 2)
            } else {
                limit
            };
            let rest = self.audio.split_off(cut);
            self.quiet = self.quiet.min(rest.len());
            self.continuation = true;
            return Some(std::mem::replace(&mut self.audio, rest));
        }
        None
    }

    fn finish(&mut self) -> Option<Vec<f32>> {
        (!self.audio.is_empty()).then(|| std::mem::take(&mut self.audio))
    }

    /// A completed pause-delimited phrase, if long enough to be speech.
    fn take(&mut self) -> Option<Vec<f32>> {
        let phrase = std::mem::take(&mut self.audio);
        let voiced = phrase.len().saturating_sub(self.quiet);
        self.heard = false;
        self.quiet = 0;
        let continued = std::mem::take(&mut self.continuation);
        (voiced >= self.samples(MIN_PHRASE_SECONDS) || (continued && voiced > 0)).then_some(phrase)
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

/// Live capture and media files publish the same output and errors.
fn phrase_update(app: &AppHandle, text: String, mode: ComputerAudioOutputMode) -> Update {
    if text.is_empty() {
        return Update::default();
    }
    let result = translation::target_for(mode, &text)
        .map(|target| translation::translate(app, &text, target))
        .transpose();
    output_update(text, mode, result)
}

fn output_update(
    text: String,
    mode: ComputerAudioOutputMode,
    result: Result<Option<String>, String>,
) -> Update {
    let both = mode == ComputerAudioOutputMode::OriginalAndTranslation;
    match result {
        Ok(Some(translation)) => Update {
            text: Some(crate::translation::format_output(mode, &text, &translation)),
            translation: Some(translation),
            ..Default::default()
        },
        Ok(None) => Update {
            text: Some(text),
            ..Default::default()
        },
        Err(error) => {
            warn!("Computer Audio translation failed: {error}");
            Update {
                text: both.then_some(text),
                error: Some(error),
                ..Default::default()
            }
        }
    }
}

fn send(app: &AppHandle, update: Update) {
    let _ = app.emit(EVENT, update);
}

/// Where each phrase goes besides the app's own text box.
struct Destination {
    /// Typed into whichever other app has the cursor.
    type_into_apps: bool,
    #[cfg(windows)]
    pinned: Option<pinned_target::PinnedTarget>,
    file: Option<PathBuf>,
}

impl Destination {
    fn new(
        app: &AppHandle,
        session: &Arc<CaptureSession>,
        type_into_apps: bool,
        file: Option<PathBuf>,
        lock_typing_target: bool,
    ) -> Self {
        #[cfg(not(windows))]
        let _ = (app, session);
        Self {
            type_into_apps: type_into_apps && !lock_typing_target,
            #[cfg(windows)]
            pinned: (type_into_apps && lock_typing_target)
                .then(|| pinned_target::PinnedTarget::start(app.clone(), session.clone())),
            file,
        }
    }

    fn publish(&self, app: &AppHandle, update: Update) {
        if let Some(text) = &update.text {
            deliver(app, self, text);
        }
        send(app, update);
    }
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
    #[cfg(windows)]
    if let Some(pinned) = &to.pinned {
        pinned.append(text);
        return;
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

pub fn status() -> ComputerAudioStatus {
    match RUNNING.lock().ok().as_deref().and_then(Option::as_ref) {
        Some(session) if session.media_file => ComputerAudioStatus::Idle,
        Some(session) if session.recording.load(Ordering::Acquire) => {
            ComputerAudioStatus::Recording
        }
        Some(_) => ComputerAudioStatus::Preparing,
        None => ComputerAudioStatus::Idle,
    }
}

fn begin_session(media_file: bool) -> Result<Arc<CaptureSession>, String> {
    let mut running = RUNNING.lock().map_err(|_| "capture lock poisoned")?;
    if running.is_some() {
        return Err("Computer audio is already being transcribed".into());
    }
    let session = Arc::new(CaptureSession {
        media_file,
        ..Default::default()
    });
    *running = Some(session.clone());
    Ok(session)
}

/// A finished session releases the slot only if no newer one has taken it.
/// Returns whether no newer one has.
fn finish(session: &Arc<CaptureSession>) -> bool {
    let Ok(mut running) = RUNNING.lock() else {
        return true;
    };
    let finished = match running.as_ref() {
        Some(current) if !Arc::ptr_eq(current, session) => false,
        _ => {
            *running = None;
            true
        }
    };
    drop(running);
    // Release the translation worker as soon as its session is over.
    if finished {
        translation::release();
    }
    finished
}

pub fn stop() {
    if let Ok(mut running) = RUNNING.lock() {
        if let Some(session) = running.take() {
            session.stopped.store(true, Ordering::Release);
        }
    }
}

/// Start capturing the default output device. Returns once audio is flowing
/// or with the reason it cannot.
pub fn start(
    app: AppHandle,
    type_into_apps: bool,
    file: Option<PathBuf>,
    lock_typing_target: bool,
) -> Result<(), String> {
    let session = begin_session(false)?;
    let mode = get_settings(&app).computer_audio_output_mode;
    debug!("Computer Audio live output mode: {mode:?}");
    let to = Destination::new(&app, &session, type_into_apps, file, lock_typing_target);

    let model_load = match app
        .state::<Arc<TranscriptionManager>>()
        .prepare_for_recording(&session.stopped)
    {
        Ok(model_load) => model_load,
        Err(error) => {
            session.stopped.store(true, Ordering::Release);
            if finish(&session) {
                send(
                    &app,
                    Update {
                        done: true,
                        ..Default::default()
                    },
                );
            }
            return Err(error.to_string());
        }
    };
    if session.stopped.load(Ordering::Acquire) {
        return Ok(());
    }
    if let Some(model_load) = model_load {
        send(
            &app,
            Update {
                model_load: Some(model_load),
                ..Default::default()
            },
        );
    }

    let (phrases, queue) = mpsc::channel::<Vec<f32>>();
    let pending = Arc::new(AtomicUsize::new(0));
    let (ready, started) = mpsc::channel::<Result<(), String>>();

    // The stream is not `Send` everywhere, so one thread owns it for its life.
    let capture_pending = pending.clone();
    let capture_session = session.clone();
    let capture_app = app.clone();
    std::thread::spawn(move || {
        capture(
            capture_app,
            capture_session,
            phrases,
            capture_pending,
            ready,
        )
    });

    let delivery_session = session.clone();
    std::thread::spawn(move || {
        for phrase in queue {
            let mut update = match transcribe(&app, phrase) {
                Ok(text) => phrase_update(&app, text, mode),
                Err(e) => Update {
                    error: Some(e),
                    ..Default::default()
                },
            };
            update.pending = pending.fetch_sub(1, Ordering::AcqRel).saturating_sub(1);
            to.publish(&app, update);
        }
        // The capture thread has ended, however it ended.
        if finish(&delivery_session) {
            send(
                &app,
                Update {
                    done: true,
                    no_playback: delivery_session.recording.load(Ordering::Acquire)
                        && !delivery_session.received_playback.load(Ordering::Acquire)
                        && mode != ComputerAudioOutputMode::Original,
                    ..Default::default()
                },
            );
        }
    });

    let outcome = started
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|_| Err("The sound device did not respond".into()));
    if outcome.is_err() {
        session.stopped.store(true, Ordering::Release);
        finish(&session);
    }
    outcome
}

fn capture(
    app: AppHandle,
    session: Arc<CaptureSession>,
    phrases: mpsc::Sender<Vec<f32>>,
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
        Ok((
            stream,
            rate,
            Resampled::new(rate).map_err(|e| e.to_string())?,
        ))
    })();
    let (stream, rate, mut resampler) = match opened {
        Ok(ok) => ok,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    {
        // Serialize the start notification with Stop and the status snapshot.
        let Ok(running) = RUNNING.lock() else {
            let _ = ready.send(Err("capture lock poisoned".into()));
            return;
        };
        if session.stopped.load(Ordering::Acquire) {
            let _ = ready.send(Ok(()));
            return;
        }
        if let Err(error) = stream.play() {
            let _ = ready.send(Err(error.to_string()));
            return;
        }
        session.recording.store(true, Ordering::Release);
        send(
            &app,
            Update {
                recording: true,
                ..Default::default()
            },
        );
        drop(running);
    }
    let _ = ready.send(Ok(()));
    info!("Capturing computer audio at {rate} Hz");

    let vad_enabled = get_settings(&app).vad_enabled;
    let mut segmenter = Segmenter::new(16_000, vad_enabled);
    let received = std::cell::Cell::new(0usize);
    let resampled = std::cell::Cell::new(0usize);
    let sent = std::cell::Cell::new(0usize);
    let emit = |phrase: Vec<f32>| {
        debug!("Computer Audio chunk: output_start={} samples={} duration_ms={} vad={} decoder=new batch",
            sent.get(), phrase.len(), phrase.len() / 16, vad_enabled);
        sent.set(sent.get() + phrase.len());
        pending.fetch_add(1, Ordering::AcqRel);
        info!(
            "Computer audio phrase: {:.1}s, level {:.4}",
            phrase.len() as f32 / 16_000.0,
            rms(&phrase)
        );
        let _ = phrases.send(phrase);
    };
    let handle_block = |block: Vec<f32>, resampler: &mut Resampled, segmenter: &mut Segmenter| {
        received.set(received.get() + block.len());
        if let Err(error) = resampler.push(block.into_iter()) {
            send(
                &app,
                Update {
                    error: Some(error.to_string()),
                    ..Default::default()
                },
            );
            return;
        }
        let samples = resampler.take_output();
        resampled.set(resampled.get() + samples.len());
        if let Some(phrase) = segmenter.push(&samples) {
            emit(phrase);
        }
    };
    let mut last_audio = Instant::now();
    // The loudest block of each few seconds, to tell silence from low volume.
    let (mut peak, mut reported) = (0.0f32, Instant::now());
    while !session.stopped.load(Ordering::Acquire) {
        match incoming.recv_timeout(Duration::from_millis(100)) {
            Ok(block) => {
                last_audio = Instant::now();
                peak = peak.max(rms(&block));
                handle_block(block, &mut resampler, &mut segmenter);
            }
            // Loopback delivers nothing at all while nothing is playing.
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if vad_enabled && last_audio.elapsed().as_secs_f32() >= PAUSE_SECONDS {
                    if let Some(phrase) = segmenter.take() {
                        emit(phrase);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if reported.elapsed() >= Duration::from_secs(3) {
            debug!("Computer audio peak level {peak:.4} (speech needs {SILENCE_RMS})");
            (peak, reported) = (0.0, Instant::now());
        }
    }
    // Stop callbacks first, then consume blocks they already handed off.
    drop(stream);
    for block in incoming.try_iter() {
        handle_block(block, &mut resampler, &mut segmenter);
    }
    match resampler.finish() {
        Ok(tail) => {
            resampled.set(resampled.get() + tail.len());
            // Preserve the delayed end of an utterance without creating a
            // standalone phrase out of the resampler's trailing silence.
            if !vad_enabled || segmenter.heard || rms(&tail) >= SILENCE_RMS {
                segmenter.audio.extend(tail);
            }
        }
        Err(error) => send(
            &app,
            Update {
                error: Some(error.to_string()),
                ..Default::default()
            },
        ),
    }
    if let Some(phrase) = segmenter.finish() {
        emit(phrase);
    }
    session
        .received_playback
        .store(received.get() > 0, Ordering::Release);
    debug!("Computer Audio PCM: input_hz={rate} received={} resampled={} processed={} filtered={}, device_drops=unknown",
        received.get(), resampled.get(), sent.get(), resampled.get().saturating_sub(sent.get()));
}

/// Transcribe a whole audio or video file, reporting each piece as it is done.
pub fn transcribe_file(
    app: &AppHandle,
    path: &Path,
    type_into_apps: bool,
    file: Option<PathBuf>,
    lock_typing_target: bool,
) -> Result<(), String> {
    let session = begin_session(true)?;
    let destination = Destination::new(app, &session, type_into_apps, file, lock_typing_target);
    let result = transcribe_file_pieces(app, path, &session, &destination);
    finish(&session);
    result
}

fn transcribe_file_pieces(
    app: &AppHandle,
    path: &Path,
    session: &CaptureSession,
    destination: &Destination,
) -> Result<(), String> {
    let settings = get_settings(app);
    let mode = settings.computer_audio_output_mode;
    debug!("Computer Audio file output mode: {mode:?}");
    let samples = decode_audio_file(path).map_err(|e| e.to_string())?;
    let vad_enabled = settings.vad_enabled;
    let pieces = if vad_enabled {
        split_at_quiet(&samples, FILE_PIECE)
    } else {
        samples.chunks(FILE_PIECE).collect()
    };
    let total = pieces.len();
    for (i, piece) in pieces.into_iter().enumerate() {
        if session.stopped.load(Ordering::Acquire) {
            break;
        }
        if vad_enabled && rms(piece) < SILENCE_RMS {
            continue;
        }
        let text = transcribe(app, piece.to_vec())?;
        let mut update = phrase_update(app, text, mode);
        update.pending = total - i - 1;
        destination.publish(app, update);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_translation_does_not_publish_source_as_translated_output() {
        let source = "آپ کا نام کیا ہے".to_string();
        let failure = Err("IndicTrans2 failed".to_string());
        let english = output_update(
            source.clone(),
            ComputerAudioOutputMode::TranslateToEnglish,
            failure.clone(),
        );
        assert!(english.text.is_none());
        assert_eq!(english.error.as_deref(), Some("IndicTrans2 failed"));

        let both = output_update(
            source.clone(),
            ComputerAudioOutputMode::OriginalAndTranslation,
            failure,
        );
        assert_eq!(both.text, Some(source));
        assert_eq!(both.error.as_deref(), Some("IndicTrans2 failed"));
    }

    #[test]
    fn a_pause_ends_a_phrase_and_silence_alone_never_does() {
        let mut s = Segmenter::new(1000, true);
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

    #[test]
    fn bypass_preserves_leading_silence_boundary_samples_and_short_tail() {
        let mut audio = vec![0.0; 12_275];
        audio[11_997..].fill(0.071);
        let mut segmenter = Segmenter::new(1000, false);
        let mut output = Vec::new();
        for block in audio.chunks(199) {
            if let Some(chunk) = segmenter.push(block) {
                assert_eq!(chunk.len(), 12_000);
                output.extend(chunk);
            }
        }
        output.extend(segmenter.finish().unwrap());
        assert_eq!(output, audio);
    }

    #[test]
    fn hard_cut_keeps_a_short_continuation_before_the_next_pause() {
        let mut segmenter = Segmenter::new(1000, true);
        let speech = vec![0.12; 12_120];
        let first = segmenter.push(&speech).unwrap();
        assert_eq!(first.len(), 12_000);
        let tail = segmenter.push(&[0.0; 700]).unwrap();
        assert_eq!(&tail[..120], &speech[12_000..]);
    }
}
