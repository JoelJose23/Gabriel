# Gabriel — Local AI Studio & Multimodal Inference Engine

**Run LLM chat, image diffusion, and speech synthesis concurrently on consumer GPUs (including 8 GB VRAM cards) without CUDA OOM crashes or Python runtime bloat.**

Gabriel is a native, local-first **AI desktop application** and **OpenAI-compatible inference engine** written in pure Rust. It pairs a **React + Tauri v2** frontend (*"Aurora Glass"* UI) with a bare-metal **Axum + Hugging Face Candle + Sherpa-ONNX** core governed by a hardware-aware VRAM pager and memory-bandwidth scheduler.

It runs both as a desktop studio and as a headless local server exposing standard OpenAI REST endpoints (`/v1/chat/completions`, `/v1/images/generations`, `/v1/audio/speech`), alongside a full management, telemetry, and local workspace storage API (`/v1/models/*`, `/v1/telemetry`, `/v1/config`, `/v1/storage/*`, `/v1/system/*`).

<!--
  Tip before posting to r/rust or r/LocalLLaMA:
  Drop 2-3 screenshots or a short screen recording here showing:
  1. Chat + Live Telemetry (VRAM/GPU/Bandwidth)
  2. Image Studio (single-image stage + history switcher + editable folder path)
  3. Voice Studio (waveform + persistent WAV history)
-->

---

## Why Gabriel?

Most local AI tools either wrap `llama.cpp` for text only, or rely on heavy Python stacks that crash with `CUDA out of memory` the moment you run chat and image diffusion side by side. Gabriel focuses on **predictable systems engineering** for constrained consumer hardware:

* **Zero-Python Multimodal Core:** Candle (GGUF LLMs + LCM diffusion) and Sherpa-ONNX (Piper / VITS / Kokoro TTS) behind a single Rust binary.
* **Structural OOM Prevention:** A real-time NVML/Metal `MemoryPager` enforces VRAM watermarks, reconciles measured CUDA allocation deltas, and transparently offloads idle models to system RAM via LRU eviction.
* **RAII Active-Job Pinning (`JobGuard`):** Models serving in-flight streams or diffusion runs are pinned and skipped by eviction sweeps, with execute-time revalidation to close concurrency races.
* **Memory-Bandwidth Governor:** An exponential moving average (EMA) of NVML memory-controller utilization inserts proportional step pauses (up to 250 ms) into background diffusion when the bus runs hot — interactive chat token streams are strictly preemptive and never throttled.
* **Editable 3-Folder Local Workspace:** Chat sessions (`llm_blobs`), generated PNGs (`images`), and synthesized WAVs (`tts`) persist directly to user-visible, hot-editable local directories with `.meta.json` sidecars — no opaque databases or volatile `localStorage`.
* **Deterministic, GPU-Free Test Suite:** Trait-abstracted backends with deterministic stubs power dedicated functionality, 32-way SSE stress, failure-injection, bandwidth-sharing, and security test suites.

---

## 🎨 Studio UI ("Aurora Glass")

Built with React, TypeScript, Tailwind CSS, and Tauri v2:

* **Soft Matte Glass & Dual Themes:** Translucent surfaces (`blur-40px`, `saturate-150%`), subtle ambient aurora gradients, **DM Sans** typography, and full Light/Dark mode support.
* **Direct Engine Wiring:** Every page (**Home, Chat, Image, Voice, Models, Settings, System**) talks directly to the Axum engine via a typed HTTP client (`src/api/`), so the UI runs identically in the Tauri webview and a plain browser (with CORS restricted to known frontend origins).
* **Inline Workspace Path Bar (`StoragePathBar`):** View and edit the active disk folder for Chats, Images, and TTS directly from each tab's header, with immediate reload and full CRUD (list, serve, create, delete).
* **Focused Media UX:** The Image tab uses a clean single-image stage with a sidebar history switcher; the Voice tab pairs a bar-wave visualizer with persistent WAV playback across restarts.

### Global Keyboard Shortcuts

| Shortcut | Action | Scope |
| --- | --- | --- |
| `Ctrl + K` | Open Command Palette / Global Search | Global |
| `Ctrl + N` | New Chat Session | Global |
| `Ctrl + T` | Toggle Light / Dark Theme | Global |
| `Ctrl + ,` | Open Settings & Engine Governor | Global |
| `Ctrl + Enter` | Send Prompt | Chat |
| `Ctrl + .` | Stop / Abort Generation | Chat |

---

## ✨ System Capabilities

| Capability | Detail |
| --- | --- |
| **LLM Chat Streaming** | `POST /v1/chat/completions` with SSE token streaming or buffered JSON. Interactive priority (`-1`) strictly preempts background tasks. Default real model: `Qwen2.5-3B-Instruct` Q4_K_M via Candle (~1.9 GB). |
| **Image Generation** | `POST /v1/images/generations` with task-queued PNG output and automatic disk persistence. Default real model: `DreamShaper-8-LCM` (4-step default, tiled GPU VAE, swappable LCM / DDIM / Euler-Ancestral schedulers). |
| **Speech Synthesis** | `POST /v1/audio/speech` outputting WAV audio with voice mapping (`alloy`→0, `nova`→1, `onyx`→2, `shimmer`→3, plus Kokoro `af_`/`am_`/`bf_` presets) and speed control. Real model: Sherpa-ONNX (Piper / VITS / Kokoro ONNX). |
| **Persistent Workspace** | `GET`/`PUT /v1/storage/paths` and `/v1/storage/{llm,images,tts}` manage three user-editable directories (`llm_blobs`, `images`, `tts`) with automatic `.meta.json` sidecars and static file serving. |
| **Model Registry & Pager** | `GET /v1/models` tracks active residency and VRAM ledgers. Automatically demotes idle models GPU ➔ System RAM when usage crosses watermarks. |
| **Bandwidth Governor** | Smooths NVML memory-controller utilization and yields background diffusion steps under bus contention while keeping interactive chat unthrottled. |
| **Priority Scheduler** | Two-lane biased channel select (`tokio::select! biased`) where interactive jobs (`-1`) strictly preempt background jobs (`0`). |
| **Slot Pool & Pins** | Count-based `max_loaded_models` cap with deterministic LRU eviction and `JobGuard` RAII pinning. |
| **Live Telemetry & Events** | Real-time CPU, GPU (temperature, power draw, driver version), RAM, and VRAM snapshots via NVML/Metal/sysinfo (`GET /v1/telemetry` & Tauri IPC), plus a 500-entry ring buffer (`GET /v1/system/events?after=<seq>`). |
| **Hot-Applicable Config** | `GET`/`PUT /v1/config` validates, hot-applies, and persists governor settings to `~/.config/gabriel/config.json`, reporting construction-time fields in `restart_required`. |

---

## 🛡️ Hardware Hardening & Core Guarantees

Before any inference job touches the GPU, the `MemoryPager` runs admission control:

1. **Real-Time Utilization:** Queries NVML (Linux/Windows) or Metal (macOS) for current VRAM usage.
2. **Admission Control:** Rejects requests if projected footprint crosses `vram_high_watermark` (default **85%**) with a typed `VramExhausted` error instead of allowing CUDA OOM kills.
3. **Transparent Offloading:** Evicts least-recently-used (LRU) idle models to system RAM under pressure and restores them on demand.
4. **No Double-Counting:** `load_model` reconciles measured CUDA allocation deltas (`admit(measured - spec)`) rather than stacking redundant budget charges.
5. **Graceful Degradation:** Bypasses budget checks if GPU VRAM is untracked (0 bytes reported), allowing CPU/stub execution to continue cleanly.

---

## 🏗️ Architecture

```text
React UI (Tauri v2 WebView / Aurora Glass)
        │  HTTP (src/api/) & invoke()         ▲ telemetry & events
        ▼                                     │
┌────────────────────────── src-tauri ────────┴─────────────────────────┐
│  ipc/commands.rs          load_model / unload_model / offload_model   │
│                           get_telemetry / list_loaded_models          │
│                                      │                                │
│                               core/engine.rs  ◄── EngineState (Arc)   │
│                     ┌────────────────┼────────────────┐               │
│          core/scheduler.rs     core/pager.rs    core/storage.rs       │
│          two-lane biased      VRAM budget +     3-folder workspace    │
│          priority queue       LRU + JobGuard    (llm / images / tts)  │
│                     └────────────────┬────────────────┘               │
│                    inference/ (TextBackend · ImageBackend ·           │
│                               SpeechBackend traits → factory)         │
│                     real: Candle LLM · DreamShaper-8-LCM · Sherpa TTS │
│                     stub backends when GPU/TTS features are off       │
│                                      │                                │
│  api/  axum @ 127.0.0.1:8080 ────────┘                                │
│  /v1/chat/completions (SSE)  /v1/images/generations  /v1/audio/speech │
│  /v1/models/{,in_use,load,offload,unload}            /v1/telemetry    │
│  /v1/storage/{paths,llm,images,tts}                  /v1/config       │
│  /v1/system/{processes,events}                       /health          │
└───────────────────────────────────────────────────────────────────────┘
```

### Module Map

```text
src-tauri/src/
├── lib.rs               Tauri builder wiring: state init, server spawn, IPC registration
├── error.rs             GabrielError — unified typed error mapping for IPC and HTTP
├── types/
│   ├── openai.rs        OpenAI-compatible request/response DTOs
│   ├── ipc.rs           ModelSpec, ModelStatus, Residency, TelemetrySnapshot
│   └── jobs.rs          Job envelope, Priority, ChatEvent, GenParams
├── core/
│   ├── engine.rs        EngineState: orchestration, admission, execution (+JobGuard)
│   ├── scheduler.rs     Two-lane mpsc queues + biased dispatcher
│   ├── pager.rs         MemoryPager: admit(), maintenance pass, VRAM ledger
│   ├── bandwidth.rs     BandwidthGovernor: EMA of NVML memory-controller utilization
│   ├── storage.rs       Persistent workspace manager (llm_blobs, images, tts + sidecars)
│   ├── events.rs        EventLog: 500-entry ring buffer of engine lifecycle events
│   └── registry.rs      Model residency table with LRU tracking + active_jobs pins
├── inference/
│   ├── mod.rs           Backend traits + BackendFactory
│   ├── hub.rs           HuggingFace pull helpers + GPU memory tracking
│   ├── image/           DreamShaper backend, tiled GPU VAE decode, swappable schedulers
│   ├── candle_backend.rs Candle Qwen2.5-3B GGUF text backend (CUDA)
│   ├── tts_sherpa.rs    SherpaSpeechBackend (sherpa-onnx VITS/Kokoro ONNX, WAV)
│   └── stub.rs          Deterministic stub engines for GPU-free tests/dev
├── api/
│   ├── router.rs        Axum routing table + CORS layer (frontend origins only)
│   └── routes/          chat.rs · images.rs · speech.rs · storage.rs · models_list.rs
│                        models_manage.rs · config.rs · telemetry.rs · system.rs · health.rs
├── telemetry/
│   ├── gpu.rs           NVML / Metal / fallback monitors (temp, power, driver)
│   └── sys.rs           sysinfo-based RAM/CPU sampler
└── ipc/commands.rs      #[tauri::command] handlers

src/
├── api/                 Typed HTTP client (client.ts, storage.ts, endpoint wrappers)
├── types/               api.ts · telemetry.ts — shared request/response types
├── hooks/               useTelemetry · useTheme · useGlobalShortcuts
├── pages/               Chat · Home · Image · Models · Settings · System · Voice
└── components/shared/   Aurora Glass primitives (StoragePathBar, ModelBadge, Select, …)
```

---

## 📦 Default Real Weights

| Modality | Model ID | Source | Notes |
| --- | --- | --- | --- |
| **LLM** | `qwen2.5-3b-instruct` | `Qwen/Qwen2.5-3B-Instruct-GGUF` | Candle GGUF on CUDA, measured VRAM delta |
| **Image** | `dreamshaper-8` | `Lykon/dreamshaper-8-lcm` | SD 1.5 layout, FP16 UNet on GPU, tiled VAE, 4-step LCM |
| **Speech** | `sherpa-tts` | `~/.local/share/gabriel/models/tts` | Piper / VITS / Kokoro ONNX via `sherpa-onnx`, WAV output |

---

## 📡 API Reference

```bash
# Chat (SSE Streaming)
curl -N http://127.0.0.1:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model":"qwen2.5-3b-instruct","messages":[{"role":"user","content":"Hello!"}],"stream":true}'

# Image Generation (persists PNG + .meta.json to image_dir)
curl http://127.0.0.1:8080/v1/images/generations \
  -H 'Content-Type: application/json' \
  -d '{"model":"dreamshaper-8","prompt":"A futuristic obsidian city under an aurora","size":"512x512"}'

# Speech Synthesis (persists WAV + .meta.json to tts_dir)
curl http://127.0.0.1:8080/v1/audio/speech \
  -H 'Content-Type: application/json' \
  -d '{"model":"sherpa-tts","input":"Gabriel online","voice":"af_sarah","speed":1.0}' -o out.wav

# Local Workspace Storage (paths & artifact CRUD)
curl http://127.0.0.1:8080/v1/storage/paths
curl -X PUT http://127.0.0.1:8080/v1/storage/paths \
  -H 'Content-Type: application/json' \
  -d '{"image_dir":"/path/to/my/images"}'
curl http://127.0.0.1:8080/v1/storage/llm
curl http://127.0.0.1:8080/v1/storage/images
curl http://127.0.0.1:8080/v1/storage/tts

# Model Lifecycle & Telemetry
curl http://127.0.0.1:8080/v1/models
curl http://127.0.0.1:8080/v1/models/in_use
curl http://127.0.0.1:8080/v1/telemetry
curl -X POST http://127.0.0.1:8080/v1/models/load \
  -H 'Content-Type: application/json' \
  -d '{"model_id":"qwen2.5-3b-instruct","model_type":"text"}'
curl -X POST http://127.0.0.1:8080/v1/models/offload \
  -H 'Content-Type: application/json' -d '{"model_id":"qwen2.5-3b-instruct"}'
curl -X POST http://127.0.0.1:8080/v1/models/unload \
  -H 'Content-Type: application/json' -d '{"model_id":"qwen2.5-3b-instruct"}'

# Governor Config (validated, hot-applied, persisted to disk)
curl http://127.0.0.1:8080/v1/config
curl -X PUT http://127.0.0.1:8080/v1/config \
  -H 'Content-Type: application/json' \
  -d '{"vram_high_watermark":0.85,"max_loaded_models":4}'

# System Processes & Incremental Event Tail
curl http://127.0.0.1:8080/v1/system/processes
curl 'http://127.0.0.1:8080/v1/system/events?after=0'
```

---

## ⚙️ Configuration

Config is loaded from `~/.config/gabriel/config.json` on startup and persisted automatically on every accepted `PUT /v1/config` or `PUT /v1/storage/paths` update:

```rust
EngineConfig {
    host: "127.0.0.1".into(),
    port: 8080,
    vram_high_watermark: 0.85,       // Refuse/offload above 85% VRAM
    vram_low_watermark: 0.70,        // Target usage during eviction
    idle_offload_after: 120 s,       // Idle timeout before LRU offload
    pager_poll_interval: 2 s,
    queue_capacity: 256,             // Capacity per scheduler lane
    max_concurrent_image_jobs: 4,
    auto_load_on_request: false,
    bandwidth_ceiling_percent: 80.0, // Bus utilization threshold for yield backoff
    max_bandwidth_yield: 250 ms,     // Max sleep per denoising step
    max_loaded_models: 4,            // Residency cap
    llm_dir: "~/.local/share/gabriel/workspace/llm_blobs",
    image_dir: "~/.local/share/gabriel/workspace/images",
    tts_dir: "~/.local/share/gabriel/workspace/tts",
}
```

Governor knobs and workspace paths hot-apply immediately; construction-time fields (`host`, `port`, `queue_capacity`, `pager_poll_interval`, `max_concurrent_image_jobs`) are returned in `restart_required`.

---

## 🚀 Building & Running

### Prerequisites

* **Bun** (v1.1+) & **Node.js** (v18+)
* **Rust 1.85+** (`rustup update stable`)
* **Tauri v2 System Dependencies:**
  * *Linux:* `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  * *macOS:* Xcode Command Line Tools
  * *Windows:* WebView2 + MSVC Build Tools
* **Optional (GPU Acceleration):** NVIDIA CUDA Toolkit (for `candle-cuda`)
* **Optional (Local Speech):** A Sherpa-ONNX TTS model folder (Piper / VITS / Kokoro ONNX) under `~/.local/share/gabriel/models/tts`

### Feature Flags

| Feature | Default | Purpose |
| --- | --- | --- |
| `nvml` | Yes | NVML-backed VRAM/GPU telemetry (Linux, Windows) |
| `metal` | No | Metal-backed telemetry (macOS) |
| `candle-cuda` | Yes | Candle/CUDA backend for Qwen LLM & DreamShaper diffusion |
| `tts-sherpa` | Yes | Sherpa-ONNX speech backend (Piper / VITS / Kokoro ONNX) |

### Development Commands

```bash
# Install frontend dependencies
bun install

# Launch full desktop studio (React + Tauri v2)
bun run tauri dev

# Frontend-only dev server (Vite @ http://localhost:5173)
bun run dev

# Fast Rust check & clippy (zero-warning policy)
cargo check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets

# Run standalone server with deterministic stubs (no GPU required)
cargo run --manifest-path src-tauri/Cargo.toml --example smoke_server

# Run full test suite (stubs, zero GPU required)
cargo test --manifest-path src-tauri/Cargo.toml

# Production release build
cargo build --manifest-path src-tauri/Cargo.toml --release
```

Set `VITE_GABRIEL_API` if pointing the frontend at a non-default engine address (defaults to `http://127.0.0.1:8080`).

---

## 🧪 Testing Suite

| Suite | File | Coverage |
| --- | --- | --- |
| **Functionality** | `tests/api_test.rs` | SSE streaming, buffered chat, PNG & WAV output, model lifecycle, config round-trip + validation, telemetry, event tail, CORS |
| **Stress** | `tests/stress_test.rs` | 32-way SSE token streams, mixed loads, 50 load/unload cycles, priority timing |
| **Failure Management** | `tests/failure_test.rs` | Client disconnects, unloads during active streams, OOM rejections & recovery, backpressure |
| **Bandwidth & Sharing** | `tests/bandwidth_test.rs` | EMA math, diffusion step pauses under pressure, chat stream immunity, slot pool rejections |
| **Security** | `tests/security_test.rs` | Malformed JSON, >2 MB body caps, input length limits, parameter clamping |

---

## 🤝 Contributing

Pull requests are welcome. To keep the engine predictable:

1. **Zero-warning policy:** `cargo clippy --all-targets` must pass cleanly.
2. **No locks across `.await`:** Drop `parking_lot` guards before any suspension point.
3. **Test-first additions:** New features and bug fixes require a corresponding test.
4. **Typed errors:** Extend `GabrielError` in `error.rs` instead of stringifying errors.
