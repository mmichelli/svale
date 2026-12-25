//! Answers every three seconds of sound with the next line of a made-up
//! conference.
use std::io::{BufRead, Write};
use svale_core::{engine::{Do, Event}, media::decode};

const LINES: &[&str] = &["Velkommen til Kystkonferansen, alle sammen.", "Vi har et fullt program foran oss i dag.", "Dere som følger oss på nett, finner programmet ved siden av bildet.",
    "Først ut er Ola Dunk, som har fulgt tareskogen i tolv år.", "Etter innlegget åpner vi for spørsmål fra salen.", "Skriv gjerne ned spørsmålene underveis.",
    "Da gir jeg ordet til Ola Dunk.", "Takk for det, og takk for invitasjonen.", "For tolv år siden var bunnen utenfor Elvebakken nesten bar.",
    "I dag står tareskogen tett på sju av ti felt.", "Det som snudde utviklingen, var at krabbene kom tilbake.", "Med taren kommer småfisken.",
    "Og med småfisken kommer torsken.", "Jeg har et spørsmål om temperaturen i vannet.", "Feltene uten krabber er like varme.",
    "Der er bunnen fortsatt bar.", "Tallene ligger åpent, så alle kan regne etter.", "Fiskerne så endringen to år før oss.",
    "Det var de som ba oss begynne å måle.", "Neste innlegg handler om fiskerne som måler fjorden.", "Vi har gitt tjue fiskere hver sin måler.",
    "Hver gang garnet trekkes, får vi temperaturen fra dypet.", "Hvordan vet dere at målerne viser riktig?", "Vi sjekker dem mot forskningsfartøyet to ganger i året.",
    "Avviket er under en tidel grad.", "Takk for et godt innlegg.", "Da tar vi en kort pause.",
    "Vi begynner igjen om ti minutter."];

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
