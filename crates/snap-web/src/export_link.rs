//! Export of a whole event over the network: the admin opens a link for one
//! event, the box shows it as a QR code, and whoever scans it sees all photos
//! of that event and can save them all (ZIP), a selection, or single ones.
//!
//! The link carries an unguessable token, works in the guest WiFi and in the
//! venue's network alike, and stops working when its time is up or the admin
//! closes it. Opening it again creates a new token.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::events::{self, Zip};
use crate::state::AppState;
use axum::extract::{Form, Path, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use snap_core::models::{Event, Photo};
use snap_core::settings::{self, keys};

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// The open link of an event: token and end (0 = until closed).
async fn link_of(st: &AppState, ulid: &str) -> Result<Option<(String, i64)>, ApiError> {
    let token = settings::event_get(&st.db, ulid, keys::EXPORT_TOKEN)
        .await?
        .unwrap_or_default();
    let until: i64 = settings::event_get(&st.db, ulid, keys::EXPORT_UNTIL)
        .await?
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    Ok((!token.is_empty() && (until == 0 || until > now())).then_some((token, until)))
}

fn link_json(link: Option<(String, i64)>) -> Value {
    match link {
        Some((token, until)) => {
            json!({ "open": true, "path": format!("/e/{token}"), "until": until })
        }
        None => json!({ "open": false }),
    }
}

pub async fn status(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(link_json(link_of(&st, &ulid).await?)))
}

#[derive(Deserialize)]
pub struct OpenReq {
    /// How long the link works (0 = until closed).
    hours: i64,
}

pub async fn open(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
    Json(req): Json<OpenReq>,
) -> Result<Json<Value>, ApiError> {
    let ev = Event::by_ulid(&st.db, &ulid).await?;
    let until = match req.hours.clamp(0, 24 * 31) {
        0 => 0,
        h => now() + h * 3600,
    };
    let token = snap_core::ids::new_token();
    settings::event_set(&st.db, &ev.ulid, keys::EXPORT_TOKEN, &token).await?;
    settings::event_set(&st.db, &ev.ulid, keys::EXPORT_UNTIL, &until.to_string()).await?;
    Ok(Json(link_json(Some((token, until)))))
}

pub async fn close(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Path(ulid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    settings::event_set(&st.db, &ulid, keys::EXPORT_TOKEN, "").await?;
    Ok(Json(link_json(None)))
}

/// The event behind a link that is still open.
async fn event_for(st: &AppState, token: &str) -> Result<Option<Event>, ApiError> {
    if token.is_empty() {
        return Ok(None);
    }
    let Some(ulid) = settings::event_with(&st.db, keys::EXPORT_TOKEN, token).await? else {
        return Ok(None);
    };
    if link_of(st, &ulid).await?.is_none() {
        return Ok(None);
    }
    Ok(Some(Event::by_ulid(&st.db, &ulid).await?))
}

async fn event_or_404(st: &AppState, token: &str) -> Result<Event, ApiError> {
    event_for(st, token)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Dieser Link ist abgelaufen."))
}

pub async fn zip_all(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let ev = event_or_404(&st, &token).await?;
    events::zip_response(&st, &ev, Zip::All).await
}

#[derive(Deserialize)]
pub struct Selection {
    /// Photo tokens, comma-separated.
    fotos: String,
}

pub async fn zip_some(
    State(st): State<AppState>,
    Path(token): Path<String>,
    Form(sel): Form<Selection>,
) -> Result<Response, ApiError> {
    let ev = event_or_404(&st, &token).await?;
    let wanted = sel.fotos.split(',').map(str::to_string).collect();
    events::zip_response(&st, &ev, Zip::Only(wanted)).await
}

fn size_text(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 1000.0 {
        format!("{:.1} GB", mb / 1000.0).replace('.', ",")
    } else {
        format!("{} MB", (mb.ceil() as u64).max(1))
    }
}

pub async fn page(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let theme = crate::branding::load_theme(&st).await?;
    let en = crate::options::text(&st, keys::LANGUAGE).await? == "en";
    let headers = [(header::CACHE_CONTROL, "no-store")];
    let Some(ev) = event_for(&st, &token).await? else {
        let html = render_closed(&crate::pages::head(&theme), en);
        return Ok((StatusCode::NOT_FOUND, headers, Html(html)).into_response());
    };
    let mut photos = Photo::all_of_event(&st.db, ev.id).await?;
    photos.reverse();
    let mut bytes = 0;
    for p in &photos {
        if let Ok(m) = tokio::fs::metadata(st.config.photos_dir.join(&p.original_path)).await {
            bytes += m.len();
        }
    }
    let html = render(&theme, &ev.name, &token, &photos, bytes, en);
    Ok((headers, Html(html)).into_response())
}

pub(crate) fn render_closed(head: &str, en: bool) -> String {
    let (lang, title, text) = if en {
        (
            "en",
            "This link is no longer open",
            "Ask the host for a new QR code at the photo booth.",
        )
    } else {
        (
            "de",
            "Dieser Link ist nicht mehr offen",
            "Lass dir an der Fotobox einen neuen QR-Code zeigen.",
        )
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><title>{title}</title>{head}</head>
<body><main class="wrap"><div class="empty"><h1>{title}</h1><p>{text}</p></div></main></body></html>"#
    )
}

fn render(
    theme: &crate::branding::Theme,
    event: &str,
    token: &str,
    photos: &[Photo],
    bytes: u64,
    en: bool,
) -> String {
    let head = crate::pages::head(theme);
    let t = |de: &'static str, en_text: &'static str| if en { en_text } else { de };
    let event = crate::share::html_escape(event);
    let lang = t("de", "en");
    let n = photos.len();
    if n == 0 {
        return format!(
            r#"<!doctype html><html lang="{lang}"><head><title>{event}</title>{head}</head>
<body><main class="wrap"><h1>{event}</h1><div class="empty"><p>{}</p></div></main></body></html>"#,
            t(
                "Noch keine Fotos in diesem Event.",
                "No photos in this event yet."
            )
        );
    }
    let count = if n == 1 {
        t("1 Foto", "1 photo").to_string()
    } else {
        format!("{n} {}", t("Fotos", "photos"))
    };
    let tiles: String = photos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let tok = crate::share::html_escape(&p.token);
            format!(
                r#"<a href="/d/{tok}" data-t="{tok}" aria-label="{} {}"><img src="/p/{tok}/thumb" alt="" loading="lazy" decoding="async"/></a>"#,
                t("Foto", "Photo"),
                n - i
            )
        })
        .collect();
    let script = include_str!("export_link.js")
        .replace("__SELECT__", t("Auswählen", "Select"))
        .replace("__CANCEL__", t("Auswahl beenden", "Stop selecting"))
        .replace("__NONE__", t("Tippe auf die Fotos", "Tap the photos"))
        .replace("__ONE__", t("1 Foto gewählt", "1 photo selected"))
        .replace("__MANY__", t("# Fotos gewählt", "# photos selected"))
        .replace("__LOADING__", t("Lade # …", "Loading # …"))
        .replace("__READY__", t("Jetzt sichern", "Save now"))
        .replace("__SAVE__", t("In Fotos sichern", "Save to Photos"));
    format!(
        r##"<!doctype html><html lang="{lang}"><head><title>{event}</title>{head}
<style>
  .grid{{margin-top:28px}}
  .grid a::after{{content:"";position:absolute;top:6px;right:6px;width:26px;height:26px;border-radius:50%;
    border:2px solid #fff;background:rgb(0 0 0/.35);display:none}}
  .picking .grid a::after{{display:block}}
  .grid a[aria-pressed=true]::after{{background:var(--brand) url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='{check}' stroke-width='4' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 12.5 4 4 8-9'/%3E%3C/svg%3E") center/18px no-repeat;border-color:var(--brand)}}
  .grid a[aria-pressed=true] img{{opacity:.6}}
  .bar{{flex-wrap:wrap}} .bar .btn{{min-height:48px;padding:10px 18px;font-size:1rem}}
</style></head><body><main class="wrap wide">
  <h1>{event}</h1>
  <p class="sub">{count} · {size}</p>
  <div class="actions">
    <a class="btn" href="/e/{token}/fotos.zip">{l_all}</a>
    <button class="btn ghost" id="pick" type="button">{l_select}</button>
  </div>
  <p class="hint">{l_hint}</p>
  <div class="grid">{tiles}</div>
</main>
<form class="bar" id="bar" method="post" action="/e/{token}/fotos.zip">
  <p id="count" role="status" aria-live="polite"></p>
  <input type="hidden" name="fotos" id="fotos"/>
  <button class="btn ghost" id="share" type="button" hidden>{l_save}</button>
  <button class="btn" id="zip" type="submit">ZIP</button>
</form>
<script>{script}</script></body></html>"##,
        check = crate::pages::on_color(&theme.primary).replace('#', "%23"),
        size = size_text(bytes),
        l_all = t("Alle laden (ZIP)", "Download all (ZIP)"),
        l_select = t("Auswählen", "Select"),
        l_save = t("In Fotos sichern", "Save to Photos"),
        l_hint = t(
            "Tippe auf ein Foto, um es einzeln zu speichern.",
            "Tap a photo to save just that one."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_readable() {
        assert_eq!(size_text(10), "1 MB");
        assert_eq!(size_text(48_200_000), "49 MB");
        assert_eq!(size_text(2_340_000_000), "2,3 GB");
    }
}
