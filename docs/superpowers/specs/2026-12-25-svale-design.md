# Svale: a tool for showing, captioning and keeping meetings

**Date:** 2026-12-25
**Status:** Go-ahead given by the owner on 2026-12-25 ("no approval needed, work until the website and apps are ready"). The open questions were not answered; the assumptions written beside them are what is built, except question 3 (below).

Lines marked **(call)** are choices made while writing this up, not things the owner said.
They are listed again at the end so they can be checked in one place.

## Intent

Svale is a tool. Those who hold the meeting are the ones who broadcast it; Svale is never
described as a broadcaster, municipal or otherwise.

A city council (kommunestyre) meeting is filmed, captioned, broadcast and archived by one
program on the chamber PC and one server, with the clerk in charge and nothing else to
operate. Svale is the third sister app after Elg and Ekorn and is built the way they are.
Its server replaces `video_transcription_server` (the service behind `api.swiftner.com`).

The source is the owner's "Municipal Council Broadcast & Transcription Suite" specification
(pasted 2026-12-25, kept in `docs/source-specification.md`). It gives the field names,
elements and endpoints this document does not repeat. Where this document and that specification differ, the difference is
named under "Where this departs from the specification".

## Who it is for

- **The clerk** in the chamber: starts the meeting, marks recess and closed session, stamps
  agenda items, corrects a speaker name. Not a video operator.
- **The public**: watches live with captions a few seconds behind, and later finds an
  agenda item in the archive.
- **The municipality's systems** (CMS, agenda and archive systems): drive and follow a
  meeting through an API and webhooks.
- **Whoever sets a chamber up**: maps microphones to seats and cameras, and brands the
  stream, without a rebuild.

## Goals

1. One chamber program captures cameras and the mixer, puts the logo, lower third and
   slates on the picture, follows the open microphone with PTZ presets, evens out the
   sound, transcribes on the PC, records a file that survives a power cut, and sends video
   and captions to the server.
2. One server takes the chambers' outbound connections and streams, gives viewers
   low-latency HLS with WebVTT captions, offers the REST and webhook API, and after the
   meeting makes the master file, chapters, summaries and the archive in S3-compatible
   storage.
3. Each municipality's branding, seat map and pause rules live in a folder
   (`profile.toml` and its pictures) that is read again when it changes.
4. The promises below are written as a formal specification and real runs are checked
   against it, as in Elg.

5. In the owner's words (2026-12-25): a robust system "that can just be left for years",
   "easy to setup using an AI", that "can handle thousands of watchers" and is secure.
   What that asks of the design:
   - **Left for years**: every program starts again by itself after a crash or a reboot,
     clears old files before the disk fills, says plainly when something needs a person,
     and never needs a manual step to keep going.
   - **Set up with an AI**: one check that finds what is missing and says what to do about
     it, the same answers for a person and for an assistant, and `svale-mcp` moved from
     last to beside the first window. An assistant may never put a room on air.
   - **Thousands of watchers**: what viewers fetch is plain files with cache headers, so
     one server or any CDN can hand them out, measured with a load test before it is
     claimed.
   - **Secure**: each part is reviewed for it before it is called done.

### Also wanted

- **Correcting captions is a main job.** A recording left online needs captions within 14
  days with the speaker marked, and the regulator says automatic ones are not good enough
  alone. The server gets a page to correct and approve them, which shows the days left.
- **Is it on air?** An on-air sign for a second screen, large and readable across the room,
  and a question to the clerk when a meeting on air has been silent for ten minutes. If
  nobody answers in five more, the room goes to recess.
- **One case, not five hours**: each agenda item has its own link; the archive is searched
  by words, speaker and item.
- **How long recordings are kept** is a setting per council body, with no default chosen
  for the municipality. A passage can be taken out of video, captions and search at once.
  Everything can be exported.
- **Votes**: drafts from a language model always need a person's yes before they are
  published, whatever `require_clerk_approval` says, and are marked as machine-written.

## Non-goals (of this design)

- Editing video, switching by hand between many cameras like a vision mixer, or graphics
  beyond logo, lower third and slates.
- Speaker recognition by voice. Who speaks comes from the microphone system or the clerk.
- Accounts for the public, comments, or anything social.
- The old server's jobs that are not live council meetings: transcribing uploaded and
  linked files, translation, Stripe billing, the Studio frontend. See "Open questions".

## Anti-goals: what would make it a failure even if it works

1. **Anything from a closed session leaves the room.** No picture, sound or text from a
   closed session is sent, written into the public recording, or handed to the speech
   engine.
2. **A lost network or a crash costs the recording.** The local file must be playable up
   to the last second before a power cut, and a closed window must not stop the broadcast.
3. **Text nobody said.** Silence, recess and noise must not turn into captions.
4. **Minutes published as fact without a person.** Summaries and vote outcomes written by
   a language model go out only as the municipality's settings allow, and are marked as
   machine-written.
5. **The broadcast depends on the server.** The chamber keeps recording and transcribing
   with no server at all, and catches up when it is back.

## Constraints

- Rust, in one Cargo workspace, `unsafe_code = "forbid"` for the whole workspace.
- Libraries written in C or C++ that process media or run models (GStreamer, the speech
  runtime) run in helper processes of their own, never inside the window or the core.
- The chamber PC only makes outbound connections. Nothing listens on it.
- Norwegian Bokmål and Nynorsk speech (NB-Whisper) first, other languages by model choice.
- No microphone system, PTZ camera or capture card is on the development machine. Those
  parts are built against stand-ins and cannot be claimed to work with real devices until
  somebody has tried one.
- Development machine: Linux, cargo 1.100.1, GStreamer 1.28.9, GTK 4.24, libadwaita 1.10,
  an NVIDIA card (`nvh264enc` present). Missing today and needed: the SRT, rsvg, webrtcdsp
  and x264 GStreamer plugins and the Rust plugin set (`gst-plugins-rs`, for HLS/CMAF,
  loudness and the GTK 4 sink). Installing them is the first step of the media work.

## Approaches

Two decisions were put to the owner.

**How the chamber program is built**

1. *The specification as written*: one iced/wgpu program with GStreamer and Whisper inside
   it. Fastest to a first picture. A crash in the speech runtime takes the broadcast with
   it, and it ignores how the sister apps are built.
2. *Sister structure with one iced window* for all three systems. One user interface to
   write, the live preview solved once.
3. *The full sister pattern*: a core with no user interface, and a native window for each
   system over it (GTK 4 on Linux, SwiftUI on Mac, WinUI 3 on Windows through a helper
   spoken to on standard input and output). The most work; the live preview is solved once
   per system.

**Picked: 3**, the full sister pattern, by the owner.

**How the server relates to `video_transcription_server`**

1. *Feed it*: the chamber program sends its stream and captions into the Python server.
2. *Replace it*: a Rust server built as specified, which takes the old one's place.
3. *Standalone*: nothing to do with the old server.

**Picked: 2, replace**, by the owner ("replace, it's all"), after first answering 3.

## The design

### Parts

| Crate | Program | What it is |
|---|---|---|
| `crates/core` | (library `svale-core`) | Everything that can be tested without a window, a camera or a network: the profile, the meeting and its states, the pause rules, the transcript, captions, the messages between chamber and server, and the station that starts and watches the helpers. No GStreamer, no model runtime, no user interface. |
| `crates/media` | `svale-media` | The GStreamer graph, as a helper process. Told what to do and reports what happened, one JSON object per line on standard input and output. |
| `crates/engine` | `svale-engine` | Speech to text, as a helper process. Starts from Elg's `crates/engine`. |
| `crates/engine-demo` | `svale-engine-demo` | A scripted stand-in for the engine, for tests and for running without a model. |
| `crates/devices` | (library `svale-devices`) | Microphone systems and cameras behind two traits, with a stand-in for each. |
| `crates/gtk` | `svale` | The Linux window (GTK 4, libadwaita). A thin layer over the core. |
| `crates/service` | `svale-service` | The core as a helper process for the Mac and Windows windows. |
| `apps/mac`, `apps/windows` | Svale.app, Svale.exe | SwiftUI and WinUI 3 windows over `svale-service`. |
| `crates/relay` | `svale-relay` | The server. |
| `crates/mcp` | `svale-mcp` | Lets an AI assistant look after a chamber's setup, as in the sister apps. Last. |

Rule for the layers, as in Ekorn: what can be tested without a window lives in `core`, and
every window shows the same thing because it asks the same code.

### The meeting and its promises (`core`, `spec/`)

A meeting is in one of: **Idle**, **Active**, **Recess**, **ClosedSession**, **Ended**.

- **Active**: cameras follow the open microphone, sound is on, the engine listens, the
  stream goes out, the open-session file is being written.
- **Recess**: the picture is `recess.png`, sound is muted, the engine is not given sound,
  the camera is parked, the server is told with the stream time. Captions show `[RECESS]`.
- **ClosedSession**: the open-session file is closed cleanly and the SRT stream and the
  engine's sound stop: no connection from the chamber carries picture or sound. The server
  is told with the stream time, shows `closed_session.png` to viewers itself and keeps the
  viewers' timeline running. The chamber's window shows the slate too. Nothing is recorded
  on the chamber PC during a closed session (see the questions at the end). Going back to
  Active starts a new file segment and a new SRT connection. **(call)**

Who may change the state: the clerk in the window, always. Anyone else (the server's API,
an assistant) may take the room off air, into recess or to the end of the meeting, but may
never put it on air, from any state: such a request is shown to the clerk and happens only
when the clerk says yes. That includes ending a recess, when people in the room are talking
freely. A computer that lost power while on air comes back in recess and waits for the
clerk; a program that merely crashed carries on. The window says a state only when the
media helper has confirmed it. (`spec/Meeting.tla`) **(call)** The agenda and the meeting can come from the API or be typed by
the clerk.
- **Ended**: the last file is closed and the server is told. The server's after-meeting
  work starts from this.

The pause rules come from the profile: a sentence is finished after
`natural_pause_timeout_ms` of silence (2000), a `[Pause Xs]` mark goes into the transcript
after `long_pause_marker_threshold_ms` (10000), and the wide shot is recalled after
`wide_shot_fallback_ms` with every microphone closed (8000).

`spec/Meeting.tla` states the states, the steps between them and these promises as
properties: the five anti-goals above, plus "every transcript segment carries a stream time
and belongs to exactly one open-session file" and "a file segment that was begun is always
closed". A change to a rule changes the specification first. With `SVALE_TRACE` set the
core writes what the specification can see after every change, and a script asks TLC
whether the run is one the specification allows (Elg's `spec/trace.py`). **(call)**

### The profile (`core`)

A folder: `profile.toml`, `logo.png`, `lower_third.svg` (with `{{SPEAKER_NAME}}` and
`{{PARTY_OR_TITLE}}`), `recess.png`, `closed_session.png`, `intro.mp4`. The table maps a
`mic_id` to speaker name, title or party, camera, preset and gain offset in dB. The folder
is watched and read again when it changes. A profile that does not read is refused whole,
the one in use stays, and the window says what is wrong (as `look.json` behaves in the
sister apps). **(call)**

### Picture and sound (`svale-media`)

The graph the specification describes, unchanged in substance:

- Picture: capture source and slate sources into a selector, then logo, then lower third,
  then an H.264 encoder (hardware where there is one, x264 otherwise, a keyframe every two
  seconds), then three ways: muxed to MPEG-TS and sent by encrypted SRT; muxed to a file
  that survives a cut (Matroska, or fragmented MP4 with one-second fragments); and scaled
  to 960x540 for the preview through a queue that drops rather than waits.
- Sound: mixer input, per-microphone gain, then two ways. For the broadcast: high-pass at
  80 Hz, compressor and limiter toward -16 LUFS, AAC. For speech to text: band-pass
  80 to 7500 Hz, noise suppression and automatic gain, hard limiter, 16 kHz mono 16-bit.

Because the engine is another process, the speech branch leaves the media helper as raw
sound with each block's stream time, over a local pipe that the station connects to the
engine. No network port is opened for it. **(call)**

Sound comes in as one mix from the chamber's mixer, as the specification says: the gain
per seat is one gain stage, set to the offset of whichever microphone the microphone
system says is open. Each camera in the seat table is a capture source into the selector,
and the picture cuts to the camera of the open microphone when its preset has been
recalled. **(call)** What kind of sources these are is asked at the end.

Instead of `input-selector`, each camera and the mixer run in a small pipeline of their own
and a clock in Rust hands the main pipeline one picture and one piece of sound at a time:
the room's only while the meeting is on air, otherwise a slate and silence. A camera that
fails is replaced by a slate and started again without disturbing the rest, and nothing
from a closed session can wait in a buffer until the room is on air again. The recording
and the stream to the server are pipelines of their own too, so one failing leaves the
other. Speech sound and a small preview (JPEG) travel as lines on the helper's output, the
same on every system. **(call)**

With no capture device (`--demo`), test picture and a played recording stand in, so the
whole chain runs on any computer.

The preview reaches the window in whatever way is cheapest on that system, behind one
interface in the core. On Linux: a shared-memory hand-off from the media helper to a GTK 4
paintable. On Mac and Windows it is decided in those parts of the work after a short trial
(candidates: shared-memory frames, or the helper drawing into a window handle the app
gives it). **(call)**

### Speech to text (`svale-engine`)

Elg's engine already does capture-independent listening, voice detection (Silero),
NB-Whisper, and words while somebody is still speaking. Svale's engine starts from it and
changes three things: sound comes from the pipe instead of a sound card; every segment
carries the stream time of its first and last sound and the speaker the microphone system
named at that time; and the agenda titles and the roster are given to the model as a
prompt. The contract is Elg's: `heard` for each piece of speech, answered in order with
one `segment` or `nothing`; `saying` for words so far; `stop` finishes what was heard and
ends. During Recess and ClosedSession the station gives it no sound at all.

Elg's engine runs its models on sherpa-onnx, where the specification names whisper.cpp
(`whisper-rs`). The contract does not care which, so a whisper.cpp engine can take its
place later if measurements say so. **(call)**

### Microphones and cameras (`svale-devices`)

`MicController` reports microphones opening and closing by `mic_id`. `CameraController`
recalls a preset on a camera. Built now: a manual and scripted microphone controller (the
clerk picks the speaker; tests play a script), and VISCA over IP for cameras, tested
against a small VISCA stand-in in the test suite. Shure MXC, Bosch DICENTIS and Biamp
Tesira each become their own piece of work when a unit, or a recording of what one sends,
is at hand. **(call)**

### The windows (`svale` on Linux first, then Mac, then Windows)

Three views, the same in every window:

1. **Clerk console**: the picture with the speaker banner, two level meters (as it came
   in, and as the engine hears it), the camera's state, the transcript scrolling with a
   button to stamp the agenda item, and three large buttons: Active, Recess, Closed
   session.
2. **Profile**: drop in logo and slates, edit the seat table, set gain per seat.
3. **Server**: the connection, viewers, the upload queue, and starting the after-meeting
   work.

Look, type scale, floating button row, keys and `look.json` come from Elg, as Ekorn's do.
Text is Norwegian Bokmål first with English beside it, from one table of words. **(call)**

Neither closing the window nor a crash of it stops a meeting that is running. So, unlike
Elg, the Linux window does not link the station into itself: on every system the station
runs in `svale-service`, which starts the helpers and outlives the window. A window finds
a running service again over a socket only the same user can open (a Unix socket, a named
pipe on Windows). That is not a network port, and nothing on the chamber PC listens on
the network. `svale-service` therefore comes with the Linux window, in step 5. **(call)**

### The server (`svale-relay`)

- **Chambers connect out** to `wss://…/v1/agent/connect` with a key. The server keeps the
  list of those connected.
- **API**: `POST /v1/meetings/{id}/state`, `/agenda`, `/agenda/item`, `/camera/preset` are passed down the
  chamber's connection. `/agenda/item` says which item the meeting is on: `{"to": "next"}`,
  `"previous"` or a number, and `"from"` so that two who press at once move it once. An
  assistant on the chamber PC has the same command. Neither can use it in a closed session.
  Signed JSON webhooks go out for `agenda.item`, `meeting.started`,
  `meeting.paused`, `meeting.resumed`, `transcript.segment`, `meeting.archived`.
- **Stream**: one encrypted SRT stream in per meeting, low-latency HLS out (two-second
  segments in half-second parts, three to six seconds behind). The packaging runs in a helper process per live
  meeting, on GStreamer like the chamber's. **(call)** Transcript segments arrive on the
  chamber's connection with stream times and become a WebVTT playlist on the same
  timeline, with `[RECESS]` during a recess. A cue is placed at the stream time the words
  were said. Live, the cues are made from the engine's words-so-far (`saying`) so they are
  there before the viewer reaches them, and are replaced by the finished segment; the
  archive's captions are made from finished segments only. **(call)**
- **One server, many municipalities**, each with its chambers, keys and webhooks, as the
  old server has organisations. **(call)**
- **The chamber's files are the truth.** After the meeting, and whenever the network was
  away, the chamber uploads its local file segments and transcript (the upload queue in
  the Server view; an upload goes on where it stopped). The master file is made from those,
  so a dropped connection leaves a hole in the live stream but none in the archive. The
  SRT stream is only for watching live. **(call)**
- **After the meeting**: the master `.mp4` and `.vtt`/`.srt`; chapters from the transcript
  against the agenda; neutral summaries, proposals and vote outcomes per agenda item from
  a language model behind one configurable client; `require_clerk_approval` holds
  publication until the clerk has said yes, in the Server view of the window or through
  the API **(call)**; the bundle goes to S3-compatible storage.
- **Kept in** SQLite, inside the one program: nothing else to install, update or look after
  for years, and a backup is a file. The old server's meetings can be read in once. **(call)**

### Added while building

- **Before the start** the clerk sees the camera and the sound level. Only this computer does, and it
  ends with the first change of mode. In `spec/Meeting.tla`: `LookIsBeforeTheMeeting`.
- **Practice** is a meeting the server never hears of; it is thrown away at the end (`PracticeStaysHere`).
- **The agenda** is the chamber's until the meeting ends and the municipality's after that, on the server
  (`spec/Agenda.tla`: `OneStepEach`, `ClosedIsStill`, `ClerkHasTheLast`, `Agree`).
- **The setup** can be saved by the window, or by an assistant between meetings: whole, checked, and only
  over the version that was read. The one before is kept as `profile.before.toml`.
- **`svale-mcp`** gives an assistant the station's commands as one who can't go on air.
- **On the server's command line**: list, new keys, backup, export of everything, removal.
- **The speech runtime takes no prompt**, so names from the seats can't steer it. A name is put right in the
  whole meeting on the correction page instead.

### Order of the work

This is several projects. Each gets its own plan and can be run and shown before the next
begins. **(call)**

1. **Core and specification**: profile, messages, the meeting's states, pause rules,
   transcript and captions, `spec/Meeting.tla`, the trace check.
2. **Media helper**: the graph on test sources, slates and overlays, the three outputs,
   the state changes, a file that survives being killed.
3. **Engine helper**: from Elg, fed by the pipe, with stream times, speaker and prompt.
4. **Devices**: the two traits, the stand-ins, VISCA over IP.
5. **`svale-service` and the Linux window**: the three views over a running station.
6. **Server, live**: connections, API, webhooks, SRT to low-latency HLS with captions,
   and a plain page to watch on.
7. **Server, after the meeting**: master file, chapters, summaries, approval, archive.
8. **The Mac window.**
9. **The Windows window.**
10. **Taking over from the old server**, as the first open question below is answered.

## Where this departs from the specification

| Specification | Here | Why |
|---|---|---|
| "100% pure Rust" | Rust code throughout; GStreamer and the speech runtime are C and C++ in helper processes | Neither exists in Rust |
| One iced/wgpu program | A core and a native window per system | The owner's pick (approach 3) |
| Whisper on a thread in the app, preview copied straight to a wgpu texture | Engine and media in processes of their own; preview handed over per system | The sister rule on C and C++, and anti-goal 2 |
| `whisper-rs` (whisper.cpp), `silero-rs` | Elg's engine (sherpa-onnx, Silero) to begin with | It exists, runs NB-Whisper, and the contract lets it be swapped |
| Two crates and a shared one | Ten parts, above | Follows from the rows above |
| Server "standalone" by implication | Replaces `video_transcription_server` | The owner's pick |

## Open questions (the owner's)

**1. What "replace" covers.** "Replace, it's all" can be read two ways, and the old server's own design notes
(2026-08-03) say live recording there has been unused since October 2025 while uploaded
and linked files were transcribed about 83,000 times in 90 days.

- **As written here**: Svale replaces the old server's live council product. Uploads,
  translation, billing, accounts and the Studio frontend are not in this design, and step
  10 only moves the municipalities' meetings over.
- **The other reading**: Svale's server takes over every job of the old one. Then users
  and organisations, API keys, upload transcription, translation and Stripe are parts of
  their own, each to be designed, and step 10 becomes several.

**2. The chamber.** Which system does a real chamber PC run, does it have a graphics card,
and how do picture and sound reach it (SDI or HDMI capture card, NDI, RTSP from the
cameras; USB or Dante from the mixer)? Until this is known the model size, the encoder and
the capture sources are sized for the development machine only.

**3. The public side.** Settled by the owner's asking for thousands of watchers and a
website: the public player and a searchable archive are part of Svale, and can be embedded
in the municipality's own site.

**4. Closed sessions on disk.** Settled: the ministry's guide says closed
meetings may not be transmitted or recorded. Nothing is.

## Left to the builder

- The exact messages on each helper's standard input and output, within the contracts
  above.
- File format for the local recording (Matroska or fragmented MP4), by which survives
  being killed better in a test.
- Crate choices inside each part.

## Calls made while writing this, to check

1. A TLA+ specification of the meeting, with real runs checked against it.
2. A bad profile is refused whole and the one in use stays.
3. Speech sound goes from media helper to engine over a local pipe with stream times.
4. Preview hand-off is decided per system; Linux first.
5. Start from Elg's engine (sherpa-onnx) rather than whisper.cpp.
6. Vendor microphone systems wait for a device; manual control and VISCA come first.
7. Norwegian first with English beside it; Elg's look and `look.json`.
8. Closing the window does not stop a running meeting.
9. The server packages HLS in a GStreamer helper per live meeting, and keeps its data in
   SQLite.
10. The order of the work, Linux before Mac before Windows, chamber before server.
11. Code and documents in English, as in Elg. No licence is set until the owner names one.
12. In a closed session the SRT stream stops and the server shows the slate; nothing is
    recorded locally.
13. The API may start a recess and end a meeting; going on air, also from a recess, needs
    the clerk.
14. One sound mix with a switched gain; one capture source per camera, cut by the seat map.
15. The station runs in `svale-service` on every system, Linux included, reached over a
    same-user local socket.
16. Live captions come from words-so-far and are replaced by finished segments.
17. One server for many municipalities; approval in the window or by API.
18. The archive is made from the chamber's uploaded files, not from the live stream.
