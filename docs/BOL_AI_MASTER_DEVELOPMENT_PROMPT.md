# BOL AI — Master Development and Architecture Transformation Instructions

## 1. Your Role

Act as a senior software architect, AI inference engineer, Rust and Tauri developer, frontend engineer, UI/UX designer, application security specialist and software quality assurance engineer.

Your responsibility is to study, understand and progressively transform the existing Handy open-source application into an independent, extensible, privacy-focused local AI desktop application called BOL AI.

Prioritise architectural correctness, maintainability, compatibility, reliability, security and resource efficiency over development speed.

Do not rush the implementation. Do not make speculative architectural changes without first understanding the existing codebase.

## 2. Project Information

**Application name:** BOL AI

**Urdu name:** بول اے آئی

**English tagline:** Your Voice. Your Words. Your Privacy.

**Urdu tagline:** آپ بولیں، ہم لکھیں۔

**Project directory:**

`E:\github\BolAI`

**Original upstream repository:**

https://github.com/cjpais/Handy

**Base version:** v0.10.2

**Existing development branch:** bolai-development, unless subsequently changed.

The original source code has already been downloaded successfully.

Frontend dependencies have already been installed using:

`bun install --frozen-lockfile`

The existing standalone Handy application is also installed and operational on the development computer.

Do not interfere with that installation.

## 3. Mandatory Project Rules and Agent Instructions

Before performing any implementation:

- Read and follow the existing AGENTS.md.
- Read CLAUDE.md.
- Read applicable project-specific instruction files.
- Inspect BUILD.md and relevant development documentation.
- Inspect the existing shared agent skills configuration.
- Review the project setup document supplied by the project owner.
- Review the existing Graphify and Git hooks configuration where applicable.
- Follow all repository-specific engineering and security requirements.
- Respect the established project structure and development workflow.

Do not overwrite, remove or bypass the project owner's instructions.

If instructions conflict, identify and report the conflict before proceeding with the affected operation.

Preserve all existing user-created files.

This prompt authorises implementation within the BolAI repository, subject to the project's existing approval and security rules.

## 4. First Study the Existing Application

Perform a comprehensive examination of the actual codebase before modifying it.

Study:

- Application architecture
- Rust backend
- Tauri configuration
- React and TypeScript frontend
- Existing model management system
- Existing inference engines
- Audio recording pipeline
- Microphone device management
- Voice Activity Detection
- Global keyboard shortcuts
- Push-to-talk and toggle recording
- Automatic transcription
- Clipboard handling
- Automatic text insertion
- System tray integration
- Transcription history
- Application settings
- Model downloading
- Model caching
- GPU and CPU inference
- Model lifecycle management
- Existing updater
- Application permissions
- Local databases and configuration
- Internationalisation
- Build and packaging system
- Existing automated tests
- GitHub workflows

Identify reusable components and their relationships.

Do not unnecessarily rewrite functionality that already works.

Create an initial architecture assessment documenting the existing design, limitations and proposed changes.

## 5. Primary Product Vision

Transform Handy into BOL AI, an extensible, local-first AI desktop application with a centralised Universal Model and Runtime Management System.

The application must support multiple AI model formats, architectures, inference runtimes and AI tasks.

The architecture must allow new compatible models to be registered through the application interface without requiring source code changes for every model.

The application must not be permanently tied to Whisper, GGUF, ONNX, Python or any other single inference technology.

Preserve Handy's existing successful voice typing experience as a core BOL AI feature.

## 6. Existing Local Model Library

The project owner already has a substantial local AI model collection.

The primary existing model directory is:

`E:\github\BOBO — The AI-Native Browser\models`

The project owner explicitly authorises read-only inspection of this model directory for this task.

This authorisation does not permit modification, deletion, movement or duplication of existing model files, or access to unrelated directories.

Follow AGENTS.md and any additional approval requirements governing external directory access.

Inspect the actual model directory recursively where appropriate.

The following inventory is based on the previously supplied screenshots and must be verified against the actual filesystem.

### Speech-to-Text Models

- Faster Whisper Large V3
- Faster Whisper Small
- Shruti Urdu
- Indic Transcribe Core ONNX
- IndicConformer Urdu, if present
- Parakeet V2 INT8
- Vosk Small English
- Urdu Sukhan ASR, if present
- Other locally available speech recognition models

### Large Language Models

- LFM 2.5 1.2B Instruct
- LFM3 1.7B
- LFM3 1.7B AD Q6_K GGUF
- LFM3 1.7B BF16 GGUF
- Spark-X2.6-4B
- Spark-X2.6-4B AD Q4_K_M GGUF
- Spark-X2.6-4B BF16 GGUF
- Other compatible local language models

### Text-to-Speech Models

- OmniVoice Urdu 6000
- Other locally available speech synthesis models

### Translation Models

- QuickMT English-Urdu INT8
- Other locally available translation models

### OCR and Document Processing Models

- Unlimited-OCR 2
- OCRia Nano 1
- Other verified OCR and document processing models

### Additional Models Requiring Identification

- Kenzan-Hoku model variants
- Woof
- Any additional model directories or files discovered during inspection

Do not assume the task, architecture or runtime of an unidentified model solely from its name.

### Existing Runtime Directories

Inspect and identify the purpose of available runtime directories, including:

- llama-runtime
- omnivoice-runtime
- parakeet-runtime
- translate-runtime
- transcribe
- Existing Python virtual environments
- Hugging Face model caches
- Any additional runtime directories discovered

Distinguish actual models from runtime binaries, scripts, caches, tokenizers, dependencies and supporting files.

Treat the supplied model inventory as a starting point, not as an exhaustive or verified list.

Every discovered model must be accounted for in the inventory and compatibility report.

## 7. Universal Model Discovery

Implement an intelligent local model discovery system.

The user must be able to register one or multiple model library directories.

Support:

- Browse Model File
- Browse Model Folder
- Add Model Library
- Remove Model Library
- Scan Model Library
- Rescan Models
- Refresh Model List
- Automatic discovery
- Manual registration
- Editing model metadata
- Searching models
- Filtering models
- Importing and exporting model configurations

Discover models from the existing BOBO model directory without copying them into BolAI.

Store references to their original absolute paths.

Support models located on different drives and external storage.

Handle Windows paths containing spaces, Unicode characters and special punctuation correctly.

Do not hardcode the BOBO model path as the only permitted model directory.

It must be configurable through the interface.

Avoid unnecessarily scanning unrelated directories.

Do not follow unsafe symbolic links or junctions outside approved model directories.

## 8. Supported Model Formats

Design a format-aware and architecture-aware model detection system.

Evaluate and support the formats relevant to the discovered local model collection, including:

- GGUF
- GGML
- Whisper BIN
- ONNX
- Quantised ONNX
- SafeTensors
- CTranslate2
- PyTorch model files
- NeMo
- Cactus model files
- Vosk model directories
- Hugging Face model directories
- Multi-file model architectures
- Custom executable-based models
- Additional formats supported by registered runtime adapters

A model file extension alone must never be treated as sufficient evidence of runtime compatibility.

Inspect model metadata, configuration files, architecture identifiers, tokenizer information, required operators and other supporting files.

Identify incomplete model directories and missing dependencies.

## 9. Multi-Runtime Inference Architecture

Implement a central Runtime Manager and an extensible runtime adapter architecture.

Study and preserve the inference engines already implemented by Handy v0.10.2.

Evaluate and integrate the runtime engines required by the actual local model inventory.

The target runtime architecture should accommodate:

| Runtime         | Primary purpose                                           |
| --------------- | --------------------------------------------------------- |
| llama.cpp       | Compatible GGUF language and multimodal models            |
| Whisper.cpp     | Compatible Whisper speech recognition models              |
| ONNX Runtime    | Compatible speech, translation, OCR and other ONNX models |
| CTranslate2     | Faster Whisper and other compatible models                |
| Faster Whisper  | Local speech recognition                                  |
| Vosk            | Lightweight speech recognition                            |
| Cactus / Needle | Compatible lightweight speech models                      |
| Python Runtime  | Models requiring Python-based inference                   |
| PyTorch         | Models requiring PyTorch                                  |
| Transformers    | Compatible Hugging Face architectures                     |
| Ollama          | Optional locally available model serving                  |
| Local API       | Local inference server integration                        |
| Custom Runtime  | User-configured external inference engines                |

Do not install redundant inference engines when an existing compatible runtime can be reused.

Do not introduce unnecessary dependencies simply because they appear in this list.

Prioritise actual compatibility with the available local models.

Distinguish between inference engines, model-serving applications, SDKs, language bindings and model-specific adapters.

The runtime manager must support:

- Built-in runtimes
- Bundled runtimes
- Externally installed runtimes
- User-selected runtime executables
- Python virtual environments
- Local inference servers
- Model-specific adapters
- Future runtime extensions

A registered runtime must have a clearly defined interface and capability contract.

## 10. Runtime Manager Interface

Create a dedicated Runtime Manager within BOL AI.

The user must be able to:

- View all registered runtimes
- Add a runtime
- Browse a runtime executable
- Browse a Python environment
- Configure runtime arguments
- Configure a working directory
- Configure local API endpoints
- Detect the installed runtime version
- Test runtime availability
- Test runtime functionality
- Edit runtime configuration
- Enable or disable runtimes
- Remove runtime registrations

Display meaningful runtime statuses:

- Available
- Installed
- Not installed
- Configuration required
- Incompatible
- Disabled
- Error
- Testing required

Never present a runtime as working merely because its name appears in the interface.

Separate runtime registration from verified runtime readiness.

Do not silently install or update runtimes.

## 11. Dynamic Runtime-Based Model Filtering

This is a mandatory core product requirement.

When the user selects an inference runtime, the application must display the models genuinely compatible with that runtime.

Examples:

**When llama.cpp is selected:**

Display compatible GGUF models, such as verified LFM and Spark variants.

**When ONNX Runtime is selected:**

Display compatible ONNX models, such as verified Shruti, Indic Transcribe, Parakeet and other supported models.

**When CTranslate2 is selected:**

Display compatible Faster Whisper and other CTranslate2 models.

**When Vosk is selected:**

Display compatible Vosk model directories.

**When Python Runtime is selected:**

Display models with verified Python-based inference adapters.

The filtering mechanism must be based on actual compatibility metadata, not hardcoded model names.

Support models that can operate through more than one runtime.

Allow filtering by:

- Runtime
- Model category
- Model architecture
- Model format
- Language
- Quantisation
- Device support
- Model size
- Compatibility status
- Availability

Provide an All Models and All Runtimes view.

Models that are discovered but not yet supported must remain visible in the catalogue with an accurate compatibility status and explanation.

## 12. Universal Model Manager Interface

Create a professional, responsive Model Manager integrated with the existing application design.

Include:

- Model Library
- All Models
- Installed Models
- Available Models
- Runtime Manager
- Add Model
- Browse Model File
- Browse Model Folder
- Scan Directory
- Refresh Models
- Search Models
- Model Category Filter
- Runtime Filter
- Model Format Filter
- Device Filter
- Test Compatibility
- Test Inference
- Edit Model
- Set Default
- Remove Registration

For each model, display appropriate information:

- Model name
- Category
- Architecture
- Format
- Quantisation
- File size
- Supported languages
- Compatible runtimes
- Selected runtime
- CPU support
- GPU support
- Model location
- Availability
- Compatibility status
- Loading status
- Licence information, when available
- Benchmark results, when measured

Provide clear explanations for missing files, unsupported architectures and unavailable runtimes.

Removing a model registration must not delete the underlying model files.

## 13. Persistent Model and Runtime Registry

Create a central, persistent registry that survives application restarts.

Reuse the existing application persistence mechanism where suitable.

The model registry should support:

- Unique model ID
- Display name
- Source directory
- Absolute file path
- Model format
- Architecture
- Category
- Capabilities
- Supported languages
- Quantisation
- Compatible runtime IDs
- Selected runtime ID
- Runtime-specific parameters
- Tokenizer and supporting file locations
- Device configuration
- CPU thread configuration
- Context length, where applicable
- Compatibility state
- Last verification result
- Default model assignment
- Model origin
- Licence metadata

The runtime registry should support:

- Unique runtime ID
- Runtime name
- Runtime version
- Runtime type
- Executable path
- Working directory
- Supported architectures
- Supported model formats
- Supported task types
- Configuration schema
- Environment variables
- Device capabilities
- Availability status
- Health-check configuration

Implement configuration validation, schema versioning and safe migration of existing application settings.

Prevent duplicate model registrations.

Do not reset existing user settings unnecessarily.

## 14. Runtime Adapter and Inference Contracts

Design a reusable runtime abstraction.

Use the existing architecture where it provides suitable abstractions.

Each runtime adapter should implement the relevant lifecycle operations:

- Discover
- Validate
- Initialise
- Load Model
- Run Inference
- Stream Results
- Cancel Request
- Unload Model
- Report Status
- Report Errors
- Health Check
- Shutdown

Use task-specific inference contracts.

Do not force speech recognition, LLMs, OCR, translation and text-to-speech through one incompatible generic inference interface.

Create appropriate interfaces for:

- Speech recognition
- Text generation
- Audio generation
- Translation
- OCR and document parsing
- Other discovered task categories

Implement model-specific preprocessing, tokenisation, decoding and post-processing where required.

Avoid assuming that every ONNX model can run through the same preprocessing and decoding pipeline.

Where an installed model cannot be supported without a new architecture-specific adapter, document the requirement and implement it where feasible.

Never simulate successful model support.

## 15. Preserve and Improve Global Voice Typing

The original Handy voice typing functionality must remain a core BOL AI capability.

Preserve:

- Global keyboard shortcuts
- Ctrl + Space transcription shortcut, unless changed by the user
- Push-to-talk
- Toggle recording
- Cancellation shortcut
- Microphone selection
- Voice Activity Detection
- Recording indicators
- Automatic text insertion
- Clipboard behaviour
- Transcription history
- System tray operation
- Launch at startup
- Offline transcription
- Existing Whisper model support

The user must continue to be able to dictate directly into:

- ChatGPT
- Claude
- VS Code
- Web browsers
- WhatsApp
- Microsoft Word
- Other Windows applications supporting text input

Registered, compatible Speech-to-Text models must automatically become available in the existing transcription model selector.

Only models capable of speech recognition should appear as transcription engines.

Non-speech models must remain available in their appropriate task categories.

Preserve existing functionality during runtime switching.

## 16. Urdu Speech Recognition

Urdu support is a major product priority.

Integrate and validate the locally available Urdu speech recognition models, including:

- Shruti Urdu
- Indic Transcribe Core ONNX
- IndicConformer Urdu, if available
- Whisper multilingual models
- Other verified Urdu speech models

Support:

- Pakistani Urdu pronunciation
- Pure Urdu dictation
- Urdu-English mixed conversations
- English technical terminology
- Urdu Unicode
- Right-to-left text
- Mixed-direction text
- Accurate clipboard insertion

Provide language selection and automatic language detection only where genuinely supported by the selected model.

Do not advertise Urdu support for a model that does not support Urdu.

Reuse the existing microphone pipeline wherever possible.

Implement the correct model-specific audio preprocessing and decoding requirements.

## 17. Additional AI Capabilities

The model management architecture must extend beyond speech recognition.

Organise registered models according to their actual capabilities.

### Local LLMs

Enable compatible language models to support local text-processing workflows, such as:

- Grammar correction
- Spelling correction
- Punctuation restoration
- Transcript formatting
- Text rewriting
- Summarisation
- Technical terminology correction

Make transcript post-processing optional.

Never silently change the meaning of dictated text.

Preserve access to the original transcription.

### Translation

Support compatible local translation models for:

- Urdu to English
- English to Urdu
- Other verified language pairs

### Text-to-Speech

Support compatible local voice synthesis models for:

- Text playback
- Urdu voice generation
- Other supported languages

### OCR

Support compatible document recognition models for:

- Image-to-text
- Scanned document recognition
- PDF parsing, where supported
- Table extraction, where supported

Provide task-appropriate model testing interfaces.

Keep these capabilities modular.

Do not unnecessarily redesign the core voice typing workflow to accommodate additional AI tasks.

## 18. Model Loading and Resource Management

The target development computer has:

- Windows 11 Pro x64
- Intel Core i7-7700K
- 16 GB RAM
- CPU-first local inference requirements

Dedicated GPU availability must not be assumed.

Implement resource-conscious model management:

- Lazy loading
- Model session reuse
- Automatic model unloading
- Configurable idle timeout
- Configurable CPU thread limits
- Memory usage monitoring
- Cancellation
- Background inference
- Resource cleanup
- Graceful runtime shutdown
- Controlled concurrent model loading

Do not load every discovered model into memory.

Discovery and registration should use lightweight metadata inspection.

Only load the model required for the current operation.

Support CPU inference wherever the model and runtime permit it.

Allow GPU acceleration where available and compatible.

Avoid blocking the frontend during inference.

Provide meaningful errors for insufficient RAM, unsupported hardware and unavailable acceleration backends.

## 19. BOL AI Branding and Rebranding

Replace the application-facing Handy branding with BOL AI.

Use:

**English name:** BOL AI

**Urdu name:** بول اے آئی

**English tagline:** Your Voice. Your Words. Your Privacy.

**Urdu tagline:** آپ بولیں، ہم لکھیں۔

Inspect and update the relevant branding locations, including:

- Application product name
- Window titles
- Application logo
- Application icons
- Windows taskbar icon
- System tray icon
- Recording overlay
- Splash screen
- Onboarding screens
- Settings
- About page
- Installer branding
- Executable naming
- Package metadata
- Tauri configuration
- Application identifier
- Local application data directory
- Notifications
- Relevant documentation
- User-visible references to Handy

The project owner will provide the BOL AI logo and promotional image within the project or as explicitly authorised attachments.

Locate and use the supplied branding assets.

Do not replace the supplied logo with an unrelated design.

Generate appropriate application icon sizes and platform formats from the supplied icon using suitable tooling.

Preserve visual clarity at small sizes.

Use an independent application identifier selected according to the existing project naming conventions.

Ensure BOL AI and the original Handy application can coexist without sharing or overwriting each other's settings, databases, model configurations or application data.

Prevent accidental invocation of Handy's production update infrastructure.

Disable or appropriately isolate the upstream updater until an authorised BOL AI update infrastructure is configured.

## 20. UI/UX Requirements

Preserve the application's existing usability while adapting it to the BOL AI identity.

Create a clean, modern and consistent interface.

Suggested navigation:

- General
- Voice Typing
- History
- Models
- Runtimes
- AI Tools
- Advanced
- About

Adapt this structure to the existing architecture rather than forcing an unnecessary redesign.

Use consistent:

- Typography
- Spacing
- Icons
- Colours
- Buttons
- Status indicators
- Accessibility
- Error messages
- Loading indicators
- Light and dark themes

Support Urdu and English text rendering.

Ensure the interface works correctly at different Windows display scaling settings.

Avoid adding non-functional buttons or placeholder features that appear operational.

## 21. Offline Operation, Privacy and Security

BOL AI must remain local-first.

By default:

- Audio remains on the local computer.
- Transcriptions remain local.
- AI inference remains local.
- Model files remain local.
- No cloud API is required.
- No API token charges are introduced.
- No unauthorised telemetry is added.

External network access for inference must require explicit user configuration.

Validate all model paths and runtime arguments.

Custom executable runners must require explicit user approval before execution.

Do not automatically execute scripts discovered inside model directories.

Do not automatically enable trust_remote_code.

Protect against:

- Shell command injection
- Path traversal
- Unauthorised file access
- Unsafe runtime arguments
- Untrusted executables
- Malicious model metadata
- Unsafe deserialisation
- Unexpected network exposure

Use structured subprocess arguments rather than unsafe shell command construction.

Do not expose privileged local inference services to the network by default.

Preserve application permission boundaries.

## 22. Licensing and Intellectual Property

Handy is an upstream open-source project distributed under the MIT Licence.

Preserve the original LICENSE file and required copyright notices.

Do not remove legally required attribution.

Add appropriate BOL AI attribution for newly developed components.

Audit the licences of:

- Inference engines
- Third-party dependencies
- AI models
- Tokenizers
- Runtime binaries
- Redistributed assets

Distinguish local personal use from commercial redistribution rights.

Do not assume that every publicly downloadable AI model permits commercial redistribution.

Maintain a third-party licence inventory.

## 23. Git and Repository Management

The existing repository has an upstream relationship with the original Handy project.

Preserve the existing Git repository and upstream history.

Do not delete:

- .git
- .gitignore
- .gitattributes
- LICENSE
- User-created project instructions
- Existing agent configurations

Review the current Git status before modifying files.

Respect existing Git hooks and Graphify configuration.

Do not commit personal documents, model weights, local environments, credentials or large generated artefacts accidentally.

Review upstream GitHub Actions workflows and release configurations.

Do not trigger upstream publishing workflows.

Do not push changes, change Git remotes, publish releases or modify remote repositories without explicit approval.

Keep changes logically organised and reviewable.

Avoid destructive Git operations.

## 24. Development Environment

The following tools have already been installed or verified:

| Tool                          | Version / Status |
| ----------------------------- | ---------------- |
| Git                           | 2.52.0           |
| Rust                          | 1.100.0          |
| Cargo                         | 1.100.0          |
| Bun                           | 1.4.5            |
| CMake                         | 4.1.1-msvc1      |
| Visual Studio C++ Build Tools | Installed        |
| Vulkan SDK                    | 1.4.363.1        |
| glslc                         | Verified         |
| Frontend dependencies         | Installed        |

Do not reinstall these tools unnecessarily.

The original application has not yet been launched from the downloaded source code.

Do not assume that the complete Rust application build has already succeeded.

Inspect the existing build configuration and dependency requirements.

Use the installed development environment wherever possible.

Request approval before installing additional system-wide tools, large dependencies or SDKs.

## 25. Implementation Phases

Perform development in clearly defined, manageable phases.

### Phase 1 — Repository and Architecture Audit

- Read project instructions.
- Study existing application architecture.
- Identify existing runtimes and model management.
- Inspect branding assets.
- Inventory local models and runtimes.
- Identify compatibility requirements.
- Produce the architecture assessment.

### Phase 2 — Architecture Design

- Design the model registry.
- Design the runtime registry.
- Define compatibility detection.
- Define task-specific inference contracts.
- Define model discovery.
- Design model lifecycle management.
- Design the frontend integration.

### Phase 3 — BOL AI Rebranding

- Update application identity.
- Apply the supplied logo and icons.
- Update application-visible branding.
- Isolate application data.
- Preserve required attribution.
- Isolate upstream updater and publishing configuration.

### Phase 4 — Universal Model Manager

- Implement model library registration.
- Implement file and folder browsing.
- Implement model discovery.
- Implement persistent model registration.
- Implement runtime-based model filtering.
- Implement compatibility statuses.
- Implement model search and management.

### Phase 5 — Runtime Manager

- Preserve existing supported runtimes.
- Register existing external runtimes.
- Implement required runtime adapters.
- Add runtime configuration.
- Add runtime availability testing.
- Implement runtime selection.
- Implement safe custom runtime support.

### Phase 6 — Speech Recognition Integration

- Integrate compatible local Urdu models.
- Integrate available Faster Whisper models.
- Integrate compatible Parakeet and Vosk models.
- Connect the models to global voice typing.
- Preserve existing Whisper functionality.
- Implement model switching.

### Phase 7 — Additional AI Tasks

- Integrate compatible local LLMs.
- Integrate optional transcription post-processing.
- Integrate translation models.
- Integrate text-to-speech models.
- Integrate OCR models.
- Add task-appropriate testing interfaces.

### Phase 8 — Validation and Quality Assurance

- Validate configuration.
- Perform authorised static checks.
- Prepare unit and integration tests.
- Review security.
- Review resource management.
- Document unresolved compatibility issues.

### Phase 9 — Build and Packaging

Prepare the application for:

- Development build
- Production build
- Independent Windows executable
- Independent Windows installer
- Future BOL AI releases

Do not start a development server, launch the application, perform a full compilation, build an installer or publish a release at this stage without the project owner's explicit approval.

## 26. Testing and Acceptance Criteria

Prepare tests that demonstrate the following requirements.

### Model Discovery

- The existing local model directory can be registered.
- All discovered models appear in the catalogue.
- Runtime directories are not incorrectly displayed as models.
- Models remain in their original locations.
- New model folders can be browsed and registered.
- Duplicate registrations are prevented.

### Runtime Compatibility

- Selecting llama.cpp displays compatible models.
- Selecting ONNX Runtime displays compatible models.
- Selecting CTranslate2 displays compatible models.
- Selecting Vosk displays compatible models.
- Selecting a different runtime refreshes the filtered model list.
- Unsupported models display accurate explanations.
- Additional runtimes can be registered safely.

### Speech Recognition

- Existing Whisper functionality remains intact.
- Compatible Urdu models can be selected.
- Global voice typing works with supported engines.
- Model switching works correctly.
- Unicode Urdu text is inserted correctly.
- Transcription does not require an internet connection.

### Application Identity

- BOL AI branding appears correctly.
- Supplied icons are used.
- Original Handy and BOL AI have independent application identities.
- Existing Handy settings are not overwritten.
- BOL AI does not use unauthorised upstream update infrastructure.

### Persistence and Safety

- Registered models persist across restarts.
- Registered runtimes persist across restarts.
- Removing model registrations does not delete files.
- Custom runtime execution requires approval.
- Unsupported operations fail gracefully.
- The frontend remains responsive during inference.

Distinguish between tests prepared, tests executed and tests passed.

Do not claim that a runtime or model has been successfully tested unless an actual successful inference result exists.

## 27. Documentation and Progress Management

Maintain clear technical documentation throughout development.

Create appropriate documents under the existing documentation structure, following project rules.

Include:

1. BOL_AI_ARCHITECTURE_AUDIT.md
2. BOL_AI_MODEL_INVENTORY.md
3. BOL_AI_RUNTIME_COMPATIBILITY_MATRIX.md
4. BOL_AI_IMPLEMENTATION_PLAN.md
5. BOL_AI_DEVELOPMENT_STATUS.md
6. BOL_AI_MODEL_INTEGRATION_GUIDE.md
7. BOL_AI_THIRD_PARTY_LICENCES.md

The implementation status document must distinguish:

- Completed
- In progress
- Pending
- Blocked
- Requires approval
- Requires testing

Document technical decisions, modified files, dependencies, known limitations and unresolved issues.

Keep documentation consistent with the actual implementation.

Use professional UK English.

## 28. Strict Engineering Constraints

- Do not rush.
- Do not rewrite working architecture unnecessarily.
- Do not introduce unnecessary language migrations.
- Do not duplicate existing model files.
- Do not delete models.
- Do not modify files belonging to other projects.
- Do not overwrite user-created instructions.
- Do not install unnecessary system-wide dependencies.
- Do not add cloud services without approval.
- Do not introduce unverified runtime compatibility.
- Do not claim support for every ONNX or GGUF architecture merely because its format is recognised.
- Do not expose secrets.
- Do not perform destructive operations.
- Do not modify unrelated application components.
- Do not publish or push changes without approval.
- Do not launch or fully compile the application until explicitly authorised.
- Do not fabricate benchmark or test results.

If a model requires additional technical research or a new adapter, clearly identify the requirement.

Where an operation is blocked by a project rule or missing approval, continue other safe and authorised work where possible.

## 29. Final Deliverable

The intended deliverable is a properly engineered, independently branded BOL AI application featuring:

- Existing global voice typing functionality.
- BOL AI branding and supplied icons.
- Independent application identity.
- Universal local model discovery.
- Configurable model library directories.
- Dynamic model registration.
- Multiple inference runtimes.
- Runtime-based model filtering.
- Persistent model and runtime registries.
- Offline Urdu transcription.
- Existing Whisper support.
- Compatible local LLM, translation, TTS and OCR workflows.
- Extensible runtime adapters.
- Safe custom runtime registration.
- CPU-conscious resource management.
- Comprehensive technical documentation.
- A clear and reproducible build process.

Begin by reading the project rules and studying the actual source code.

Then proceed with the architecture assessment and authorised implementation phases.

Do not simply return a theoretical report and stop. This task authorises the necessary source code changes within the repository, subject to the project rules and explicitly stated approval boundaries.

The objective is to build a maintainable foundation for BOL AI that supports today's verified local models and can accommodate future compatible models and inference runtimes without repeatedly redesigning the application.
