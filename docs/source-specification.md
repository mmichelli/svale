# Project Specification: Municipal Council Broadcast & Transcription Suite

The owner's specification, as pasted on 2026-12-25. Kept as it was given; only the
formatting is tidied. The design that follows from it, and where the design departs from
it, is in `docs/superpowers/specs/2026-12-25-svale-design.md`.

## 1. Executive Summary & System Overview

Build a two-part, 100% pure-Rust media, automation, and broadcasting platform tailored for
city council (kommunestyre) meetings:

1. **edge-agent (Local Chamber Native Desktop App):** A low-CPU, zero-wrapper native Rust
   desktop application running on the council chamber PC. It captures
   multi-camera/capture-card video and chamber mixer audio, dynamically composites branded
   logos/screens, tracks active council microphones to steer PTZ cameras, normalizes audio
   in real time, runs local Whisper Speech-to-Text (STT), writes a fail-safe local video
   backup, and streams video + synchronized captions to the central relay server.
2. **relay-server (Central Relay, API & AI Management Backend):** A central Rust server
   that accepts outbound WebSocket control tunnels and encrypted SRT media streams from
   registered edge-agent nodes. It fans out stable Low-Latency HLS (LL-HLS) streams with
   embedded WebVTT captions for public viewers, exposes external REST/Webhook APIs for
   municipal CMS/agenda integrations, runs post-meeting AI chaptering/summarization, and
   archives finalized video + transcript bundles to S3-compatible object storage.

## 2. Repository Structure (Cargo Workspace)

Organize the codebase as a single Cargo workspace to share data models, protocol messages,
and validation logic across edge and server binaries.

(The diagram of the workspace did not survive the paste.)

## 3. Core Functional Requirements

### 3.1 Malleable "Show Profile" System (shared-protocol)

Every municipality must be able to customize branding, hardware mappings, and pause rules
via a hot-reloadable configuration directory (`profile.toml` + assets) without recompiling
code:

- **Visual Assets:** Corner watermark logo (PNG, configurable X/Y offset and opacity),
  custom SVG lower-third banner (`lower_third.svg` with `{{SPEAKER_NAME}}` and
  `{{PARTY_OR_TITLE}}` placeholders), and custom full-screen slates (`recess.png`,
  `closed_session.png`, `intro.mp4`).
- **Hardware Mapping Table:** Maps `mic_id` (from chamber audio DSP) →
  `{ speaker_name, title_or_party, ptz_camera_id, ptz_preset_id, gain_offset_db }`.
- **Configurable Pause & Camera Rules:**
  - `natural_pause_timeout_ms` (default: 2000 ms): Endpointing silence duration before
    finalizing a Whisper sentence.
  - `long_pause_marker_threshold_ms` (default: 10000 ms): Inserts an explicit `[Pause Xs]`
    marker into the transcript log.
  - `wide_shot_fallback_ms` (default: 8000 ms): Automatically recalls the wide-angle PTZ
    preset when all mics are silent.

### 3.2 edge-agent (Local Chamber Native Desktop App)

#### A. Pure-Rust Native UI (iced + wgpu)

- **Zero Web Wrappers:** Built strictly with iced (using its wgpu GPU backend) for
  zero-jitter, low-CPU rendering.
- **Zero-Copy Video Preview:** Pull frames from a `leaky=downstream max-size-buffers=2`
  GStreamer preview branch and upload directly to a `wgpu::Texture` shader widget so UI
  rendering never stalls encoding or streaming.
- **Unified Local + Server Management Views:**
  1. **Live Clerk Console:** Live video monitor with overlaid active speaker banner, dual
     audio VU meters (raw input vs. normalized STT feed), PTZ preset status, live scrolling
     transcript with agenda chapter-stamping buttons, and large tactile state buttons
     (Active, Recess / Pause, Closed Session).
  2. **Malleable Profile Editor:** Drag-and-drop logos/slates, edit speaker-to-mic-to-PTZ
     mappings, and tune per-seat gain offsets.
  3. **Remote Server Admin Tab:** Displays live connection health to relay-server, LL-HLS
     viewer status, S3 upload queue, and triggers post-meeting AI processing.

#### B. GStreamer Media & Audio Normalization Pipeline (gstreamer-rs)

Construct a dynamic GStreamer graph isolated on native GStreamer threads:

- **Video Branch:** [Video Capture Source] + [Recess/Closed Slate Sources] →
  `input-selector` → `gdkpixbufoverlay` (municipality logo) → `rsvgoverlay` (dynamic
  lower-third SVG) → Hardware H.264 Encoder (`nvh264enc` / `vtenc_h264` / `vaapih264enc`,
  fallback `x264enc tune=zerolatency`, 2s keyframe interval) → `tee`:
  - **Branch 1 (Upstream Relay):** Muxed via `mpegtsmux` → `srtsink` (encrypted SRT caller
    to relay-server).
  - **Branch 2 (Fail-safe Local Storage):** Muxed via `matroskamux` (.mkv) or fragmented
    `mp4mux` (`fragment-duration=1000`) to local disk so power/network loss never corrupts
    the file.
  - **Branch 3 (UI Preview):** Scaled to 960x540 → `queue leaky=downstream` → `appsink` →
    `wgpu::Texture`.
- **Audio Normalization & Dual-Processing Branch:** [Chamber Mixer Input] → `volume`
  (applies per-mic learned gain offset on MIC_ON events) → `tee`:
  - **Broadcast Audio Path:** High-pass filter (80 Hz) → `audiodynamic` (broadcast
    compressor/limiter targeting -16 LUFS) → `avenc_aac` → muxed into SRT and local .mkv.
  - **Whisper STT Conditioning Path:** Bandpass filter (80 Hz – 7500 Hz via
    `audiocheblimit`) → `webrtcdsp` (noise-suppression=true, gain-control=true, adaptive
    digital AGC) → `audiodynamic` (hard limiter) →
    `audioconvert ! audioresample ! audio/x-raw,format=S16LE,rate=16000,channels=1` →
    lock-free ring buffer (`ringbuf`) → Whisper inference thread.

#### C. Local Transcription Engine (whisper-rs + silero-rs)

- **Dedicated Inference Thread:** Runs whisper-rs (whisper.cpp with CUDA/Metal/Vulkan
  acceleration) completely off the UI and GStreamer threads.
- **Model Support:** Configurable GGML model path supporting NB-Whisper (Norwegian Bokmål
  `no` / Nynorsk `nn`) and Whisper Large-v3-Turbo.
- **Context Prompting:** Injects current meeting agenda titles and the council speaker
  roster into Whisper's `initial_prompt` for accurate proper-noun recognition.
- **VAD-Driven Chunking & Pause Handling:** Uses local Voice Activity Detection
  (silero-rs / webrtc-vad) to gate silence (preventing hallucinated text during pauses),
  emit interim text every ~1.5s during speech, finalize segments on endpoint pauses, and
  tag every segment with exact GStreamer `pts_ms` and the active `speaker_name` from the
  mic controller.

#### D. Hardware Integration & Pause State Machine

- **Pluggable Traits:** `trait MicController` (TCP/UDP listener for Shure MXC, Bosch
  DICENTIS, Biamp Tesira, plus mock/manual UI fallback) and `trait CameraController`
  (VISCA-over-IP UDP/TCP preset recall).
- **Meeting State Machine:**
  - **Active:** Live camera/PTZ tracking active, audio unmuted, local Whisper running,
    streaming to relay-server.
  - **Recess:** Switches GStreamer `input-selector` to `recess.png`, mutes audio branch
    (`volume mute=true`), suspends Whisper inference, parks PTZ camera, sends
    `MeetingState::Recess` + `pts_ms` over WSS to relay-server.
  - **ClosedSession:** Sends EOS to close the open-session .mkv file cleanly, stops
    SRT/Whisper transmission, switches UI/stream to `closed_session.png`, and starts a new
    file segment upon resuming Active.

### 3.3 relay-server (Central Relay, API & AI Backend)

(Numbered "3." in the paste.)

#### A. Outbound Agent Tunnel & External API (axum + tokio-tungstenite)

- **Firewall-Friendly Registration:** edge-agent initiates an authenticated outbound
  `wss://` connection to `/v1/agent/connect`. relay-server maintains a live registry of
  active municipal nodes.
- **Bidirectional Command Relay:** External municipal systems (or the edge-agent Admin
  tab) call REST endpoints on relay-server (`POST /v1/meetings/{id}/state`,
  `POST /v1/meetings/{id}/agenda`, `POST /v1/meetings/{id}/camera/preset`), which
  relay-server routes down the target node's WebSocket tunnel.
- **Outbound Webhooks:** Emits signed JSON webhooks (`meeting.started`, `meeting.paused`,
  `meeting.resumed`, `transcript.segment`, `meeting.archived`) to registered external
  CMS/archive endpoints.

#### B. Near Real-Time Media Relay (SRT → LL-HLS)

- **SRT Ingest:** Receives the single encrypted SRT stream from edge-agent.
- **Synchronized LL-HLS Packaging:** Packages incoming H.264/AAC into Low-Latency HLS
  (2-second segments, target latency 3–6 seconds) for high stability on viewer devices.
- **Caption Alignment:** Aligns incoming timestamped `TranscriptSegment` messages
  (`pts_ms`) from edge-agent with the HLS timeline to generate synchronized WebVTT subtitle
  playlists (`[RECESS]` cues inserted automatically during recesses).

#### C. Post-Meeting AI Management & S3 Archival

When a meeting ends (`MeetingState::Ended`):

1. **Master Assembly:** Finalizes the master .mp4 video and .vtt/.srt subtitle tracks.
2. **AI Post-Processing Pipeline (Configurable LLM Client):**
   - **Auto-Chaptering:** Aligns the timestamped transcript against the meeting's agenda
     items to produce clickable video chapters.
   - **Structured Minutes & Summaries:** Generates neutral per-agenda-item summaries,
     extracted proposals, and vote outcomes (with a configurable `require_clerk_approval`
     flag before external webhook publication).
