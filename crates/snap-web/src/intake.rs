//! Pictures for the design (logo, start screen, frame, photo background) that
//! come from somewhere else than the browser: a phone over the network (this
//! module), AirDrop (`airdrop.rs`) or a USB drive (`media.rs`).
//!
//! For phones the admin page opens a link with an unguessable token and shows
//! it as a QR code. The link takes pictures for exactly one place in the design
//! of one event, and only while that window is open on the box.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use snap_core::settings::{self, keys};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Largest picture accepted, from wherever it comes.
pub(crate) const MAX_BYTES: usize = 40 * 1024 * 1024;
/// The window on the box renews its link while it is open.
const LEASE: Duration = Duration::from_secs(120);
const MAX_LINKS: usize = 8;

/// What a new picture is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Target {
    Logo,
    KioskBg,
    Frame,
    /// Replaces the green screen behind the guests.
    Background,
}

impl Target {
    fn title(self, en: bool) -> &'static str {
        match (self, en) {
            (Self::Logo, false) => "Logo",
            (Self::KioskBg, false) => "Hintergrundbild",
            (Self::Frame, false) => "Fotorahmen",
            (Self::Background, false) => "Hintergrund für Fotos",
            (Self::Logo, true) => "Logo",
            (Self::KioskBg, true) => "Background image",
            (Self::Frame, true) => "Photo frame",
            (Self::Background, true) => "Photo background",
        }
    }

    /// Keeps its transparency.
    fn transparent(self) -> bool {
        matches!(self, Self::Logo | Self::Frame)
    }
}

pub(crate) fn not_an_image(e: snap_imaging::ImagingError) -> ApiError {
    tracing::info!("picture refused: {e}");
    ApiError::bad_request("Dieses Bild kann die Fotobox nicht lesen. Bitte JPEG, PNG oder WebP.")
}

/// Use a picture in the design of the active event.
pub(crate) async fn apply(
    st: &AppState,
    target: Target,
    name: &str,
    raw: Vec<u8>,
) -> Result<(), ApiError> {
    match target {
        Target::Logo => crate::branding::store(st, "logo", raw).await,
        Target::KioskBg => crate::branding::store(st, "kiosk-bg", raw).await,
        Target::Frame => crate::branding::store(st, "frame", raw).await,
        Target::Background => {
            let bg = crate::chroma::add_background(st, name, raw).await?;
            settings::set(&st.db, keys::CHROMA_BACKGROUND, &bg.ulid).await?;
            Ok(())
        }
    }
}

// ---- The link ------------------------------------------------------------------

struct Link {
    token: String,
    target: Target,
    /// ULID of the event the picture is for.
    event: String,
    until: Instant,
    /// A phone has opened the page.
    opened: bool,
    /// Pictures that arrived.
    received: u32,
}

static LINKS: Mutex<Vec<Link>> = Mutex::new(Vec::new());

/// The links that are still open.
fn links() -> MutexGuard<'static, Vec<Link>> {
    let mut l = LINKS.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    l.retain(|x| x.until > now);
    l
}

#[derive(Deserialize)]
pub struct OpenReq {
    target: Target,
}

/// `POST /api/intake`: open a link for one place in the design.
pub async fn open(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<OpenReq>,
) -> Result<Json<Value>, ApiError> {
    let event = crate::events::active(&st).await?.ulid;
    let token = snap_core::ids::new_token();
    let mut l = links();
    if l.len() >= MAX_LINKS {
        l.remove(0);
    }
    l.push(Link {
        token: token.clone(),
        target: req.target,
        event,
        until: Instant::now() + LEASE,
        opened: false,
        received: 0,
    });
    Ok(Json(
        json!({ "token": token, "path": format!("/u/{token}") }),
    ))
}

/// `GET /api/intake/{token}`: what happened to it; keeps it open.
pub async fn status(_admin: AdminAuth, Path(token): Path<String>) -> Result<Json<Value>, ApiError> {
    let mut l = links();
    let link = l
        .iter_mut()
        .find(|x| x.token == token)
        .ok_or_else(closed_error)?;
    link.until = Instant::now() + LEASE;
    Ok(Json(
        json!({ "opened": link.opened, "received": link.received }),
    ))
}

pub async fn close(_admin: AdminAuth, Path(token): Path<String>) -> Json<Value> {
    links().retain(|x| x.token != token);
    Json(json!({ "ok": true }))
}

fn closed_error() -> ApiError {
    ApiError::new(
        StatusCode::GONE,
        "Dieser Link ist nicht mehr offen. Bitte den neuen Code an der Fotobox scannen.",
    )
}

/// The place a link is for, as long as its event is still the active one.
async fn target_of(st: &AppState, token: &str) -> Result<Option<Target>, ApiError> {
    let found = links()
        .iter()
        .find(|x| x.token == token)
        .map(|x| (x.target, x.event.clone()));
    let Some((target, event)) = found else {
        return Ok(None);
    };
    Ok((crate::events::active(st).await?.ulid == event).then_some(target))
}

/// `POST /u/{token}`: the phone sends its picture.
pub async fn receive(
    State(st): State<AppState>,
    Path(token): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let target = target_of(&st, &token).await?.ok_or_else(closed_error)?;
    apply(&st, target, "Vom Handy", body.to_vec()).await?;
    if let Some(l) = links().iter_mut().find(|x| x.token == token) {
        l.received += 1;
    }
    Ok(Json(json!({ "ok": true })))
}

/// `GET /u/{token}`: the page behind the QR code.
pub async fn page(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let theme = crate::branding::load_theme(&st).await?;
    let en = crate::options::text(&st, keys::LANGUAGE).await? == "en";
    let headers = [(header::CACHE_CONTROL, "no-store")];
    let head = crate::pages::head(&theme);
    let Some(target) = target_of(&st, &token).await? else {
        let html = crate::export_link::render_closed(&head, en);
        return Ok((StatusCode::NOT_FOUND, headers, Html(html)).into_response());
    };
    if let Some(l) = links().iter_mut().find(|x| x.token == token) {
        l.opened = true;
    }
    let event = crate::events::active(&st).await?.name;
    Ok((headers, Html(render(&head, target, &event, en))).into_response())
}

fn render(head: &str, target: Target, event: &str, en: bool) -> String {
    let t = |de: &'static str, en_text: &'static str| if en { en_text } else { de };
    let hint = match target {
        Target::Logo => t(
            "Am schönsten ist ein PNG mit durchsichtigem Grund.",
            "A PNG with a transparent background looks best.",
        ),
        Target::Frame => t(
            "Ein PNG, das in der Mitte durchsichtig ist.",
            "A PNG that is transparent in the middle.",
        ),
        Target::KioskBg | Target::Background => {
            t("Am besten im Querformat.", "Landscape format works best.")
        }
    };
    let script = include_str!("intake.js")
        .replace(
            "__PNG__",
            if target.transparent() {
                "true"
            } else {
                "false"
            },
        )
        .replace("__SENDING__", t("Wird gesendet …", "Sending …"))
        .replace("__WORKING__", t("Fast fertig …", "Almost done …"))
        .replace(
            "__DONE__",
            t(
                "Fertig! Das Bild ist auf der Fotobox.",
                "Done! The picture is on the photo booth.",
            ),
        )
        .replace(
            "__LOST__",
            t(
                "Keine Verbindung zur Fotobox. Bist du noch in ihrem WLAN?",
                "No connection to the photo booth. Are you still in its WiFi?",
            ),
        )
        .replace(
            "__UNREADABLE__",
            t(
                "Dieses Bild lässt sich nicht öffnen. Bitte ein anderes wählen.",
                "This picture cannot be opened. Please choose another one.",
            ),
        )
        .replace("__AGAIN__", t("Anderes Bild wählen", "Choose another one"));
    format!(
        r##"<!doctype html><html lang="{lang}"><head><title>{title}</title>{head}
<style>
  .pick{{position:relative;display:flex;width:100%;margin-top:8px}}
  .pick input{{position:absolute;inset:0;opacity:0;width:100%;height:100%;cursor:pointer}}
  .pick:focus-within{{outline:3px solid var(--brand);outline-offset:3px}}
  .pick.off{{opacity:.55;pointer-events:none}}
  .shot{{display:none;margin:0 0 20px;padding:12px;border-radius:14px;
    background:repeating-conic-gradient(var(--panel) 0 25%,transparent 0 50%) 0 0/24px 24px}}
  .shot img{{display:block;max-width:100%;max-height:46vh;margin:0 auto;border-radius:6px}}
  .track{{display:none;height:10px;margin-top:20px;border-radius:5px;background:var(--panel);overflow:hidden}}
  .track div{{height:100%;width:0;background:var(--brand);transition:width .2s ease-out}}
  #say{{min-height:1.5em;margin:16px 0 0;font-weight:600;text-wrap:balance}}
</style></head><body><main class="wrap">
  <p class="kicker">{event}</p>
  <h1>{title}</h1>
  <p class="sub">{hint}</p>
  <div class="shot" id="shot"><img id="img" alt=""/></div>
  <label class="btn pick" id="pick"><span id="label">{choose}</span>
    <input type="file" id="file" accept="image/jpeg,image/png,image/webp"/></label>
  <div class="track" id="track"><div id="bar"></div></div>
  <p id="say" role="status" aria-live="polite"></p>
</main><script>{script}</script></body></html>"##,
        lang = t("de", "en"),
        title = target.title(en),
        event = crate::share::html_escape(event),
        choose = t("Bild auswählen", "Choose a picture"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_is_complete_and_escaped() {
        for target in [
            Target::Logo,
            Target::KioskBg,
            Target::Frame,
            Target::Background,
        ] {
            let html = render("", target, "<b>Fest</b>", false);
            assert!(html.contains("&lt;b&gt;Fest"));
            assert!(html.contains(target.title(false)));
            // Every placeholder of the script is filled in.
            assert!(!html.contains("__"));
        }
    }
}
