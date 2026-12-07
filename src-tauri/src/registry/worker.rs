//! JSON-lines protocol and process handling for BOL AI's external workers.
//!
//! STATUS: written, not compiled in the app, not run against a real Python.
//!
//! Rules: the worker script is BOL AI's own bundled file, started with
//! `python -I -u <script>`. Nothing is ever run from a model folder. The
//! interpreter must be one the user approved (path + SHA-256 checked by the
//! caller). Working directory is a BOL AI temp directory, never the model.

use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Arguments for the interpreter: isolated mode, unbuffered, then the script.
pub fn build_args(script: &Path) -> Vec<OsString> {
    vec!["-I".into(), "-u".into(), script.as_os_str().to_owned()]
}

/// One request line (with trailing newline).
pub fn encode_request(id: u64, op: &str, fields: Value) -> String {
    let mut obj = json!({ "id": id, "op": op });
    if let (Some(o), Some(f)) = (obj.as_object_mut(), fields.as_object()) {
        for (k, v) in f {
            o.insert(k.clone(), v.clone());
        }
    }
    format!("{obj}\n")
}

/// Parse a response line. Non-JSON lines (library noise) give `None`.
pub fn parse_response(line: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    v.get("id")?;
    Some(v)
}

/// Little-endian f32 bytes, the audio file format the worker reads.
pub fn f32_bytes(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 4);
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Turn a response into `Ok(value)` or the worker's error message.
pub fn into_result(resp: Value) -> Result<Value, String> {
    if resp.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(resp)
    } else {
        Err(resp
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("worker reported an unknown error")
            .to_string())
    }
}

pub struct WorkerProcess {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
    next_id: u64,
}

impl WorkerProcess {
    pub fn spawn(python: &Path, script: &Path, cwd: &Path) -> Result<Self, String> {
        Self::spawn_with_env(python, script, cwd, &[])
    }

    /// [`Self::spawn`] with extra environment variables.
    pub fn spawn_with_env(
        python: &Path,
        script: &Path,
        cwd: &Path,
        env: &[(&str, OsString)],
    ) -> Result<Self, String> {
        let mut cmd = Command::new(python);
        // With a private environment, inherited cache locations must not leak in.
        if !env.is_empty() {
            for (name, _) in std::env::vars_os() {
                let upper = name.to_string_lossy().to_uppercase();
                if upper.starts_with("HF_")
                    || upper.starts_with("HUGGINGFACE_")
                    || ["TRANSFORMERS_CACHE", "TORCH_HOME", "XDG_CACHE_HOME"]
                        .contains(&upper.as_str())
                {
                    cmd.env_remove(&name);
                }
            }
        }
        cmd.envs(env.iter().map(|(k, v)| (k, v)));
        cmd.args(build_args(script))
            .current_dir(cwd)
            .env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .env("PYTHONUTF8", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("cannot start worker: {e}"))?;
        let stdin = child.stdin.take().ok_or("no worker stdin")?;
        let stdout = child.stdout.take().ok_or("no worker stdout")?;
        let stderr = child.stderr.take().ok_or("no worker stderr")?;

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        // Drain stderr so the child never blocks on a full pipe.
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                log::debug!("[asr-worker] {line}");
            }
        });
        Ok(Self {
            child,
            stdin,
            rx,
            next_id: 1,
        })
    }

    /// Send one request and wait for the response carrying its id.
    pub fn call(&mut self, op: &str, fields: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.stdin
            .write_all(encode_request(id, op, fields).as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("worker is not accepting requests: {e}"))?;
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(line) => {
                    if let Some(v) = parse_response(&line) {
                        if v.get("id").and_then(Value::as_u64) == Some(id) {
                            return into_result(v);
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("worker did not answer '{op}' in time"))
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("worker exited unexpectedly".into())
                }
            }
        }
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_are_isolated_and_unbuffered() {
        let a = build_args(Path::new("w.py"));
        assert_eq!(a[0], "-I");
        assert_eq!(a[1], "-u");
        assert_eq!(a[2], "w.py");
    }

    #[test]
    fn request_is_one_json_line() {
        let s = encode_request(
            7,
            "transcribe",
            json!({"language": "ur", "audio_path": "a.f32"}),
        );
        assert!(s.ends_with('\n'));
        assert_eq!(s.matches('\n').count(), 1);
        let v: Value = serde_json::from_str(s.trim()).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["op"], "transcribe");
        assert_eq!(v["language"], "ur");
    }

    #[test]
    fn noise_lines_are_ignored() {
        assert!(parse_response("Loading model...").is_none());
        assert!(parse_response("{\"no_id\":1}").is_none());
        assert!(parse_response("{\"id\":3,\"ok\":true}").is_some());
    }

    #[test]
    fn urdu_survives_a_round_trip_as_ascii_escaped_json() {
        let line = "{\"id\":1,\"ok\":true,\"text\":\"\\u0633\\u0644\\u0627\\u0645\"}";
        let v = parse_response(line).unwrap();
        assert_eq!(v["text"], "سلام");
    }

    #[test]
    fn errors_come_through() {
        let e = into_result(json!({"id":1,"ok":false,"error":"boom"})).unwrap_err();
        assert_eq!(e, "boom");
        assert!(into_result(json!({"id":1,"ok":true})).is_ok());
    }

    #[test]
    fn f32_bytes_are_little_endian() {
        assert_eq!(f32_bytes(&[1.0]), vec![0, 0, 0x80, 0x3f]);
        assert_eq!(f32_bytes(&[0.0, 0.0]).len(), 8);
    }
}
