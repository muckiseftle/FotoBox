//! Guest WiFi: guests scan a WiFi QR code on the kiosk, their phone joins the
//! booth's own hotspot and immediately opens a captive-portal page with the
//! newest photo — no manual network switching, no app, no internet needed.
//!
//! Pieces:
//! * Settings (SSID / password / on-off) live in the database like everything
//!   else. `GET /api/hotspot` is public (the kiosk needs it), the settings
//!   endpoints are admin-only.
//! * On the SnapStation OS `SNAP_HOTSPOT_CONFIG` names a JSON file the server
//!   writes; a root helper (`snapstation-hotspot`, started by a systemd path
//!   unit) turns it into a NetworkManager access point at [`PORTAL_IP`] whose
//!   DNS answers every name with that address, and reports back through
//!   `hotspot-status.json` next to it.
//! * [`captive_portal`] answers requests from hotspot clients that ask for a
//!   foreign host name (the phones' connectivity checks) with a redirect to
//!   `/portal`, so iOS and Android pop up the portal sheet on their own.
//!
//! Without the OS helper the settings still produce a WiFi QR code for an
//! existing network (e.g. a travel router); the portal redirect then simply
//! never triggers.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{ConnectInfo, Path, Query, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use snap_core::models::Photo;
use snap_core::settings::{self, keys};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Address of the booth inside its own hotspot (NetworkManager "shared" mode).
pub const PORTAL_IP: Ipv4Addr = Ipv4Addr::new(10, 42, 0, 1);

/// Default network name for a fresh install.
const DEFAULT_SSID: &str = "SnapStation-Fotos";

/// Config file for the OS hotspot helper (see module docs), if configured.
fn managed_config_file() -> Option<PathBuf> {
    std::env::var_os("SNAP_HOTSPOT_CONFIG")
        .filter(|p| !p.is_empty())
        .map(Into::into)
}

fn status_file(config: &std::path::Path) -> PathBuf {
    config.with_file_name("hotspot-status.json")
}

/// Whether `peer` is a guest device inside the booth's hotspot.
fn is_hotspot_client(peer: IpAddr) -> bool {
    match peer {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            let [pa, pb, pc, _] = PORTAL_IP.octets();
            (a, b, c) == (pa, pb, pc) && v4 != PORTAL_IP
        }
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .is_some_and(|v4| is_hotspot_client(v4.into())),
    }
}

/// Whether a `Host` header names the booth itself (IP literal, `localhost`,
/// an mDNS `.local` name or a bare host name) rather than some internet site.
fn is_own_host(host: &str) -> bool {
    let host = host.trim();
    if host.is_empty() || host.starts_with('[') {
        return true; // missing or IPv6 literal
    }
    let name = match host.rsplit_once(':') {
        Some((n, port)) if port.chars().all(|c| c.is_ascii_digit()) => n,
        _ => host,
    };
    if name.parse::<IpAddr>().is_ok() {
        return true;
    }
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    name == "localhost"
        || name.ends_with(".localhost")
        || name.ends_with(".local")
        || !name.contains('.')
}

/// Captive-portal redirect for hotspot clients asking for foreign hosts.
///
/// Every DNS name resolves to the booth inside the hotspot, so a phone's
/// connectivity check (`captive.apple.com`, `connectivitycheck.gstatic.com`,
/// …) lands here. Answering with a redirect instead of the expected
/// "Success"/204 makes the phone open its portal sheet showing `/portal`, and
/// keeps the network marked as "no internet" so the phone continues to use
/// mobile data for everything else.
pub async fn captive_portal(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let peer = peer_of(&req).filter(|ip| is_hotspot_client(*ip));
    let Some(peer) = peer else {
        return next.run(req).await;
    };
    // Any request from a phone that just joined pairs it with the photo on
    // the kiosk screen (the connectivity check arrives within a second).
    let lease = lease_age(peer);
    let joined = match lease {
        Some(age) => age <= FRESH_LEASE,
        // No lease file readable: a connectivity check marks a (re)join.
        None => is_probe(req.uri().path()),
    };
    let now = Instant::now();
    let (arrived, paired) = {
        let mut p = pairing();
        let arrived = p.seen(peer, now, joined);
        let paired = arrived && p.current(now).is_some_and(|s| s.clients.contains(&peer));
        (arrived, paired)
    };

    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    // For tuning the time until the photo page opens: when did the phone
    // join, when did its first request arrive, and which check was it?
    if arrived {
        let first = format!("{host}{}", req.uri().path());
        tracing::info!(
            "Gäste-WLAN: Handy {peer} meldet sich ({first}), {} s nach dem WLAN-Beitritt",
            lease.map_or("?".to_string(), |l| l.as_secs().to_string())
        );
        let mut log = arrivals();
        if log.len() >= MAX_ARRIVALS {
            log.pop_front();
        }
        log.push_back(Arrival {
            at: chrono::Local::now().format("%H:%M:%S").to_string(),
            ip: peer.to_string(),
            first: first.chars().take(120).collect(),
            lease_to_request: lease.map(|l| l.as_secs_f32()),
            request_to_page: None,
            paired,
            since: Some(now),
        });
    }
    if !is_own_host(host) {
        let port = st.config.bind.port();
        let target = if port == 80 {
            format!("http://{PORTAL_IP}/portal")
        } else {
            format!("http://{PORTAL_IP}:{port}/portal")
        };
        let mut res = (StatusCode::FOUND, "").into_response();
        let h = res.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&target) {
            h.insert(header::LOCATION, v);
        }
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return res;
    }
    next.run(req).await
}

fn peer_of(req: &Request) -> Option<IpAddr> {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip())
}

// ---- Joining: DHCP leases and a timing log -----------------------------------

/// Seconds since `ip` got its DHCP lease, from a dnsmasq lease file
/// (`<expiry> <mac> <ip> <name> <client-id>` per line).
fn lease_age_in(text: &str, ip: IpAddr, now_epoch: u64) -> Option<u64> {
    let want = ip.to_string();
    text.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        let expiry: u64 = f.next()?.parse().ok()?;
        let lease_ip = f.nth(1)?;
        if lease_ip != want || expiry == 0 {
            return None;
        }
        let start = expiry.checked_sub(NM_LEASE_SECS)?;
        now_epoch
            .checked_sub(start)
            .filter(|age| *age <= NM_LEASE_SECS)
    })
}

/// How long ago `ip` joined the hotspot (got its lease), if NetworkManager's
/// lease files are readable.
fn lease_age(ip: IpAddr) -> Option<Duration> {
    let dir = std::env::var_os("SNAP_HOTSPOT_LEASES")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/var/lib/NetworkManager"));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with("dnsmasq-") && name.ends_with(".leases")) {
            return None;
        }
        let text = std::fs::read_to_string(e.path()).ok()?;
        lease_age_in(&text, ip, now).map(Duration::from_secs)
    })
}

/// Paths of the phones' "is there internet?" checks.
fn is_probe(path: &str) -> bool {
    matches!(
        path,
        "/hotspot-detect.html"
            | "/library/test/success.html"
            | "/generate_204"
            | "/gen_204"
            | "/connecttest.txt"
            | "/ncsi.txt"
            | "/success.txt"
            | "/canonical.html"
            | "/check_network_status.txt"
    )
}

/// One phone joining the guest WiFi, for the admin's timing check.
#[derive(Clone, Serialize)]
pub struct Arrival {
    /// Local time of the phone's first request.
    at: String,
    ip: String,
    /// The first request (host + path), e.g. the iPhone's connectivity check.
    first: String,
    /// Seconds from the DHCP lease (joining) to the first request.
    lease_to_request: Option<f32>,
    /// Seconds from the first request to the photo page.
    request_to_page: Option<f32>,
    /// Paired with the photo on the kiosk.
    paired: bool,
    #[serde(skip)]
    since: Option<Instant>,
}

static ARRIVALS: Mutex<std::collections::VecDeque<Arrival>> =
    Mutex::new(std::collections::VecDeque::new());
const MAX_ARRIVALS: usize = 20;

fn arrivals() -> std::sync::MutexGuard<'static, std::collections::VecDeque<Arrival>> {
    ARRIVALS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The photo page reached a phone: note how long that took after arriving.
fn page_shown(ip: IpAddr) {
    let ip = ip.to_string();
    if let Some(a) = arrivals()
        .iter_mut()
        .rev()
        .find(|a| a.ip == ip && a.request_to_page.is_none())
    {
        if let Some(t) = a.since {
            a.request_to_page = Some(t.elapsed().as_secs_f32());
        }
    }
}

/// `GET /api/hotspot/arrivals` (admin): the last phones that joined, newest first.
pub async fn arrival_log(_admin: AdminAuth) -> Json<Value> {
    let list: Vec<Arrival> = arrivals().iter().rev().cloned().collect();
    Json(json!({ "arrivals": list }))
}

// ---- Pairing: which phone gets which photo ---------------------------------
//
// The kiosk shows the WiFi QR code next to a fresh photo. The phone that joins
// the hotspot while that photo is on screen is paired with it: its portal page
// then shows exactly that photo, and the kiosk can tell the guest "connected".
// Several phones may pair with one photo (group shots). Phones that are
// already connected get a "new photo – is it yours?" prompt on the portal
// page instead, so idle phones never receive other people's photos silently.

/// How long a new photo stays "on screen" for pairing.
const SHOW_WINDOW: Duration = Duration::from_secs(180);
/// A phone silent for this long counts as newly arrived when it shows up again.
const ARRIVAL_GAP: Duration = Duration::from_secs(180);
/// A DHCP lease this young means the phone has just joined the WiFi.
const FRESH_LEASE: Duration = Duration::from_secs(60);
/// One join counts once, however many requests follow it.
const REJOIN_MIN: Duration = Duration::from_secs(30);
/// Lease time NetworkManager gives in its shared (hotspot) mode.
const NM_LEASE_SECS: u64 = 3600;
const MAX_CLIENTS: usize = 512;
const MAX_PHOTOS_PER_CLIENT: usize = 50;

struct Showing {
    token: String,
    since: Instant,
    clients: Vec<IpAddr>,
}

struct Client {
    ip: IpAddr,
    last_seen: Instant,
    arrived_at: Instant,
    photos: Vec<String>,
}

struct Pairing {
    showing: Option<Showing>,
    clients: Vec<Client>,
}

static PAIRING: Mutex<Pairing> = Mutex::new(Pairing {
    showing: None,
    clients: Vec::new(),
});

fn pairing() -> std::sync::MutexGuard<'static, Pairing> {
    PAIRING.lock().unwrap_or_else(|e| e.into_inner())
}

impl Pairing {
    fn current(&self, now: Instant) -> Option<&Showing> {
        self.showing
            .as_ref()
            .filter(|s| now.duration_since(s.since) < SHOW_WINDOW)
    }

    fn photo_taken(&mut self, token: &str, now: Instant) {
        self.showing = Some(Showing {
            token: token.to_string(),
            since: now,
            clients: Vec::new(),
        });
    }

    /// Note a request from `ip`; a newly arrived phone is paired with the
    /// photo on screen. `joined`: the phone has just joined the WiFi (fresh
    /// DHCP lease) – then it counts as arrived even if it was here a moment
    /// ago (guests leave and rejoin; testers do it all the time). Returns
    /// whether the phone (re)arrived.
    fn seen(&mut self, ip: IpAddr, now: Instant, joined: bool) -> bool {
        let arrived = match self.clients.iter_mut().find(|c| c.ip == ip) {
            Some(c) => {
                let gap = now.duration_since(c.last_seen) >= ARRIVAL_GAP;
                let rejoined = joined && now.duration_since(c.arrived_at) >= REJOIN_MIN;
                c.last_seen = now;
                if gap || rejoined {
                    c.arrived_at = now;
                }
                gap || rejoined
            }
            None => {
                if self.clients.len() >= MAX_CLIENTS {
                    // Forget the longest-silent phone.
                    if let Some(i) =
                        (0..self.clients.len()).min_by_key(|&i| self.clients[i].last_seen)
                    {
                        self.clients.swap_remove(i);
                    }
                }
                self.clients.push(Client {
                    ip,
                    last_seen: now,
                    arrived_at: now,
                    photos: Vec::new(),
                });
                true
            }
        };
        if arrived {
            self.claim(ip, now);
        }
        arrived
    }

    /// Pair `ip` with the photo on screen. Returns whether there was one.
    fn claim(&mut self, ip: IpAddr, now: Instant) -> bool {
        let Some(token) = self.current(now).map(|s| s.token.clone()) else {
            return false;
        };
        if let Some(s) = self.showing.as_mut() {
            if !s.clients.contains(&ip) {
                s.clients.push(ip);
            }
        }
        if let Some(c) = self.clients.iter_mut().find(|c| c.ip == ip) {
            c.photos.retain(|t| *t != token);
            c.photos.insert(0, token);
            c.photos.truncate(MAX_PHOTOS_PER_CLIENT);
        }
        true
    }

    fn photos_of(&self, ip: IpAddr) -> Vec<String> {
        self.clients
            .iter()
            .find(|c| c.ip == ip)
            .map(|c| c.photos.clone())
            .unwrap_or_default()
    }
}

/// Called after every capture / collage: this photo is now on the kiosk.
pub(crate) fn photo_taken(token: &str) {
    pairing().photo_taken(token, Instant::now());
}

#[derive(Deserialize)]
pub struct PairingQuery {
    token: String,
}

/// Public, polled by the kiosk's result screen: how many phones have picked
/// up this photo so far.
pub async fn pairing_status(Query(q): Query<PairingQuery>) -> Json<Value> {
    let p = pairing();
    let devices = p
        .current(Instant::now())
        .filter(|s| s.token == q.token)
        .map_or(0, |s| s.clients.len());
    Json(json!({ "devices": devices }))
}

// ---- Settings --------------------------------------------------------------

struct Stored {
    enabled: bool,
    ssid: String,
    password: String,
}

async fn load(st: &AppState) -> Result<Stored, ApiError> {
    let password = match settings::get(&st.db, keys::HOTSPOT_PASSWORD).await? {
        Some(p) => p,
        None => {
            // First use: pick a random password once so the default is secure.
            let p = snap_core::ids::new_wifi_password();
            settings::set(&st.db, keys::HOTSPOT_PASSWORD, &p).await?;
            p
        }
    };
    Ok(Stored {
        enabled: settings::get_or(&st.db, keys::HOTSPOT_ENABLED, "false").await? == "true",
        ssid: settings::get_or(&st.db, keys::HOTSPOT_SSID, DEFAULT_SSID).await?,
        password,
    })
}

#[derive(Deserialize, Default)]
struct HelperStatus {
    #[serde(default)]
    state: String,
    #[serde(default)]
    message: String,
}

/// Current state: `off`, `manual` (QR only, no OS helper), or — on the OS —
/// `pending`, `active` or `error` as reported by the helper.
async fn current_state(enabled: bool) -> (String, String) {
    if !enabled {
        return ("off".into(), String::new());
    }
    let Some(cfg) = managed_config_file() else {
        return ("manual".into(), String::new());
    };
    match tokio::fs::read(status_file(&cfg)).await {
        Ok(bytes) => {
            let s: HelperStatus = serde_json::from_slice(&bytes).unwrap_or_default();
            let state = match s.state.as_str() {
                "active" | "error" => s.state,
                _ => "pending".to_string(),
            };
            (state, s.message)
        }
        Err(_) => ("pending".into(), String::new()),
    }
}

#[derive(Serialize)]
pub struct HotspotInfo {
    enabled: bool,
    ssid: String,
    /// Whether the network has a password (WPA2) or is open.
    secured: bool,
    /// Whether the OS creates the network itself (SnapStation OS).
    managed: bool,
    state: String,
    message: String,
    /// Address guests reach the booth at while the hotspot is active.
    host: String,
}

async fn info(st: &AppState) -> Result<(HotspotInfo, String), ApiError> {
    let s = load(st).await?;
    let (state, message) = current_state(s.enabled).await;
    let host = if state == "active" {
        PORTAL_IP.to_string()
    } else {
        String::new()
    };
    Ok((
        HotspotInfo {
            enabled: s.enabled,
            ssid: s.ssid,
            secured: !s.password.is_empty(),
            managed: managed_config_file().is_some(),
            state,
            message,
            host,
        },
        s.password,
    ))
}

/// Public: the kiosk needs to know whether to show the WiFi QR code.
pub async fn get_hotspot(State(st): State<AppState>) -> Result<Json<HotspotInfo>, ApiError> {
    Ok(Json(info(&st).await?.0))
}

#[derive(Serialize)]
pub struct HotspotSettings {
    #[serde(flatten)]
    info: HotspotInfo,
    password: String,
}

pub async fn get_settings(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<HotspotSettings>, ApiError> {
    let (info, password) = info(&st).await?;
    Ok(Json(HotspotSettings { info, password }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHotspot {
    enabled: bool,
    ssid: String,
    /// Empty = open network.
    password: String,
    /// The WiFi card does AirDrop instead (SnapStation-OS only).
    #[serde(default)]
    airdrop: bool,
    #[serde(default)]
    airdrop_name: Option<String>,
}

fn validate(ssid: &str, password: &str) -> Result<(), ApiError> {
    if ssid.is_empty() || ssid.len() > 32 {
        return Err(ApiError::bad_request(
            "Der WLAN-Name muss 1 bis 32 Zeichen lang sein.",
        ));
    }
    if ssid.chars().any(char::is_control) {
        return Err(ApiError::bad_request(
            "Der WLAN-Name enthält ungültige Zeichen.",
        ));
    }
    if !password.is_empty()
        && (password.len() < 8
            || password.len() > 63
            || !password.chars().all(|c| c.is_ascii_graphic() || c == ' '))
    {
        return Err(ApiError::bad_request(
            "Das Passwort braucht 8 bis 63 Zeichen (ohne Umlaute) – oder leer lassen für ein offenes WLAN.",
        ));
    }
    Ok(())
}

pub async fn set_hotspot(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<SetHotspot>,
) -> Result<Json<Value>, ApiError> {
    let ssid = req.ssid.trim();
    validate(ssid, &req.password)?;
    if req.enabled && req.airdrop && crate::wifi::card_count().await < 2 {
        return Err(ApiError::bad_request(
            "Gäste-WLAN und AirDrop gleichzeitig brauchen zwei WLAN-Karten (z. B. einen USB-Stick dazu).",
        ));
    }
    if req.airdrop && !crate::airdrop::available() {
        return Err(ApiError::bad_request(
            "AirDrop gibt es nur auf dem SnapStation-OS (Paket snapstation-airdrop).",
        ));
    }
    let airdrop_name = match req.airdrop_name.as_deref() {
        Some(n) => Some(crate::airdrop::valid_name(n)?),
        None => None,
    };
    settings::set(
        &st.db,
        keys::HOTSPOT_ENABLED,
        if req.enabled { "true" } else { "false" },
    )
    .await?;
    settings::set(&st.db, keys::HOTSPOT_SSID, ssid).await?;
    settings::set(&st.db, keys::HOTSPOT_PASSWORD, &req.password).await?;
    settings::set(
        &st.db,
        keys::AIRDROP_ENABLED,
        if req.airdrop { "true" } else { "false" },
    )
    .await?;
    if let Some(name) = &airdrop_name {
        settings::set(&st.db, keys::AIRDROP_NAME, name).await?;
    }

    push_helper_config(&st).await?;
    crate::airdrop::settings_changed();
    Ok(Json(json!({ "ok": true })))
}

/// Hand the stored settings to the root helper (SnapStation-OS only): drop
/// the stale status, then replace the config atomically (the systemd path
/// unit fires on the rename).
pub(crate) async fn push_helper_config(st: &AppState) -> Result<(), ApiError> {
    let Some(cfg) = managed_config_file() else {
        return Ok(());
    };
    let s = load(st).await?;
    let airdrop = settings::get_or(&st.db, keys::AIRDROP_ENABLED, "false").await? == "true";
    let body = serde_json::to_vec_pretty(&json!({
        "enabled": s.enabled,
        "airdrop": airdrop,
        "ssid": s.ssid,
        "password": s.password,
        "hotspot_iface": settings::get_or(&st.db, keys::HOTSPOT_IFACE, "").await?,
        "airdrop_iface": settings::get_or(&st.db, keys::AIRDROP_IFACE, "").await?,
    }))
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    crate::airdrop::clear_radio_status().await;
    let _ = tokio::fs::remove_file(status_file(&cfg)).await;
    let tmp = cfg.with_extension("json.tmp");
    tokio::fs::write(&tmp, body).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).await?;
    }
    tokio::fs::rename(&tmp, &cfg).await?;
    Ok(())
}

// ---- WiFi QR code ----------------------------------------------------------

/// Escape a value for the `WIFI:` QR payload (`\ ; , : "` are special).
fn wifi_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The de-facto standard WiFi QR payload understood by the iOS and Android
/// camera apps.
fn wifi_payload(ssid: &str, password: &str) -> String {
    if password.is_empty() {
        format!("WIFI:T:nopass;S:{};;", wifi_escape(ssid))
    } else {
        format!(
            "WIFI:T:WPA;S:{};P:{};;",
            wifi_escape(ssid),
            wifi_escape(password)
        )
    }
}

/// Public PNG QR code that joins the guest WiFi.
pub async fn qr(State(st): State<AppState>) -> Result<Response, ApiError> {
    let s = load(&st).await?;
    if !s.enabled || s.ssid.is_empty() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "Gäste-WLAN ist ausgeschaltet",
        ));
    }
    let payload = wifi_payload(&s.ssid, &s.password);
    let png = tokio::task::spawn_blocking(move || crate::share::render_qr(&payload, None))
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        png,
    )
        .into_response())
}

// ---- Portal page -----------------------------------------------------------

/// Polled by the portal page: a photo on the kiosk that this phone has not
/// picked up yet (→ "new photo – is it yours?").
pub async fn portal_latest(req: Request) -> Response {
    let offer = peer_of(&req).and_then(|ip| {
        let p = pairing();
        let s = p.current(Instant::now())?;
        (!s.clients.contains(&ip)).then(|| s.token.clone())
    });
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "offer": offer })),
    )
        .into_response()
}

/// "Yes, that's my photo": pair this phone with the photo on the kiosk.
pub async fn portal_claim(req: Request) -> Json<Value> {
    let ok = peer_of(&req).is_some_and(|ip| pairing().claim(ip, Instant::now()));
    Json(json!({ "ok": ok }))
}

/// Download a photo as an attachment (lets Android's portal browser save it).
pub async fn portal_download(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let photo = Photo::by_token(&st.db, &token).await?;
    let bytes = tokio::fs::read(st.config.photos_dir.join(&photo.original_path))
        .await
        .map_err(|_| ApiError::new(StatusCode::NOT_FOUND, "Bilddatei fehlt"))?;
    let name: String = token.chars().take(8).collect();
    let disposition = format!("attachment; filename=\"snapstation-{name}.jpg\"");
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        bytes,
    )
        .into_response())
}

/// Readable text colour (near-black or white) on top of a hex accent colour.
fn on_color(hex: &str) -> &'static str {
    let h = hex.trim_start_matches('#');
    let ch = |i: usize| {
        h.get(i..i + 2)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .map(|v| {
                let c = f64::from(v) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })
    };
    match (ch(0), ch(2), ch(4)) {
        (Some(r), Some(g), Some(b)) => {
            let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            // Contrast against near-black (#04121c ≈ 0.006) vs. white.
            if (l + 0.05) / 0.056 >= 1.05 / (l + 0.05) {
                "#04121c"
            } else {
                "#ffffff"
            }
        }
        _ => "#04121c",
    }
}

fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub async fn portal_page(State(st): State<AppState>, req: Request) -> Result<Response, ApiError> {
    let theme = crate::branding::load_theme(&st).await?;
    let event = settings::get_or(&st.db, keys::EVENT_NAME, "SnapStation").await?;
    let lang = settings::get_or(&st.db, keys::LANGUAGE, "de").await?;
    let gallery = settings::get_or(&st.db, keys::KIOSK_SHOW_GALLERY, "true").await? == "true";

    if let Some(ip) = peer_of(&req) {
        page_shown(ip);
    }
    // This phone's own photos first (skip ones deleted meanwhile).
    let tokens = peer_of(&req)
        .map(|ip| pairing().photos_of(ip))
        .unwrap_or_default();
    let mut mine = Vec::new();
    for t in tokens {
        if let Ok(p) = Photo::by_token(&st.db, &t).await {
            mine.push(p);
        }
    }
    let active = crate::events::active(&st).await?;
    let recent = Photo::list_event(&st.db, active.id, if gallery { 25 } else { 1 }, 0).await?;
    let others: Vec<Photo> = recent
        .into_iter()
        .filter(|p| !mine.iter().any(|m| m.token == p.token))
        .collect();

    let brand = if valid_hex(&theme.primary) {
        theme.primary
    } else {
        "#0ea5e9".to_string()
    };
    let html = render_portal(&PortalView {
        event: &event,
        en: lang == "en",
        brand: &brand,
        mine: &mine,
        others: if gallery { &others } else { &[] },
        fallback: others.first(),
    });
    Ok(([(header::CACHE_CONTROL, "no-store")], Html(html)).into_response())
}

struct PortalView<'a> {
    event: &'a str,
    en: bool,
    brand: &'a str,
    /// Photos paired with this phone, newest first.
    mine: &'a [Photo],
    /// Recent photos of the event (empty when the gallery is switched off).
    others: &'a [Photo],
    /// Shown big when this phone has no paired photo yet.
    fallback: Option<&'a Photo>,
}

fn render_portal(v: &PortalView) -> String {
    let esc = crate::share::html_escape;
    let event = esc(v.event);
    let t = |de: &'static str, en: &'static str| if v.en { en } else { de };
    let lang = t("de", "en");
    let brand = v.brand;
    let on_brand = on_color(brand);

    let thumbs = |list: &[&Photo]| -> String {
        list.iter()
            .map(|p| {
                let tok = esc(&p.token);
                format!(
                    r#"<a href="/d/{tok}"><img src="/p/{tok}/thumb" alt="" loading="lazy"/></a>"#
                )
            })
            .collect()
    };

    let (hero, hero_label) = match v.mine.first() {
        Some(p) => (Some(p), t("Dein Foto", "Your photo")),
        None => (v.fallback, t("Neuestes Foto", "Newest photo")),
    };
    let main = match hero {
        Some(p) => {
            let tok = esc(&p.token);
            format!(
                r#"<p class="kicker">{hero_label}</p>
  <img id="hero" class="photo" src="/p/{tok}/thumb" alt="{hero_label}"/>
  <div class="actions">
    <button id="save" class="btn" type="button" data-token="{tok}">{l_save}</button>
    <a class="btn ghost" href="/portal/download/{tok}">{l_download}</a>
  </div>
  <p class="hint">{l_hint}</p>"#,
                l_save = t("Foto speichern", "Save photo"),
                l_download = t("Herunterladen", "Download"),
                l_hint = t(
                    "Klappt das Speichern nicht? Foto lange gedrückt halten und „Zu Fotos hinzufügen“ bzw. „Bild herunterladen“ wählen.",
                    "Saving doesn't work? Press and hold the photo, then choose “Save to Photos” or “Download image”."
                ),
            )
        }
        None => format!(
            r#"<div class="empty"><p class="kicker">{}</p><p>{}</p></div>"#,
            t("Noch keine Fotos", "No photos yet"),
            t(
                "Mach ein Foto an der Fotobox – es erscheint hier automatisch.",
                "Take a photo at the booth – it will show up here automatically."
            )
        ),
    };

    let hero_token = hero.map(|p| p.token.as_str()).unwrap_or("");
    let more_mine: Vec<&Photo> = v.mine.iter().filter(|p| p.token != hero_token).collect();
    let more_others: Vec<&Photo> = v.others.iter().filter(|p| p.token != hero_token).collect();
    let mut more = String::new();
    if !more_mine.is_empty() {
        more += &format!(
            r#"<h2>{}</h2><div class="grid">{}</div>"#,
            t("Deine weiteren Fotos", "More of your photos"),
            thumbs(&more_mine)
        );
    }
    if !more_others.is_empty() {
        more += &format!(
            r#"<h2>{}</h2><div class="grid">{}</div>"#,
            t("Alle Fotos der Feier", "All photos of the event"),
            thumbs(&more_others)
        );
    }

    format!(
        r##"<!doctype html><html lang="{lang}"><head>
<meta charset="utf-8"/><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"/>
<meta name="color-scheme" content="dark"/>
<title>{event}</title>
<style>
  :root{{color-scheme:dark;--brand:{brand};--on-brand:{on_brand}}}
  *{{box-sizing:border-box}}
  body{{margin:0;background:#0b0f17;color:#e5e7eb;font:16px/1.5 system-ui,-apple-system,sans-serif;text-align:center;
    -webkit-tap-highlight-color:transparent}}
  .wrap{{max-width:560px;margin:0 auto;padding:max(20px,env(safe-area-inset-top)) max(16px,env(safe-area-inset-right))
    max(96px,env(safe-area-inset-bottom)) max(16px,env(safe-area-inset-left))}}
  h1{{font-size:1.25rem;margin:4px 0 16px;text-wrap:balance}}
  h2{{font-size:1rem;margin:32px 0 12px;color:#cbd5e1}}
  .kicker{{margin:0 0 10px;font-weight:600;color:#cbd5e1}}
  img.photo{{display:block;width:100%;border-radius:16px;box-shadow:0 10px 40px rgb(0 0 0/.5);
    -webkit-touch-callout:default;user-select:auto}}
  .actions{{display:flex;gap:10px;justify-content:center;flex-wrap:wrap;margin-top:16px}}
  .btn{{display:inline-flex;align-items:center;justify-content:center;min-height:48px;padding:12px 22px;border:0;
    border-radius:12px;background:var(--brand);color:var(--on-brand);font:600 1rem system-ui,sans-serif;
    text-decoration:none;cursor:pointer;transition:scale .15s ease-out;-webkit-user-select:none;user-select:none}}
  .btn:active{{scale:.96}}
  .btn.ghost{{background:#1e293b;color:#f1f5f9;font-weight:500}}
  .btn:focus-visible{{outline:2px solid var(--brand);outline-offset:3px}}
  .hint{{color:#94a3b8;font-size:.875rem;margin:14px auto 0;max-width:34ch;text-wrap:pretty}}
  .grid{{display:grid;grid-template-columns:repeat(3,1fr);gap:6px}}
  .grid a{{display:block;aspect-ratio:1;border-radius:10px;overflow:hidden;background:#111827}}
  .grid img{{width:100%;height:100%;object-fit:cover;display:block}}
  .empty{{padding:48px 8px;color:#94a3b8}}
  #offer{{position:fixed;left:12px;right:12px;bottom:max(12px,env(safe-area-inset-bottom));max-width:536px;margin:0 auto;
    display:none;align-items:center;gap:12px;padding:10px 10px 10px 16px;border-radius:16px;background:#1e293b;
    box-shadow:0 10px 40px rgb(0 0 0/.6);text-align:left;animation:up .25s cubic-bezier(.23,1,.32,1)}}
  #offer p{{flex:1;margin:0;font-weight:600}}
  @keyframes up{{from{{translate:0 16px;opacity:0}}}}
  .note{{margin-top:36px;color:#64748b;font-size:.8125rem;text-wrap:pretty}}
  .sr{{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}}
  @media (prefers-reduced-motion:reduce){{.btn{{transition:none}}#offer{{animation:none}}}}
</style></head><body><main class="wrap">
  <h1>{event}</h1>
  {main}
  {more}
  <p class="note">{l_note}</p>
</main>
<div id="offer" role="status" aria-live="polite"><p>{l_offer}</p><button id="take" class="btn" type="button">{l_take}</button></div>
<script>
(function(){{
  var save=document.getElementById('save');
  if(save){{
    var tok=save.getAttribute('data-token'),file=null;
    // Load the photo right away: iOS only opens the share sheet ("Save
    // Image" puts it straight into Photos) when share() runs in the tap itself.
    // The page shows the small preview at once; the full photo follows in
    // the background (one download for both the picture and saving).
    fetch('/p/'+tok).then(function(r){{return r.blob();}}).then(function(b){{
      file=new File([b],'snapstation-'+tok.slice(0,8)+'.jpg',{{type:b.type||'image/jpeg'}});
      var hero=document.getElementById('hero');
      if(hero)hero.src=URL.createObjectURL(b);
    }}).catch(function(){{}});
    var canShare=function(){{return !!(file&&navigator.canShare&&navigator.canShare({{files:[file]}}));}};
    save.addEventListener('click',function(){{
      if(canShare()){{
        navigator.share({{files:[file]}}).catch(function(e){{
          if(!e||e.name!=='AbortError')location.href='/portal/download/'+tok;
        }});
        return;
      }}
      location.href='/portal/download/'+tok;
    }});
  }}
  var offer=document.getElementById('offer');
  document.getElementById('take').addEventListener('click',async function(){{
    try{{await fetch('/portal/claim',{{method:'POST'}});}}catch(e){{}}
    location.reload();
  }});
  async function poll(){{
    try{{
      var r=await fetch('/portal/latest',{{cache:'no-store'}});var d=await r.json();
      offer.style.display=d.offer?'flex':'none';
    }}catch(e){{}}
  }}
  setInterval(poll,2000);
}})();
</script>
</body></html>"##,
        l_note = t(
            "Dieses WLAN hat kein Internet – es ist nur für die Fotos da. Danach einfach wieder trennen.",
            "This WiFi has no internet – it's only for the photos. Just disconnect afterwards."
        ),
        l_offer = t("Neues Foto an der Fotobox – ist es deins?", "New photo at the booth – is it yours?"),
        l_take = t("Ja, zeigen", "Yes, show it"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_payload_escapes_special_chars() {
        assert_eq!(
            wifi_payload("Foto;Box", r#"a:b\c"d,e"#),
            r#"WIFI:T:WPA;S:Foto\;Box;P:a\:b\\c\"d\,e;;"#
        );
        assert_eq!(wifi_payload("Open", ""), "WIFI:T:nopass;S:Open;;");
    }

    #[test]
    fn hotspot_clients_are_detected() {
        assert!(is_hotspot_client("10.42.0.23".parse().unwrap()));
        assert!(is_hotspot_client("::ffff:10.42.0.23".parse().unwrap()));
        assert!(!is_hotspot_client("10.42.0.1".parse().unwrap()));
        assert!(!is_hotspot_client("192.168.1.20".parse().unwrap()));
        assert!(!is_hotspot_client("127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn own_hosts_are_not_redirected() {
        for h in [
            "10.42.0.1",
            "10.42.0.1:80",
            "[::1]:8080",
            "localhost:5173",
            "snapstation",
            "snapstation.local",
            "",
        ] {
            assert!(is_own_host(h), "{h}");
        }
        for h in [
            "captive.apple.com",
            "connectivitycheck.gstatic.com",
            "www.msftconnecttest.com:80",
            "detectportal.firefox.com.",
        ] {
            assert!(!is_own_host(h), "{h}");
        }
    }

    #[test]
    fn validation() {
        assert!(validate("SnapStation", "geheim123").is_ok());
        assert!(validate("SnapStation", "").is_ok());
        assert!(validate("", "geheim123").is_err());
        assert!(validate("SnapStation", "kurz").is_err());
        assert!(validate("SnapStation", "läuftnicht").is_err());
        assert!(validate(&"x".repeat(33), "").is_err());
    }

    #[test]
    fn pairing_follows_the_kiosk() {
        let mut p = Pairing {
            showing: None,
            clients: Vec::new(),
        };
        let t0 = Instant::now();
        let idle: IpAddr = "10.42.0.10".parse().unwrap();
        let guest: IpAddr = "10.42.0.11".parse().unwrap();
        let friend: IpAddr = "10.42.0.12".parse().unwrap();

        p.seen(idle, t0, true); // already connected, nothing on screen yet
        p.photo_taken("A", t0 + Duration::from_secs(1));
        p.seen(idle, t0 + Duration::from_secs(2), false); // still idle → not paired
        p.seen(guest, t0 + Duration::from_secs(8), true); // joins → paired
        p.seen(guest, t0 + Duration::from_secs(9), true);
        p.seen(friend, t0 + Duration::from_secs(12), true); // group shot → paired too
        assert_eq!(p.photos_of(idle), Vec::<String>::new());
        assert_eq!(p.photos_of(guest), vec!["A"]);
        assert_eq!(p.photos_of(friend), vec!["A"]);
        assert_eq!(p.current(t0).map(|s| s.clients.len()), Some(2));

        // The idle phone explicitly accepts the offer.
        assert!(p.claim(idle, t0 + Duration::from_secs(20)));
        assert_eq!(p.photos_of(idle), vec!["A"]);

        // Next photo: newest first; nothing is paired after the window.
        p.photo_taken("B", t0 + Duration::from_secs(30));
        assert!(p.claim(guest, t0 + Duration::from_secs(31)));
        assert_eq!(p.photos_of(guest), vec!["B", "A"]);
        assert!(!p.claim(friend, t0 + Duration::from_secs(30) + SHOW_WINDOW));
    }

    #[test]
    fn rejoining_counts_as_arrival() {
        let mut p = Pairing {
            showing: None,
            clients: Vec::new(),
        };
        let t0 = Instant::now();
        let phone: IpAddr = "10.42.0.20".parse().unwrap();
        assert!(p.seen(phone, t0, true));
        p.photo_taken("A", t0 + Duration::from_secs(40));
        // Still connected, just using the page: no new pairing.
        assert!(!p.seen(phone, t0 + Duration::from_secs(45), false));
        assert_eq!(p.photos_of(phone), Vec::<String>::new());
        // Left and joined again a minute later (fresh lease): paired at once.
        assert!(p.seen(phone, t0 + Duration::from_secs(60), true));
        assert_eq!(p.photos_of(phone), vec!["A"]);
        // More requests from the same join do not count again.
        assert!(!p.seen(phone, t0 + Duration::from_secs(62), true));
    }

    #[test]
    fn lease_age_from_dnsmasq_file() {
        let ip: IpAddr = "10.42.0.23".parse().unwrap();
        let text = "1767000000 aa:bb:cc:dd:ee:01 10.42.0.22 * 01:aa\n\
                    1767003590 aa:bb:cc:dd:ee:02 10.42.0.23 iPhone 01:bb\n";
        // Lease started at 1767003590 - 3600 = 1766999990.
        assert_eq!(lease_age_in(text, ip, 1766999995), Some(5));
        assert_eq!(
            lease_age_in(text, "10.42.0.99".parse().unwrap(), 1766999995),
            None
        );
        assert_eq!(lease_age_in("garbage\n", ip, 1), None);
    }

    #[test]
    fn contrast_colour() {
        assert_eq!(on_color("#0ea5e9"), "#04121c");
        assert_eq!(on_color("#1e3a8a"), "#ffffff");
    }
}
