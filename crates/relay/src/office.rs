//! What the one who runs the server does from its command line: list, back up,
//! hand over everything a municipality has, give it new keys, and remove it.
use crate::{archive, db::{hex, Db, Place}};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};

type Done = Result<(), Box<dyn std::error::Error>>;
fn place(db: &Db, slug: &str) -> Result<Place, String> { db.place(slug).map_err(|e| e.to_string())?.ok_or_else(|| format!("There is no \"{slug}\" here. See: svale-relay list")) }

pub fn list(db: &Db) -> Done {
    for p in db.places()? {
        let all = db.meetings(Some(p.id))?;
        println!("{:<20} {}, {} meetings, {}", p.slug, p.name, all.len(), p.keep_days.map_or("kept for good".into(), |d| format!("kept {d} days")));
    }
    Ok(())
}

/// The database as it is this moment, also while the server runs.  The
/// recordings beside it never change and can be copied as they are.
pub fn backup(db: &Db, to: &Path) -> Done {
    if to.exists() { return Err(format!("{} is there already.", to.display()).into()) }
    db.copy(to)?;
    println!("The database is saved in {}. Copy the folder \"meetings\" as well.", to.display());
    Ok(())
}

pub fn keys(db: &Db, slug: &str) -> Done {
    let p = place(db, slug)?;
    let (chamber, admin) = db.new_keys(p.id)?;
    println!("{} has new keys, and the old ones no longer work, nor any key made with them. They are shown only now:\n  chamber key  {chamber}\n  admin key    {admin}", p.name);
    Ok(())
}

fn hash(path: &Path) -> std::io::Result<String> {
    let (mut f, mut h, mut b) = (fs::File::open(path)?, Sha256::new(), vec![0; 1 << 20]);
    loop { let n = f.read(&mut b)?; if n == 0 { return Ok(hex(&h.finalize())) } h.update(&b[..n]) }
}

/// Everything of one municipality in ordinary formats, with a list that shows
/// that every file is whole.  Withdrawn meetings and what was taken out of the
/// others are with it: they are the municipality's own.
pub fn export(db: &Db, data: &Path, slug: &str, to: &Path) -> Done {
    let p = place(db, slug)?;
    if fs::read_dir(to).is_ok_and(|mut d| d.next().is_some()) { return Err(format!("{} is not empty.", to.display()).into()) }
    fs::create_dir_all(to)?;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut lacks = Vec::new();
    let all = db.meetings(Some(p.id))?;
    for m in &all {
        let (from, dir) = (data.join("meetings").join(&m.id), PathBuf::from(&m.id));
        fs::create_dir_all(to.join(&dir))?;
        let lines = db.lines_to_correct(&m.id)?;
        let text = |name: &str, s: String| -> std::io::Result<PathBuf> { fs::write(to.join(&dir).join(name), s)?; Ok(dir.join(name)) };
        files.push(text("meeting.json", serde_json::to_string_pretty(&json!({"id": m.id, "title": m.title, "began_ms": m.began, "ended_ms": m.ended_at, "state": m.state, "withdrawn": m.withdrawn, "captions_approved_ms": m.captions_ok_at, "agenda": m.agenda,
            "taken_out_ms": m.cuts, "recordings": m.files.iter().map(|(f, at)| json!({"file": f, "begins_ms": at})).collect::<Vec<_>>(), "video": m.video().map(|_| "video.mp4"),
            "lines": lines.iter().map(|(_, l, heard)| json!({"start_ms": l.start_ms, "end_ms": l.end_ms, "speaker": l.speaker, "text": l.text, "machine_heard": heard})).collect::<Vec<_>>(),
            "log": db.log(&m.id)?.iter().map(|(at, what)| json!({"at_ms": at, "what": what})).collect::<Vec<_>>()}))?)?);
        files.push(text("transcript.txt", lines.iter().map(|(_, l, _)| if l.speaker.is_empty() { format!("{}\n", l.text) } else { format!("{}: {}\n", l.speaker, l.text) }).collect())?);
        let mut copy = |file: &Path, name: &str| -> std::io::Result<()> { if file.is_file() { fs::copy(file, to.join(&dir).join(name))?; files.push(dir.join(name)) } else { lacks.push(dir.join(name)) } Ok(()) };
        for (f, _) in &m.files { copy(&from.join(f), f)? }
        if let Some(no) = m.video() {
            copy(&archive::video(&from, no), "video.mp4")?;
            files.push(text("video.vtt", svale_core::captions::vtt(&crate::public::readable(db, m).map_err(|e| e.1)?))?);
        }
        println!("{}  {}", m.id, m.title);
    }
    fs::write(to.join("READ-ME.txt"), format!("{}: {} meetings, from Svale.\n\nEach folder is one meeting.\n  meeting.json    title, agenda, every line as it was heard and as it was corrected, and what was done.\n                  Times ending in _ms count from the start of the meeting, except began, ended, approved and log: those are since 1970.\n  transcript.txt  the words alone\n  video.mp4, video.vtt  what the public sees\n  the rest        the recordings from the chamber, untouched\n\nWithdrawn meetings and passages taken out are included. Keep them from the public.\n\nCheck that every file is whole:  sha256sum -c SHA256SUMS\n", p.name, all.len()))?;
    files.push("READ-ME.txt".into());
    let mut sums = String::new();
    for f in &files { sums += &format!("{}  {}\n", hash(&to.join(f))?, f.display()) }
    let mut f = fs::File::create(to.join("SHA256SUMS"))?;
    f.write_all(sums.as_bytes())?; f.sync_all()?;
    println!("{} meetings and {} files are in {}.", all.len(), files.len(), to.display());
    if !lacks.is_empty() { return Err(format!("These were not on the server: {}", lacks.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join(", ")).into()) }
    Ok(())
}

/// Remove a municipality and everything it has.  Its full name has to be written.
pub fn remove(db: &Db, data: &Path, slug: &str, name: &str) -> Done {
    let p = place(db, slug)?;
    let all = db.meetings(Some(p.id))?;
    if name != p.name { return Err(format!("This removes {} and its {} meetings for good. Export them first, then write its full name to go on:\n  svale-relay remove {slug} \"{}\"", p.name, all.len(), p.name).into()) }
    for m in &all {
        db.forget(&m.id)?;
        let dir = data.join("meetings").join(&m.id);
        if dir.exists() { fs::remove_dir_all(&dir)? }
        println!("removed  {}  {}", m.id, m.title);
    }
    db.remove_place(p.id)?;
    println!("{} and its {} meetings are removed. Backups made earlier still hold them.", p.name, all.len());
    Ok(())
}
