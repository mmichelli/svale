# Setting Svale up

Two parts: the server, where the public watches, and the computer in the chamber. A person or an
assistant can follow this. Steps that only a person should do are marked **Person**.

## 1. The server

Needs: a Linux computer with Docker, a name that points to it (such as `moter.kommune.no`), and
these open to the internet: TCP 80 and 443, UDP 9001–9050. A meeting takes about 1.5 GB an hour, twice:
the recordings and the finished video.

```sh
cd deploy
echo "SVALE_NAME=moter.kommune.no" > .env
docker compose up -d --build
docker compose exec svale svale-relay add svaledal "Svaledal kommune"
```

**Person:** the last command shows two keys, only this once. Put them where the municipality keeps its
passwords. The *chamber key* goes into the window in the chamber. The *admin key* opens
`https://moter.kommune.no/admin`, where the meetings, the timetable, the look of the pages and all connections are kept. A lost key is replaced with
`svale-relay keys svaledal`, which stops both old ones.

See that it works: `https://moter.kommune.no/healthz` says `"ok":true`, and
`https://moter.kommune.no/svaledal` shows an empty archive.

**How many can watch.** In our test one computer served 5,000 viewers, at a low 0.25 Mbit/s each. A real
picture is about 3 Mbit/s, so the line is what limits: 300 viewers need 1 Gbit/s. For more, put a cache
(CDN) in front. The addresses under `/live/` and `/video/` say themselves how long they may be kept.

| To do | Command, after `docker compose exec svale` |
|---|---|
| See who is on the server | `svale-relay list` |
| Save the database | `svale-relay backup /data/backup.db`, and copy the folder `/data/meetings` too |
| Hand over everything, in ordinary files | `svale-relay export svaledal /data/export` |
| Remove a municipality for good | `svale-relay remove svaledal "Svaledal kommune"` |

## 2. The computer in the chamber

On Linux, with GTK 4.14, libadwaita 1.5 and Rust:

```sh
scripts/build.sh release
packaging/linux/install.sh
```

This puts Svale among your applications, fetches the speech model (375 MB, once), and says how to get any
GStreamer part the computer lacks. No root is needed. `~/.local/lib/svale/uninstall.sh` removes the program
and leaves recordings and setup.

1. Press **Sett opp rommet**. Write the municipality's name, add the cameras, and choose where the sound
   comes from.
2. Under **Plasser**, press **Lim inn en liste** and paste microphone, name and party from a spreadsheet.
3. **Person:** under **Tjener**, write the server's address and the chamber key.
4. Go on until the list to the right says **Alt er klart**.
5. Press **Øv først** and run through a meeting. Nobody outside sees it, and nothing is kept.

## 3. With an assistant

There are two to connect: the server, and the computer in the chamber. Each can be used without the other.

**The server.** **Person:** open `https://moter.kommune.no/admin`, go to **Tilkoblinger** and press **Koble til
en assistent**. Choose what it may do; approving captions, withdrawing meetings and changing settings are
off until you choose them. The page then shows what to paste into the assistant's settings:

```json
{ "mcpServers": { "svale": { "type": "http", "url": "https://moter.kommune.no/mcp", "headers": { "Authorization": "Bearer THE-KEY" } } } }
```

The assistant sees only the tools its key may use. **Koble fra** makes the key worth nothing at once. An
assistant that is to administer everything, also other keys, needs the admin key itself in that place.
An assistant that can only sign in through a web page (OAuth) can't be connected yet. Everything is also
an ordinary web API, described at `/v1/openapi.json`.

**The chamber.** `svale-mcp` lets an assistant that speaks the Model Context Protocol do step 1, 2, 4 and 5 with you, and
help during a meeting. In the assistant's settings:

```json
{ "mcpServers": { "svale": { "command": "/home/YOU/.local/bin/svale-mcp" } } }
```

It can make a meeting ready, change the agenda and move to the next item. It can never put the room on
air, only ask the clerk to. In a closed session it can do nothing. It is never given a key.
