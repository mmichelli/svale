//! The server: chambers connect out to it, the public watches from it.
//!
//!   svale-relay serve [--data DIR] [--listen 127.0.0.1:8080] [--media-ports 9001-9050] [--internal-webhooks]
//!   svale-relay add SLUG NAME      a new organisation; prints its two keys, once
//!   svale-relay check [--data DIR]
//!
//! It speaks plain HTTP; a web server in front of it adds the certificate.
mod archive;
mod chamber;
mod clerk;
mod db;
mod hooks;
mod live;
mod look;
mod office;
mod pages;
mod public;
mod timetable;
mod tools;

use axum::{extract::DefaultBodyLimit, http::header, response::{IntoResponse, Response}, routing::{delete, get, post, put}, Router};
use std::{collections::{BTreeSet, HashMap}, path::{Path, PathBuf}, sync::{Arc, Mutex}};

pub struct OnLine { pub tx: tokio::sync::mpsc::Sender<svale_core::link::FromServer>, pub no: u64 }
pub struct Sending { pub live: Arc<live::Live>, pub port: u16, pub passphrase: String }
pub struct App {
    pub db: db::Db, pub data: PathBuf, pub packager: PathBuf,
    /// Whether messages may go to addresses inside the network the server is in.
    pub inside: bool,
    /// The chambers that are connected, by organisation.
    pub chambers: Mutex<HashMap<i64, OnLine>>,
    /// The meetings being sent.
    pub live: Mutex<HashMap<String, Sending>>,
    pub saying: Mutex<HashMap<String, svale_core::captions::Segment>>,
    pub ports: Mutex<BTreeSet<u16>>,
    /// Questions sent down to a chamber and not yet answered.
    pub asked: Mutex<HashMap<u64, tokio::sync::oneshot::Sender<svale_core::link::FromChamber>>>,
    /// What the public is told of each meeting, for a second at a time.
    pub now: tokio::sync::Mutex<HashMap<String, (std::time::Instant, axum::body::Bytes)>>,
    pub viewers: Mutex<HashMap<String, public::Watching>>,
    pub senders: Mutex<public::Senders>,
    /// For what this run of the server has signed.
    pub secret: String,
}
pub type Shared = Arc<App>;

pub fn router(app: Shared) -> Router {
    Router::new()
        .route("/", get(pages::front))
        .route("/{slug}", get(pages::archive))
        .route("/m/{id}", get(pages::meeting))
        .route("/admin", get(pages::admin)).route("/design", get(pages::design))
        .route("/rett", get(pages::before))
        .route("/web/{name}", get(pages::file))
        .route("/healthz", get(public::health))
        .route("/v1/agent/connect", get(chamber::connect))
        .route("/v1/agent/files/{meeting}/{file}", put(chamber::upload).get(chamber::have))
        .route("/v1/meetings/{id}/state", post(chamber::state))
        .route("/v1/meetings/{id}/agenda", post(chamber::agenda).put(clerk::agenda))
        .route("/v1/meetings/{id}/replace", post(clerk::replace))
        .route("/v1/meetings/{id}/agenda/item", post(chamber::item))
        .route("/v1/meetings/{id}/camera/preset", post(chamber::preset))
        .route("/v1/settings", get(clerk::settings).put(clerk::set_settings))
        .route("/v1/webhooks", post(clerk::add_hook))
        .route("/v1/webhooks/{webhook}", delete(clerk::drop_hook))
        .route("/v1/events", get(clerk::events))
        .route("/v1/keys", get(clerk::keys).post(clerk::add_key))
        .route("/v1/keys/{key}", delete(clerk::drop_key))
        .route("/v1/look", get(look::get).put(look::set))
        .route("/v1/logo", put(look::set_logo).delete(look::drop_logo))
        .route("/v1/openapi.json", get(tools::openapi))
        .route("/mcp", post(tools::mcp))
        .route("/api/{slug}/style.css", get(look::style))
        .route("/api/{slug}/logo", get(look::logo))
        .route("/v1/meetings", get(clerk::all))
        .route("/v1/meetings/{id}", get(clerk::one))
        .route("/v1/meetings/{id}/lines/{i}", put(clerk::correct))
        .route("/v1/meetings/{id}/tips/{tip}", post(clerk::use_tip).delete(clerk::drop_tip))
        .route("/v1/plans", get(timetable::all).post(timetable::add))
        .route("/v1/plans/{plan}", put(timetable::change).delete(timetable::remove))
        .route("/p/{plan}", get(timetable::link))
        .route("/api/{slug}/plans", get(timetable::public))
        .route("/api/{slug}/moter.ics", get(timetable::calendar))
        .route("/api/{slug}/plans/{file}/mote.ics", get(timetable::one))
        .route("/api/meeting/{id}/tips", post(public::tip))
        .route("/v1/meetings/{id}/captions/approve", post(clerk::approve_captions))
        .route("/v1/meetings/{id}/cuts", post(clerk::cut).delete(clerk::uncut))
        .route("/v1/meetings/{id}/withdraw", post(clerk::withdraw))
        .route("/api/{slug}/meetings", get(public::meetings))
        .route("/api/{slug}/search", get(public::search))
        .route("/api/meeting/{id}", get(public::meeting))
        .route("/video/{id}/{file}", get(public::video))
        .route("/live/{id}/index.m3u8", get(public::playlist))
        .route("/live/{id}/{run}/{file}", get(public::piece))
        .route("/live/{id}/now.json", get(public::now))
        .layer(axum::middleware::map_response(told))
        .layer(DefaultBodyLimit::max(chamber::CHUNK + 1024))
        .with_state(app)
}

/// A refusal the web framework made itself, in the same form as our own: `{"error": …}`.
async fn told(r: Response) -> Response {
    let words = r.headers().get(header::CONTENT_TYPE).is_some_and(|t| t.as_bytes().starts_with(b"text/plain"));
    if !r.status().is_client_error() || !words { return r }
    let (code, body) = (r.status(), axum::body::to_bytes(r.into_body(), 10_000).await.unwrap_or_default());
    (code, axum::Json(serde_json::json!({"error": String::from_utf8_lossy(&body)}))).into_response()
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    if let Err(e) = run(&args, arg).await { eprintln!("svale-relay: {e}"); std::process::exit(1) }
}

async fn run(args: &[String], arg: impl Fn(&str) -> Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let data = PathBuf::from(arg("--data").or_else(|| std::env::var("SVALE_DATA").ok()).unwrap_or_else(|| "data".into()));
    std::fs::create_dir_all(data.join("meetings"))?;
    let db = db::Db::open(&data.join("svale.db"))?;
    match args.get(1).map(String::as_str) {
        Some("add") => {
            let (Some(slug), Some(name)) = (args.get(2), args.get(3)) else { return Err("Usage: svale-relay add SLUG NAME".into()) };
            if slug.is_empty() || !slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) { return Err("SLUG is the name in the address: small letters a-z and digits only.".into()) }
            if pages::TAKEN.contains(&slug.as_str()) { return Err(format!("\"{slug}\" is used by the server itself. Choose another.").into()) }
            let (chamber, admin) = db.add_place(slug, name)?;
            println!("{name} is added. These keys are shown only now:\n  room key  {chamber}\n  admin key    {admin}");
            Ok(())
        }
        Some("list") => office::list(&db),
        Some("backup") => office::backup(&db, Path::new(args.get(2).ok_or("Usage: svale-relay backup FILE")?)),
        Some("keys") => office::keys(&db, args.get(2).ok_or("Usage: svale-relay keys SLUG")?),
        Some("export") => { let (Some(slug), Some(to)) = (args.get(2), args.get(3)) else { return Err("Usage: svale-relay export SLUG FOLDER".into()) }; office::export(&db, &data, slug, Path::new(to)) }
        Some("remove") => office::remove(&db, &data, args.get(2).ok_or("Usage: svale-relay remove SLUG NAME")?, args.get(3).map_or("", String::as_str)),
        Some("serve") => {
            let ports = arg("--media-ports").unwrap_or_else(|| "9001-9050".into());
            let (a, b) = ports.split_once('-').and_then(|(a, b)| Some((a.parse::<u16>().ok()?, b.parse::<u16>().ok()?))).ok_or("--media-ports is two numbers, such as 9001-9050")?;
            let packager = std::env::current_exe()?.with_file_name(format!("svale-packager{}", std::env::consts::EXE_SUFFIX));
            // Said at the start, and not first when a meeting begins: recordings still arrive, but nobody could watch.
            match std::process::Command::new(&packager).arg("--check").output() {
                Ok(o) if o.status.success() => {}
                Ok(o) => eprintln!("svale-relay: a meeting can't be watched while it is held: this computer lacks {}", String::from_utf8_lossy(&o.stdout).trim().replace('\n', "; ")),
                Err(e) => eprintln!("svale-relay: a meeting can't be watched while it is held: {} can't be run: {e}", packager.display()),
            }
            let app: Shared = Arc::new(App { db, data, packager, inside: args.iter().any(|a| a == "--internal-webhooks"), chambers: Mutex::default(), live: Mutex::default(), saying: Mutex::default(), ports: Mutex::new((a..=b).collect()), asked: Mutex::default(), viewers: Mutex::default(), senders: Mutex::default(), secret: db::secret(), now: tokio::sync::Mutex::default() });
            tokio::spawn(archive::work(app.clone()));
            tokio::spawn(hooks::deliver(app.clone()));
            // Every viewer is a connection, and systems begin with room for a thousand.
            let room = rlimit::increase_nofile_limit(1 << 20).unwrap_or(0);
            if room < 10_000 { eprintln!("svale-relay: this system lets it have only {room} connections open") }
            let on = arg("--listen").unwrap_or_else(|| "127.0.0.1:8080".into());
            let listener = tokio::net::TcpListener::bind(&on).await.map_err(|e| format!("{on} can't be listened on: {e}"))?;
            println!("Svale is ready on http://{}", listener.local_addr()?);
            axum::serve(listener, router(app)).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
            Ok(())
        }
        _ => Err("Usage: svale-relay serve | list | add SLUG NAME | keys SLUG | backup FILE | export SLUG FOLDER | remove SLUG NAME".into()),
    }
}
