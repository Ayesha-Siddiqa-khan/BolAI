//! Compatibility engine: model metadata x runtime capabilities -> status.
//! Pure logic; no I/O except an optional existence check for executables.

use super::*;
use std::path::Path;

pub fn builtin_runtimes() -> Vec<RegistryRuntime> {
    vec![
        RegistryRuntime {
            id: "builtin-transcribe-cpp".into(),
            name: "transcribe.cpp (bundled)".into(),
            kind: RuntimeKind::TranscribeCpp,
            executable: None,
            approved_sha256: None,
            enabled: true,
            formats: vec![Format::Gguf],
            tasks: vec![Task::SpeechRecognition],
        },
        RegistryRuntime {
            id: "external-llama-cpp".into(),
            name: "llama.cpp (external, user-configured)".into(),
            kind: RuntimeKind::LlamaCpp,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Gguf],
            tasks: vec![Task::TextGeneration, Task::Translation],
        },
        RegistryRuntime {
            id: "external-python-onnx".into(),
            name: "Python + ONNX Runtime (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Onnx],
            tasks: vec![Task::SpeechRecognition, Task::Ocr, Task::TextToSpeech],
        },
        RegistryRuntime {
            id: "external-python-ctranslate2".into(),
            name: "Python + CTranslate2 (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::CTranslate2],
            tasks: vec![Task::SpeechRecognition, Task::Translation],
        },
        RegistryRuntime {
            id: "external-python-omnivoice".into(),
            name: "Python + OmniVoice (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Safetensors],
            tasks: vec![Task::TextToSpeech],
        },
        RegistryRuntime {
            id: "external-python-onnx-asr".into(),
            name: "Python + onnx-asr (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Onnx],
            tasks: vec![Task::SpeechRecognition],
        },
        RegistryRuntime {
            id: "external-python-canary-onnx".into(),
            name: "Python + ONNX Runtime for Canary models (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Onnx],
            tasks: vec![Task::SpeechRecognition],
        },
        RegistryRuntime {
            id: "external-python-bark".into(),
            name: "Python + Bark loader (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Bark],
            tasks: vec![Task::SpeechRecognition],
        },
        RegistryRuntime {
            id: "external-python-fermion".into(),
            name: "Python + Fermion Research (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Fermion],
            tasks: vec![Task::SpeechRecognition],
        },
        RegistryRuntime {
            id: "external-python-vosk".into(),
            name: "Python + Vosk (external)".into(),
            kind: RuntimeKind::PythonEnv,
            executable: None,
            approved_sha256: None,
            enabled: false,
            formats: vec![Format::Kaldi],
            tasks: vec![Task::SpeechRecognition],
        },
    ]
}

pub fn runtime_status(rt: &RegistryRuntime) -> RuntimeStatus {
    if !rt.enabled {
        return RuntimeStatus::Disabled;
    }
    match rt.kind {
        // Bundled: present, but never proven to run until a test inference.
        RuntimeKind::TranscribeCpp => RuntimeStatus::TestingRequired,
        _ => match (&rt.executable, &rt.approved_sha256) {
            (None, _) => RuntimeStatus::ConfigurationRequired,
            (Some(p), _) if !Path::new(p).exists() => RuntimeStatus::NotInstalled,
            (Some(_), None) => RuntimeStatus::ConfigurationRequired,
            (Some(_), Some(_)) => RuntimeStatus::TestingRequired,
        },
    }
}

fn runtime_usable(rt: &RegistryRuntime) -> bool {
    matches!(
        runtime_status(rt),
        RuntimeStatus::Available | RuntimeStatus::Installed | RuntimeStatus::TestingRequired
    )
}

pub fn model_status(m: &RegistryModel, runtimes: &[RegistryRuntime]) -> (ModelStatus, Vec<String>) {
    if m.verified {
        let ids = matching(m, runtimes, true);
        return (ModelStatus::Verified, ids);
    }
    if m.format == Format::Unknown {
        return (ModelStatus::NotAModel, vec![]);
    }
    if !m.missing_files.is_empty() {
        return (ModelStatus::IncompletePackage, vec![]);
    }
    // OmniVoice text-to-speech checkpoints are the one Safetensors family a worker runs.
    let omnivoice_tts =
        m.task == Task::TextToSpeech && m.architecture.as_deref() == Some("omnivoice");
    if !omnivoice_tts
        && matches!(
            m.format,
            Format::PyTorch | Format::Safetensors | Format::Cactus
        )
    {
        // No bundled path runs raw framework checkpoints.
        return (ModelStatus::UnsupportedOnThisProfile, vec![]);
    }
    if m.task == Task::Unknown || m.architecture.is_none() {
        return (ModelStatus::ArchitectureUnverified, vec![]);
    }
    let usable = matching(m, runtimes, true);
    if !usable.is_empty() {
        return (ModelStatus::CompatibleTestingRequired, usable);
    }
    if matching(m, runtimes, false).is_empty() {
        (ModelStatus::UnsupportedOnThisProfile, vec![])
    } else {
        (ModelStatus::RuntimeMissing, vec![])
    }
}

/// Runtimes whose declared formats and tasks cover the model. With
/// `must_be_usable`, runtimes that are disabled/unconfigured are excluded.
fn matching(m: &RegistryModel, runtimes: &[RegistryRuntime], must_be_usable: bool) -> Vec<String> {
    runtimes
        .iter()
        .filter(|r| r.formats.contains(&m.format) && r.tasks.contains(&m.task))
        .filter(|r| !must_be_usable || runtime_usable(r))
        .map(|r| r.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(format: Format, task: Task) -> RegistryModel {
        RegistryModel {
            id: "x".into(),
            name: "x".into(),
            path: "/x".into(),
            task,
            format,
            size_bytes: 1.0,
            licence: None,
            architecture: Some("arch".into()),
            notes: vec![],
            missing_files: vec![],
            verified: false,
            languages: vec![],
        }
    }

    #[test]
    fn asr_gguf_is_compatible_testing_required() {
        let rts = builtin_runtimes();
        let (s, ids) = model_status(&model(Format::Gguf, Task::SpeechRecognition), &rts);
        assert_eq!(s, ModelStatus::CompatibleTestingRequired);
        assert_eq!(ids, vec!["builtin-transcribe-cpp".to_string()]);
    }

    #[test]
    fn llm_gguf_needs_external_runtime() {
        let rts = builtin_runtimes();
        let (s, _) = model_status(&model(Format::Gguf, Task::TextGeneration), &rts);
        assert_eq!(s, ModelStatus::RuntimeMissing);
    }

    #[test]
    fn missing_files_mean_incomplete() {
        let mut m = model(Format::Onnx, Task::SpeechRecognition);
        m.missing_files.push("encoder.onnx".into());
        assert_eq!(
            model_status(&m, &builtin_runtimes()).0,
            ModelStatus::IncompletePackage
        );
    }

    #[test]
    fn never_verified_without_flag() {
        let (s, _) = model_status(
            &model(Format::Gguf, Task::SpeechRecognition),
            &builtin_runtimes(),
        );
        assert_ne!(s, ModelStatus::Verified);
    }

    #[test]
    fn unconfigured_external_runtime_is_configuration_required() {
        let mut rt = builtin_runtimes().remove(1);
        rt.enabled = true;
        assert_eq!(runtime_status(&rt), RuntimeStatus::ConfigurationRequired);
    }
}
