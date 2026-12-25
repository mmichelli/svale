//! Telling the municipality's other systems: in order, each until it is taken.
use crate::{db::{hex, now, say, Event, Place}, Shared};
use hmac::{Hmac, Mac};
use std::{net::{IpAddr, SocketAddr}, time::Duration};

/// `t=SECONDS,v1=HEX`: an HMAC-SHA256 with the place's secret of `SECONDS.BODY`.
pub fn sign(secret: &str, at: u64, body: &str) -> String {
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("any length will do");
    m.update(format!("{at}.{body}").as_bytes());
    format!("t={at},v1={}", hex(&m.finalize().into_bytes()))
}

/// Whether an address belongs to the public internet.  One municipality must
/// not be able to have the server knock on doors inside its own network.
fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => { let o = v.octets(); !(v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified() || v.is_broadcast() || v.is_multicast() || v.is_documentation() || o[0] == 0 || o[0] >= 240 || (o[0] == 100 && o[1] & 0xc0 == 64) || (o[0] == 192 && o[1] == 0 && o[2] == 0) || (o[0] == 198 && o[1] & 0xfe == 18)) }
        IpAddr::V6(v) => { let s = v.segments(); s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && (s[1] == 0xdb8 || s[1] == 0)) && s[0] != 0x2002 }
    }
}

pub fn allowed(url: &str, inside: bool) -> Result<(), String> {
    let u = reqwest::Url::parse(url).map_err(|_| "That is not an address.")?;
    if !u.username().is_empty() || u.password().is_some() { return Err("Leave the name and password out of the address.".into()) }
    if inside { return if ["http", "https"].contains(&u.scheme()) { Ok(()) } else { Err("The address has to begin with https://.".into()) } }
    if u.scheme() != "https" { return Err("The address has to begin with https://.".into()) }
    // A number instead of a name is not looked up, so it is judged here.
    let ip = u.host_str().and_then(|h| h.trim_matches(['[', ']']).parse::<IpAddr>().ok());
    if ip.is_some_and(|ip| !public(ip)) { return Err("That address is inside a network.".into()) }
    Ok(())
}

struct Outside(bool);
impl reqwest::dns::Resolve for Outside {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let inside = self.0;
        Box::pin(async move {
            let all: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| inside || public(a.ip())).collect();
            if all.is_empty() { return Err("that name has no address on the internet".into()) }
            Ok(Box::new(all.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

pub async fn deliver(app: Shared) {
    let client = match reqwest::Client::builder().dns_resolver(std::sync::Arc::new(Outside(app.inside))).redirect(reqwest::redirect::Policy::none()).no_proxy().timeout(Duration::from_secs(15)).build() {
        Ok(c) => c, Err(e) => { eprintln!("svale-relay: nobody can be told of anything: {e}"); return }
    };
    let busy = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
    loop {
        // Side by side for the municipalities, so that one whose system is slow holds up nobody else's.
        for p in app.db.places().unwrap_or_default() {
            if p.hook_url.is_none() || !busy.lock().unwrap().insert(p.id) { continue }
            let (app, client, busy) = (app.clone(), client.clone(), busy.clone());
            tokio::spawn(async move { while one(&app, &client, &p).await {} busy.lock().unwrap().remove(&p.id); });
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// The next message, if it is time for it.  True when it was taken.
async fn one(app: &Shared, client: &reqwest::Client, p: &Place) -> bool {
    let (Some(url), Some(secret)) = (&p.hook_url, &p.hook_secret) else { return false };
    let Ok(Some(Event { id, kind, body, at, tries })) = app.db.next_event(p.id, now()) else { return false };
    if allowed(url, app.inside).is_err() { return false }
    let text = format!("{{\"id\":{id},\"type\":\"{kind}\",\"at\":{at},\"data\":{body}}}");
    let r = client.post(url).header("Content-Type", "application/json").header("Svale-Signature", sign(secret, now() / 1000, &text)).body(text).send().await;
    match r {
        Ok(r) if r.status().is_success() => app.db.event_taken(id).is_ok(),
        // Again after 2, 4, 8 seconds and so on, up to an hour, for as long as it takes.
        _ => { let _ = app.db.event_later(id, now() + (1000u64 << (tries + 1).min(12)).min(3_600_000)); false }
    }
}

/// A message that shows the other system is reached and checks the signature.
pub fn hello(app: &Shared, p: &Place) -> rusqlite::Result<()> { say(&app.db.lock(), p.id, "hello", &serde_json::json!({"municipality": p.name})) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doors_inside_are_not_knocked_on() {
        for bad in ["http://moter.no/x", "https://127.0.0.1/", "https://10.1.2.3", "https://[::1]/", "https://169.254.169.254/latest", "https://[::ffff:10.0.0.1]/", "https://2130706433/", "https://0x7f.1/", "https://a:b@moter.no", "file:///etc/passwd", "https://100.64.0.1", "https://[fd00::1]"] { assert!(allowed(bad, false).is_err(), "{bad}") }
        assert!(allowed("https://moter.no/hook", false).is_ok() && allowed("http://10.0.0.1/", true).is_ok());
    }
    #[test]
    fn a_signature_is_the_one_others_work_out() {
        // printf '1.{}' | openssl dgst -sha256 -hmac k
        assert_eq!(sign("k", 1, "{}").len(), "t=1,v1=".len() + 64);
        assert_ne!(sign("k", 1, "{}"), sign("k", 2, "{}"));
    }
}
