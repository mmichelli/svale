//! The pages themselves: the municipality's meetings, one meeting, and where
//! the clerk corrects captions.  All of it is inside the program.
use crate::{chamber::Refuse, db::Place, live::iso, look::{logo_at, TEXTS}, Shared};
use axum::{extract::{Path, RawQuery, State}, http::{header, StatusCode}, response::{Html, IntoResponse, Redirect, Response}};

const BIRD: &str = r#"<img src="/web/mark.svg" alt="" width="52" height="52">"#;
/// What the pages of one municipality have in common: its style, logo and own words.
fn own(app: &Shared, p: &Place, page: &str) -> String {
    let page = page.replace("<!--STYLE-->", "<link rel=\"stylesheet\" href=\"/api/{{SLUG}}/style.css\">").replacen("<html ", "<html data-look=\"{{LOOK}}\" ", 1);
    match logo_at(app, p) { Some(at) => page.replace("{{BIRD}}", &format!("<img class=\"own\" src=\"{at}\" alt=\"\">")).replace("/web/icon.svg", &at), None => page }
}
/// Everything is the server's own: no page of ours loads or tells anybody anything.
const RULES: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; media-src 'self' blob:; connect-src 'self'; worker-src blob:; base-uri 'none'; form-action 'self'; frame-ancestors ";
/// Names a municipality can't have, since they are addresses of something else.
pub const TAKEN: &[&str] = &["api", "live", "video", "web", "m", "p", "v1", "mcp", "rett", "admin", "healthz"];

fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
/// In one pass, so that a title with braces in it stays a title.
fn fill(page: &str, with: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(page.len() + 1000);
    let mut rest = page;
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((name, after)) = after.split_once("}}") else { break };
        out += before;
        if name == "BIRD" { out += BIRD } else if let Some((_, v)) = with.iter().find(|(n, _)| *n == name) { out += &escape(v) }
        rest = after;
    }
    out + rest
}
fn page(body: String, who: &str, code: StatusCode) -> Response {
    (code, [(header::CONTENT_SECURITY_POLICY, format!("{RULES}{who}")), (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()), (header::REFERRER_POLICY, "strict-origin-when-cross-origin".into()), (header::CACHE_CONTROL, "public, max-age=60".into())], Html(body)).into_response()
}
fn missing() -> Response {
    page(fill(include_str!("../web/missing.html"), &[]), "'none'", StatusCode::NOT_FOUND)
}

/// The only municipality there is, or a list to choose from.
pub async fn front(State(app): State<Shared>) -> Result<Response, Refuse> {
    let all = app.db.places()?;
    if let [one] = &all[..] { return Ok(Redirect::temporary(&format!("/{}", one.slug)).into_response()) }
    let list: String = all.iter().map(|p| format!("<li><a href=\"/{}\">{}</a></li>", p.slug, escape(&p.name))).collect();
    Ok(page(fill(include_str!("../web/front.html"), &[]).replace("<!--LIST-->", &list), "'none'", StatusCode::OK))
}
pub async fn archive(State(app): State<Shared>, Path(slug): Path<String>) -> Result<Response, Refuse> {
    let Some(p) = app.db.place(&slug)? else { return Ok(missing()) };
    Ok(page(fill(&own(&app, &p, include_str!("../web/archive.html")), &[("LOOK", &p.look.for_pages()), ("TITLE", &format!("Møter i {}", p.name)), ("NAME", &p.name), ("SLUG", &p.slug)]), "*", StatusCode::OK))
}
pub async fn meeting(State(app): State<Shared>, Path(id): Path<String>) -> Result<Response, Refuse> {
    let Some(m) = app.db.meeting(&id)?.filter(|m| !m.withdrawn) else { return Ok(missing()) };
    let Some(p) = id.split('-').next().map(|s| app.db.place(s)).transpose()?.flatten() else { return Ok(missing()) };
    let date = iso(m.began);
    let title = format!("{} {} – {}", m.title, date.split('T').next().unwrap_or_default(), p.name);
    Ok(page(fill(&own(&app, &p, include_str!("../web/meeting.html")), &[("LOOK", &p.look.for_pages()), ("TITLE", &title), ("HEAD", &m.title), ("NAME", &p.name), ("SLUG", &p.slug), ("BEGAN", &m.began.to_string())]), "*", StatusCode::OK))
}
/// Never inside another page: a clerk could be tricked into pressing something there.
pub async fn admin() -> Response { page(fill(include_str!("../web/admin.html"), &[]), "'none'; frame-src 'self'", StatusCode::OK) }
/// What the clerk's page was called before.
pub async fn before(RawQuery(q): RawQuery) -> Redirect { Redirect::permanent(&q.map_or("/admin".into(), |q| format!("/admin?{q}"))) }

pub async fn file(Path(name): Path<String>) -> Response {
    let texts;
    let (kind, bytes): (&str, &[u8]) = match name.as_str() {
        "app.css" => ("text/css; charset=utf-8", include_bytes!("../web/app.css")),
        "common.js" => { texts = format!("const TEXT = {TEXTS};\n{}", include_str!("../web/common.js")); ("text/javascript; charset=utf-8", texts.as_bytes()) },
        "archive.js" => ("text/javascript; charset=utf-8", include_bytes!("../web/archive.js")),
        "meeting.js" => ("text/javascript; charset=utf-8", include_bytes!("../web/meeting.js")),
        "admin.js" => ("text/javascript; charset=utf-8", include_bytes!("../web/admin.js")),
        "wire.js" => ("text/javascript; charset=utf-8", include_bytes!("../web/wire.js")),
        "hls.js" => ("text/javascript; charset=utf-8", include_bytes!("../web/hls.js")),
        "font.woff2" => ("font/woff2", include_bytes!("../web/font.woff2")),
        "font-ext.woff2" => ("font/woff2", include_bytes!("../web/font-ext.woff2")),
        "bird.svg" => ("image/svg+xml", include_bytes!("../web/bird.svg")),
        "icons.svg" => ("image/svg+xml", include_bytes!("../web/icons.svg")),
        "mark.svg" => ("image/svg+xml", include_bytes!("../web/mark.svg")),
        "icon.svg" => ("image/svg+xml", include_bytes!("../web/icon.svg")),
        _ => return missing(),
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "public, max-age=300"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], bytes.to_vec()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_title_stays_a_title() {
        assert_eq!(fill("<h1>{{HEAD}}</h1>{{NAME}}", &[("HEAD", "<script>{{NAME}}\""), ("NAME", "Å & Ø")]), "<h1>&lt;script&gt;{{NAME}}&quot;</h1>Å &amp; Ø");
    }
}
