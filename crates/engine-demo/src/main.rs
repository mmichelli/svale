//! Answers every three seconds of sound with the next line of a made-up
//! council meeting.
use std::io::{BufRead, Write};
use svale_core::{engine::{Do, Event}, media::decode};

const LINES: &[&str] = &["Da er møtet satt, og jeg ønsker velkommen til kommunestyret.", "Første sak er budsjettet for neste år.",
    "Jeg viser til innstillingen fra formannskapet.", "Vi foreslår å sette av to millioner til skoleveien.", "Er det flere som ønsker ordet i denne saken?", "Da går vi til votering.",
    "Forslaget er vedtatt med nitten mot åtte stemmer.", "Neste sak gjelder den nye skoleveien ved Elvebakken.", "Kommunedirektøren har ordet for å orientere.",
    "Takk, ordfører. Veien er planlagt med fortau på begge sider.", "Arbeidet kan starte til våren om bevilgningen kommer nå.", "Jeg har et spørsmål om krysset ved butikken.",
    "Det krysset er med i neste byggetrinn.", "Da tar vi en kort replikk før vi går videre.", "Jeg vil takke administrasjonen for en grundig sak.",
    "Vi har ventet lenge på denne veien.", "Barna skal kunne gå trygt til skolen.", "Jeg støtter innstillingen slik den foreligger.",
    "Er det noen som har et annet forslag?", "Det ser ikke slik ut.", "Da tar vi saken opp til votering.", "Innstillingen er enstemmig vedtatt.",
    "Vi går videre til reguleringen av Sentrumsgata.", "Her foreligger det to merknader fra naboer.", "Utvalget har behandlet merknadene og anbefaler planen.",
    "Jeg ber om at høyden på bygget vurderes en gang til.", "Det forslaget tar vi med til voteringen.", "Ordet er fritt."];

fn main() {
    let mut out = std::io::stdout().lock();
    let mut say = |e: Event| { let _ = serde_json::to_writer(&mut out, &e); let _ = out.write_all(b"\n"); let _ = out.flush(); };
    say(Event::Ready { model: "demo".into() });
    let (mut id, mut start, mut ms, mut told) = (0u64, None, 0, false);
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let done = match serde_json::from_str(&line) {
            Ok(Do::Sound { at_ms, pcm }) => { start.get_or_insert(at_ms); ms += decode(&pcm).map_or(0, |b| b.len() as u64 / 32); false }
            Ok(Do::Break | Do::Stop) => true,
            Err(_) => continue,
        };
        let Some(from) = start else { if line.contains("\"stop\"") { break } continue };
        let words = LINES[id as usize % LINES.len()];
        if ms >= 1500 && !told { told = true; say(Event::Saying { start_ms: from, end_ms: from + ms, text: words.split(' ').take(4).collect::<Vec<_>>().join(" ") }) }
        if ms >= 3000 || done {
            id += 1;
            say(Event::Heard { id, start_ms: from, end_ms: from + ms });
            say(if ms >= 1000 { Event::Segment { id, start_ms: from, end_ms: from + ms, text: words.into() } } else { Event::Nothing { id } });
            (start, ms, told) = (None, 0, false);
        }
        if line.contains("\"stop\"") { break }
    }
    say(Event::Done);
}
