<h1 align="center">Svale</h1>

<p align="center"><b>A meeting in one room. Everyone can follow.</b></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/img/app/read-en-dark.webp">
    <img src="site/img/app/read-en-light.webp" width="760" alt="A finished meeting in Svale: the recording with the agenda beside it as links into it, and under them everything that was said, with names and times">
  </picture>
</p>

<p align="center">
  <a href="https://svale.michelli.no/setup/"><b>Set it up</b></a> ·
  <a href="https://svale.michelli.no/guide/">How a meeting goes</a> ·
  <a href="https://svale.michelli.no/uses/">What it is for</a> ·
  <a href="https://svale.michelli.no/privacy/">Privacy</a> ·
  <a href="https://svale.michelli.no/questions/">Questions</a> ·
  <a href="https://svale.michelli.no/no/">Norsk</a>
</p>

Svale sends a meeting out with captions while it happens, and keeps it so that people find the part
they care about. A lecture, a conference, an all-hands, a council. One program runs on a Linux computer
in the room, and one on your own server. Svale is Norwegian for swallow.

- **Three keys, the same every time**: live, recess, closed. The window says in large letters whether
  the room is on air.
- **Captions while people speak**, written on the room's own computer. The speech model is NB-Whisper,
  made for Norwegian.
- **Every agenda item is a link** into the recording, and every line that was said can be searched and
  played.
- **What is closed stays closed**: nothing is sent and nothing is recorded. The rule is written as a
  specification (`spec/`) and tried with the real programs.
- **The connection can drop**: the meeting is recorded in the room, and what is missing is sent when
  the server is back.
- **Your own server**: no account for those who watch, no tracking, and no other service.
- **Yours to shape**: logo, colour and words, a web API, signed webhooks, and keys for assistants that
  allow only what you choose.

## Try it

```sh
scripts/try.sh
```

This builds Svale and starts all of it on this computer: the server, a planned meeting, and the window
in the room with a test picture instead of a camera. Nothing leaves the computer.

## Set it up

[docs/setup.md](docs/setup.md) has the server, the computer in the room, and how an assistant can do most
of it. The same text is at [svale.michelli.no/llms.txt](https://svale.michelli.no/llms.txt).

## Licence

Svale is [MIT licensed](LICENSE). The font and the video player in the server's pages have their own
licences, beside them in `crates/relay/web`.

## What is where

| Folder | What |
|---|---|
| `crates/gtk` | The window in the room |
| `crates/service` | What the room does: the meeting, its recordings, and the line to the server |
| `crates/media` | Picture and sound: cameras, the speaker's name on the picture, recording and sending |
| `crates/engine` | Speech to text |
| `crates/relay` | The server: the pages people watch on, the admin pages, the API |
| `crates/core` | What they share: the rules of a meeting, the room's setup, the words |
| `spec` | The rules of a meeting, written down and checked |
| `tests` | The real programs, run through whole meetings |
| `web`, `site` | The website |
| `docs/design-system.md` | How the window and the pages look, and why |
