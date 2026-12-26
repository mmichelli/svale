# What Svale stands on

Svale is MIT licensed. The computer in the room downloads these speech models, unchanged unless it says so:

| Model | From | Licence | For |
|---|---|---|---|
| NB-Whisper small | National Library of Norway | Apache 2.0 | Norwegian captions. Exported to ONNX and made smaller (int8) for Elg, the sister app, and fetched from there |
| Silero VAD | Silero, exported by the sherpa-onnx project | MIT | When somebody speaks |

In the room it is built with sherpa-onnx (Apache 2.0), ONNX Runtime (MIT), GTK and libadwaita (LGPL), and
GStreamer (LGPL). Through GStreamer it uses what is installed on the computer: librsvg (LGPL), SRT (MPL 2.0),
WebRTC's sound processing (BSD), FFmpeg's AAC encoder (LGPL), and, where the computer has no video encoder of
its own, x264 (GPL).

On the server it is built with SQLite (public domain), and it uses the GStreamer (LGPL) and the FFmpeg that
are installed there to pack the broadcast and to make one file of a finished meeting. Its pages come with hls.js (Apache 2.0) and the font Schibsted Grotesk
(OFL); their licences are beside them in `crates/relay/web`. The website uses the same font, in `site/fonts`.

Both parts are written in Rust, on Tokio, Axum and rustls among others (MIT or Apache 2.0); `Cargo.lock`
names every one.
