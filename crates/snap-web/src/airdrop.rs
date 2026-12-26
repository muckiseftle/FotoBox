//! AirDrop on SnapStation-OS: the booth sends a photo straight to an iPhone
//! nearby, without the phone joining any network.
//!
//! The pieces come from the separate package `snapstation-airdrop` (GPL, see
//! `third_party/`):
//! - the root helper starts the radio (`snapstation-airdrop.service`), which
//!   turns the WiFi card into an AWDL link `awdl0` and switches Bluetooth on;
//! - this module runs the AirDrop engine from that package as a child process
//!   in send-only mode (receiving is switched on per window) and talks to it
//!   in JSON lines over stdin/stdout. It is
//!   never linked into SnapStation.
//!
//! The other way round, a phone can send one picture for the design while the
//! admin has the window for it open ([`receive`]): only then does the engine
//! listen, and the picture is used only after the admin has seen it.
//!
//! Only the kiosk on the box itself (loopback) or a logged-in admin may look
//! for devices or send: guests in the LAN or the guest WiFi never see the
//! names of phones nearby, and nothing can make the booth send a file that is
//! not one of its photos.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{ConnectInfo, FromRef, FromRequestParts, State};
use axum::http::{header, request::Parts, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use snap_core::models::Photo;
use snap_core::settings::{self, keys};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, Notify};

/// Name the iPhone shows as sender when nothing else is set.
pub const DEFAULT_NAME: &str = "Fotobox";
/// The engine announces itself as a Mac (iPhones show a laptop icon).
const MODEL: &str = "MacBookPro18,3";
/// Longest name AirDrop shows (the engine refuses longer ones).
const MAX_NAME_CHARS: usize = 63;
/// The kiosk renews its search while the AirDrop sheet is open.
const LOOK_LEASE: Duration = Duration::from_secs(45);
/// A send that hears nothing for this long counts as over.
const SEND_STALE: Duration = Duration::from_secs(300);
/// The same while the phone still asks its owner; the engine itself gives up
/// after two minutes and a few retries.
const ASK_STALE: Duration = Duration::from_secs(180);
const MAX_PEERS: usize = 32;
const TICK: Duration = Duration::from_secs(2);
/// iPhones answer the Bluetooth wake-up within 3 to 5 s. Nobody after this
/// long: they meet on the other 5 GHz channel (44 or 149, by country).
const HOP_AFTER: Duration = Duration::from_secs(9);
/// Channel changes per search; afterwards the search stays where it is.
const MAX_HOPS: u8 = 4;
/// The link is down for a moment while the radio changes channel.
const HOP_GRACE: Duration = Duration::from_secs(12);
/// Someone still has to find the picture on the phone and open "Share", so
/// waiting for a sender is slower to try the other channel.
const HOP_AFTER_RECEIVING: Duration = Duration::from_secs(20);
/// The radio's own state (what it hears), only reachable on the box itself.
const RADIO_API: &str = "127.0.0.1:9930";

/// The engine binary, if this is SnapStation-OS with the AirDrop package.
fn engine_path() -> Option<PathBuf> {
    let p: PathBuf = std::env::var_os("SNAP_AIRDROP_ENGINE")
        .filter(|p| !p.is_empty())?
        .into();
    p.is_file().then_some(p)
}

/// Status the radio service writes (next to the helper config).
fn radio_status_file() -> Option<PathBuf> {
    let cfg: PathBuf = std::env::var_os("SNAP_HOTSPOT_CONFIG")
        .filter(|p| !p.is_empty())?
        .into();
    Some(cfg.with_file_name("airdrop-status.json"))
}

/// Whether AirDrop can be offered at all: the OS helper and the engine exist.
pub fn available() -> bool {
    radio_status_file().is_some() && engine_path().is_some()
}

/// Forget the radio's last state when the admin changes the mode, so the
/// next state shown is the radio's answer to the new settings.
pub(crate) async fn clear_radio_status() {
    if let Some(f) = radio_status_file() {
        let _ = tokio::fs::remove_file(f).await;
    }
}

/// The card the AirDrop radio runs on (from its status file), if any.
pub(crate) async fn radio_iface() -> Option<String> {
    #[derive(Deserialize)]
    struct Iface {
        #[serde(default)]
        iface: String,
        #[serde(default)]
        state: String,
    }
    let bytes = tokio::fs::read(radio_status_file()?).await.ok()?;
    let s: Iface = serde_json::from_slice(&bytes).ok()?;
    (s.state != "off" && !s.iface.is_empty()).then_some(s.iface)
}

/// What the radio is asked to do or remember, next to its status file.
fn radio_file(name: &str) -> Option<PathBuf> {
    radio_status_file().map(|f| f.with_file_name(name))
}

/// Read one JSON document from the radio's local state server.
async fn radio_api(path: &str) -> Option<Value> {
    let ask = async {
        let mut c = tokio::net::TcpStream::connect(RADIO_API).await.ok()?;
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        c.write_all(req.as_bytes()).await.ok()?;
        let mut buf = Vec::new();
        c.take(256 * 1024).read_to_end(&mut buf).await.ok()?;
        let body = buf.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
        serde_json::from_slice(&buf[body..]).ok()
    };
    tokio::time::timeout(Duration::from_secs(1), ask)
        .await
        .ok()?
}

/// Validate the sender name the iPhone shows.
pub(crate) fn valid_name(name: &str) -> Result<String, ApiError> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::bad_request(format!(
            "Der AirDrop-Name muss 1 bis {MAX_NAME_CHARS} Zeichen lang sein."
        )));
    }
    if n.chars()
        .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
    {
        return Err(ApiError::bad_request(
            "Der AirDrop-Name enthält ungültige Zeichen.",
        ));
    }
    Ok(n.to_string())
}

pub(crate) struct Stored {
    pub enabled: bool,
    pub name: String,
}

pub(crate) async fn load(st: &AppState) -> Result<Stored, ApiError> {
    Ok(Stored {
        enabled: settings::get_or(&st.db, keys::AIRDROP_ENABLED, "false").await? == "true",
        name: settings::get_or(&st.db, keys::AIRDROP_NAME, DEFAULT_NAME).await?,
    })
}

// ---- Engine state ------------------------------------------------------------

#[derive(Clone, Serialize)]
struct Peer {
    id: String,
    name: String,
    /// `phone`, `tablet` or `computer` (for the icon).
    kind: &'static str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Sending {
    id: String,
    peer: String,
    peer_name: String,
    /// asking → sending → finishing → sent | declined | refused | failed | cancelled
    state: String,
    done: u64,
    total: u64,
    reason: String,
    #[serde(skip)]
    updated: Option<Instant>,
}

impl Sending {
    fn busy(&self, now: Instant) -> bool {
        let patience = match self.state.as_str() {
            "asking" => ASK_STALE,
            "sending" | "finishing" => SEND_STALE,
            _ => return false,
        };
        self.updated
            .is_some_and(|t| now.duration_since(t) < patience)
    }
}

/// What the current or last search ran into, for the diagnosis.
#[derive(Clone, Default, Serialize)]
struct Search {
    started: String,
    /// Channels tried, with the most AWDL devices the radio heard on each.
    channels: Vec<Heard>,
    beacon: Option<bool>,
    beacon_why: String,
    /// Most devices that could receive at the same time.
    found: usize,
    /// Most devices that answered but do not accept from everyone.
    unwilling: u64,
}

#[derive(Clone, Default, Serialize)]
struct Heard {
    channel: String,
    devices: usize,
}

/// A picture coming in from a phone, while the admin has the window open.
#[derive(Clone, Default, Serialize)]
struct Receive {
    /// `waiting`, `incoming` or `received`.
    state: &'static str,
    /// The booth shows up on phones nearby.
    listening: bool,
    from: String,
    done: u64,
    total: u64,
    /// Why the last offer came to nothing.
    problem: String,
    /// The engine's name of the transfer.
    #[serde(skip)]
    id: String,
    #[serde(skip)]
    file: Option<PathBuf>,
    #[serde(skip)]
    until: Option<Instant>,
}

impl Receive {
    fn wait_again(&mut self, problem: &str) {
        self.state = "waiting";
        self.id.clear();
        self.done = 0;
        self.total = 0;
        self.problem = problem.to_string();
    }
}

#[derive(Default)]
struct Engine {
    tx: Option<mpsc::UnboundedSender<String>>,
    /// Counts engine starts; events of an older process are ignored.
    generation: u64,
    running: bool,
    link: bool,
    looking: bool,
    beacon: Option<bool>,
    beacon_why: String,
    look_until: Option<Instant>,
    /// Since when this search has been on its current channel.
    hunt_since: Option<Instant>,
    hops: u8,
    /// A channel change is under way until then (the link is briefly gone).
    hopping_until: Option<Instant>,
    /// Devices that answered but take AirDrop from contacts only (or nobody).
    unwilling: u64,
    search: Option<Search>,
    peers: Vec<Peer>,
    send: Option<Sending>,
    receive: Option<Receive>,
    error: String,
    next_send: u64,
}

static ENGINE: Mutex<Engine> = Mutex::new(Engine {
    tx: None,
    generation: 0,
    running: false,
    link: false,
    looking: false,
    beacon: None,
    beacon_why: String::new(),
    look_until: None,
    hunt_since: None,
    hops: 0,
    hopping_until: None,
    unwilling: 0,
    search: None,
    peers: Vec::new(),
    send: None,
    receive: None,
    error: String::new(),
    next_send: 1,
});

fn engine() -> MutexGuard<'static, Engine> {
    ENGINE.lock().unwrap_or_else(|e| e.into_inner())
}

fn wake() -> &'static Notify {
    static WAKE: OnceLock<Notify> = OnceLock::new();
    WAKE.get_or_init(Notify::new)
}

/// Let the supervisor react to new settings right away.
pub(crate) fn settings_changed() {
    wake().notify_one();
}

fn kind_of(model: &str) -> &'static str {
    if model.starts_with("iPhone") || model.starts_with("iPod") {
        "phone"
    } else if model.starts_with("iPad") {
        "tablet"
    } else {
        "computer"
    }
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

impl Engine {
    fn command(&self, v: Value) -> bool {
        self.tx
            .as_ref()
            .is_some_and(|tx| tx.send(v.to_string()).is_ok())
    }

    fn started(&mut self, tx: mpsc::UnboundedSender<String>) -> u64 {
        self.generation += 1;
        self.tx = Some(tx);
        self.running = false;
        self.link = false;
        self.looking = false;
        self.beacon = None;
        self.peers.clear();
        self.error.clear();
        // The kiosk may still have its sheet open: search again.
        if self.look_until.is_some() {
            self.command(json!({"do": "look", "on": true}));
        }
        if let Some(r) = self.receive.as_mut().filter(|r| r.state != "received") {
            r.listening = false;
            r.wait_again("");
            self.command(json!({"do": "receive", "on": true}));
        }
        self.generation
    }

    fn stopped(&mut self, generation: u64, why: &str) {
        if generation != self.generation {
            return;
        }
        self.tx = None;
        self.running = false;
        self.link = false;
        self.looking = false;
        self.peers.clear();
        if let Some(s) = self.send.as_mut().filter(|s| s.busy(Instant::now())) {
            s.state = "failed".into();
            s.reason = "engine".into();
            s.updated = Some(Instant::now());
        }
        if !why.is_empty() {
            self.error = why.to_string();
        }
    }

    fn event(&mut self, generation: u64, v: &Value) {
        if generation != self.generation {
            return;
        }
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
        match s("event") {
            "ready" => {
                self.running = true;
                self.error.clear();
            }
            "link" => {
                self.link = v.get("up").and_then(Value::as_bool).unwrap_or(false);
                if !self.link {
                    self.peers.clear();
                }
            }
            "looking" => {
                self.looking = v.get("on").and_then(Value::as_bool).unwrap_or(false);
                if self.looking {
                    self.beacon = v.get("beacon").and_then(Value::as_bool);
                    self.beacon_why = clip(s("why"), 200);
                    if self.hunt_since.is_none() {
                        self.hunt_since = Some(Instant::now());
                    }
                    self.hopping_until = None;
                    if let Some(l) = self.search.as_mut() {
                        l.beacon = self.beacon;
                        l.beacon_why = self.beacon_why.clone();
                    }
                } else {
                    self.peers.clear();
                    self.unwilling = 0;
                    self.hunt_since = None;
                }
            }
            "unwilling" => {
                self.unwilling = v.get("count").and_then(Value::as_u64).unwrap_or(0);
                if let Some(l) = self.search.as_mut() {
                    l.unwilling = l.unwilling.max(self.unwilling);
                }
            }
            "peer" => {
                let id = s("id");
                if id.is_empty() {
                    return;
                }
                let peer = Peer {
                    id: clip(id, 128),
                    name: clip(s("name"), 64),
                    kind: kind_of(s("model")),
                };
                if let Some(p) = self.peers.iter_mut().find(|p| p.id == peer.id) {
                    *p = peer;
                } else if self.peers.len() < MAX_PEERS {
                    self.peers.push(peer);
                }
                if let Some(l) = self.search.as_mut() {
                    l.found = l.found.max(self.peers.len());
                }
            }
            "peer_gone" => {
                let id = s("id");
                self.peers.retain(|p| p.id != id);
            }
            "send" => {
                let Some(cur) = self.send.as_mut().filter(|c| c.id == s("id")) else {
                    return;
                };
                cur.state = clip(s("state"), 20);
                if let Some(d) = v.get("done").and_then(Value::as_u64) {
                    cur.done = d;
                }
                if let Some(t) = v.get("total").and_then(Value::as_u64) {
                    cur.total = t;
                }
                cur.reason = clip(s("reason"), 60);
                cur.updated = Some(Instant::now());
            }
            "receiving" => {
                if let Some(r) = self.receive.as_mut() {
                    r.listening = v.get("on").and_then(Value::as_bool).unwrap_or(false);
                }
            }
            "asked" => self.offered(v),
            "answered" | "incoming" | "stored" | "lost" => self.arriving(s("event"), v),
            "error" | "fatal" => {
                self.error = clip(&format!("{} {}", s("reason"), s("detail")), 200)
                    .trim()
                    .to_string();
                tracing::warn!("AirDrop-Engine: {}", self.error);
            }
            _ => {}
        }
    }

    /// A phone wants to send something: take one picture, nothing else.
    fn offered(&mut self, v: &Value) {
        let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
        let empty = Vec::new();
        let files = v.get("files").and_then(Value::as_array).unwrap_or(&empty);
        let picture = files.iter().any(|f| {
            let kind = f.get("type").and_then(Value::as_str).unwrap_or_default();
            let name = f.get("name").and_then(Value::as_str).unwrap_or_default();
            looks_like_picture(name) || matches!(kind, "public.heic" | "public.image")
        });
        let total = v.get("total").and_then(Value::as_u64).unwrap_or(0);
        let mut accept = false;
        if let Some(r) = self.receive.as_mut().filter(|r| r.state == "waiting") {
            r.from = clip(
                v.get("sender").and_then(Value::as_str).unwrap_or_default(),
                64,
            );
            if !picture {
                r.problem = "Das war kein Bild. Bitte ein Foto oder ein PNG schicken.".into();
            } else if total > crate::intake::MAX_BYTES as u64 {
                r.problem = "Das ist zu groß. Bitte nur ein einzelnes Bild schicken.".into();
            } else {
                accept = true;
                r.state = "incoming";
                r.id = id.to_string();
                r.total = total;
                r.done = 0;
                r.problem.clear();
            }
        }
        self.command(json!({"do": "answer", "id": id, "accept": accept}));
    }

    /// News about the picture on its way.
    fn arriving(&mut self, event: &str, v: &Value) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
        let Some(r) = self
            .receive
            .as_mut()
            .filter(|r| r.state == "incoming" && r.id == s("id"))
        else {
            // Nobody is waiting for it any more.
            if event == "stored" {
                stored_files(v).iter().for_each(|f| discard(f));
            }
            return;
        };
        match event {
            "answered" if s("how") != "accepted" => r.wait_again(""),
            "incoming" => {
                r.done = v.get("done").and_then(Value::as_u64).unwrap_or(r.done);
                r.total = v.get("total").and_then(Value::as_u64).unwrap_or(r.total);
            }
            "lost" if s("reason").contains("free space") => {
                r.wait_again("Auf der Fotobox ist zu wenig Speicherplatz frei.");
            }
            "lost" => r.wait_again("Die Übertragung ist abgebrochen. Bitte noch einmal senden."),
            "stored" => {
                let (mut pictures, other): (Vec<_>, Vec<_>) = stored_files(v)
                    .into_iter()
                    .partition(|f| looks_like_picture(&f.to_string_lossy()));
                other.iter().for_each(|f| discard(f));
                if pictures.is_empty() {
                    r.wait_again("Dieses Bildformat kann die Fotobox nicht lesen. Bitte JPEG oder PNG schicken.");
                    return;
                }
                r.file = Some(pictures.remove(0));
                pictures.iter().for_each(|f| discard(f));
                r.state = "received";
                r.listening = false;
                self.command(json!({"do": "receive", "on": false}));
            }
            _ => {}
        }
    }

    /// The window for a picture from a phone is open (renewed while it is).
    fn receive_on(&mut self, now: Instant) {
        let until = Some(now + LOOK_LEASE);
        if let Some(r) = self.receive.as_mut() {
            r.until = until;
            if r.state == "received" {
                return;
            }
        } else {
            self.receive = Some(Receive {
                state: "waiting",
                until,
                ..Receive::default()
            });
            self.command(json!({"do": "receive", "on": true}));
        }
        // Searching wakes the phones nearby and finds their channel.
        self.look_on(now);
    }

    /// The window was closed, or its picture was taken.
    fn receive_off(&mut self, now: Instant) {
        let Some(r) = self.receive.take() else {
            return;
        };
        if let Some(f) = r.file {
            discard(&f);
        }
        if r.state == "incoming" {
            self.command(json!({"do": "cancel", "id": r.id}));
        }
        self.command(json!({"do": "receive", "on": false}));
        self.look_off(now);
    }

    /// Start looking for devices (or keep looking). Returns whether this is a
    /// new search.
    fn look_on(&mut self, now: Instant) -> bool {
        let fresh = self.look_until.is_none();
        self.look_until = Some(now + LOOK_LEASE);
        if fresh {
            self.hops = 0;
            self.hunt_since = None;
            self.hopping_until = None;
            self.search = Some(Search {
                started: chrono::Local::now().format("%H:%M:%S").to_string(),
                ..Search::default()
            });
        }
        if fresh || !self.looking {
            self.command(json!({"do": "look", "on": true}));
        }
        fresh
    }

    /// The sheet was closed: end the search. A question nobody answered yet goes
    /// too, or it would keep the next guest from sending; a photo already on its
    /// way may arrive.
    fn look_off(&mut self, now: Instant) {
        if self.receive.is_some() {
            return; // still searching for the phone that sends
        }
        if self.look_until.take().is_none() {
            return;
        }
        if let Some(s) = self
            .send
            .as_ref()
            .filter(|s| s.state == "asking" && s.busy(now))
        {
            self.command(json!({"do": "cancel", "id": s.id}));
        }
        self.command(json!({"do": "look", "on": false}));
    }

    fn hopping(&self, now: Instant) -> bool {
        self.hopping_until.is_some_and(|t| now < t)
    }

    /// Whether the radio should try the other channel: the search has been on
    /// this one long enough and nobody at all answered. `heard` devices are on
    /// this channel; one that wants to send need not answer the search.
    fn wants_hop(&mut self, now: Instant, heard: usize) -> bool {
        let receiving = self.receive.is_some();
        if receiving {
            if heard > 0 || self.receive.as_ref().is_some_and(|r| r.state != "waiting") {
                return false;
            }
            // Keeps trying for as long as the window is open.
            self.hops = 0;
        }
        let patience = if receiving {
            HOP_AFTER_RECEIVING
        } else {
            HOP_AFTER
        };
        let waited = self
            .hunt_since
            .is_some_and(|t| now.duration_since(t) >= patience);
        let alone = self.peers.is_empty()
            && self.unwilling == 0
            && !self.send.as_ref().is_some_and(|s| s.busy(now));
        if self.look_until.is_none()
            || !self.looking
            || !self.link
            || !waited
            || !alone
            || self.hops >= MAX_HOPS
            || self.hopping(now)
        {
            return false;
        }
        self.hops += 1;
        self.hunt_since = None;
        self.hopping_until = Some(now + HOP_GRACE);
        true
    }

    /// Note how many devices the radio hears on its channel.
    fn heard(&mut self, channel: &str, devices: usize) {
        let Some(l) = self.search.as_mut() else {
            return;
        };
        match l.channels.iter_mut().find(|h| h.channel == channel) {
            Some(h) => h.devices = h.devices.max(devices),
            None => l.channels.push(Heard {
                channel: channel.to_string(),
                devices,
            }),
        }
    }

    /// Stop searching once the kiosk stopped renewing (sheet closed, crash).
    fn expire_look(&mut self, now: Instant) {
        if let Some(r) = self.receive.as_mut() {
            if r.state == "incoming" {
                r.until = Some(now + LOOK_LEASE);
            } else if r.until.is_some_and(|t| now >= t) {
                self.receive_off(now);
            }
        }
        let sending = self.send.as_ref().is_some_and(|s| s.busy(now));
        if sending {
            self.look_until = Some(now + LOOK_LEASE);
        }
        if self.look_until.is_some_and(|t| now >= t) {
            self.look_until = None;
            self.command(json!({"do": "look", "on": false}));
        }
    }
}

fn looks_like_picture(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    ["jpg", "jpeg", "png", "webp"]
        .iter()
        .any(|x| ext.eq_ignore_ascii_case(x))
}

/// The files a finished transfer left in the inbox.
fn stored_files(v: &Value) -> Vec<PathBuf> {
    let Some(folder) = v.get("folder").and_then(Value::as_str).map(PathBuf::from) else {
        return Vec::new();
    };
    v.get("names")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                // Plain names only: nothing outside the inbox.
                .filter(|n| Path::new(n).file_name().is_some_and(|f| f == *n))
                .map(|n| folder.join(n))
                .collect()
        })
        .unwrap_or_default()
}

fn discard(file: &Path) {
    if let Err(e) = std::fs::remove_file(file) {
        tracing::info!("AirDrop: {} bleibt liegen: {e}", file.display());
    }
}

// ---- Diagnostics -----------------------------------------------------------------

/// The engine's last log lines, for the diagnosis report.
static LOG: Mutex<std::collections::VecDeque<String>> =
    Mutex::new(std::collections::VecDeque::new());
const LOG_LINES: usize = 120;

fn remember(line: &str) {
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.len() >= LOG_LINES {
        log.pop_front();
    }
    let stamp = chrono::Local::now().format("%H:%M:%S");
    log.push_back(format!("{stamp} {}", clip(line, 300)));
}

/// Name, soft and hard block of every radio switch (`/sys/class/rfkill`).
fn rfkill() -> Vec<Value> {
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(p)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let Ok(dir) = std::fs::read_dir("/sys/class/rfkill") else {
        return Vec::new();
    };
    dir.flatten()
        .map(|e| {
            let p = e.path();
            json!({
                "name": read(p.join("name")),
                "type": read(p.join("type")),
                "soft_blocked": read(p.join("soft")) == "1",
                "hard_blocked": read(p.join("hard")) == "1",
            })
        })
        .collect()
}

/// One line of the diagnosis in plain words.
#[derive(Serialize, Debug, PartialEq)]
struct Finding {
    /// `success`, `warning`, `error` or `info`.
    tone: &'static str,
    text: String,
}

/// What the last search says about this box, in plain words.
fn findings(ready: Result<(), String>, search: Option<&Search>) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut say = |tone, text: String| out.push(Finding { tone, text });
    if let Err(why) = ready {
        say("error", why);
        return out;
    }
    say("success", "Der AirDrop-Funk läuft.".into());
    let Some(s) = search else {
        say("info", "Es wurde noch nicht nach Geräten gesucht.".into());
        return out;
    };
    match s.beacon {
        Some(true) => say(
            "success",
            "Bluetooth weckt die iPhones in der Nähe.".into(),
        ),
        Some(false) => say(
            "error",
            format!(
                "Der Bluetooth-Weckruf geht nicht raus ({}). iPhones finden die Box nur, solange dort „Teilen“ offen ist.",
                if s.beacon_why.is_empty() { "ohne Grund" } else { &s.beacon_why }
            ),
        ),
        None => say("info", "Bluetooth hat noch nicht geantwortet.".into()),
    }
    let list = s
        .channels
        .iter()
        .map(|h| format!("Kanal {}: {}", h.channel, h.devices))
        .collect::<Vec<_>>()
        .join(", ");
    if !list.is_empty() {
        say("info", format!("Gehörte AirDrop-Geräte – {list}."));
    }
    if s.found > 0 {
        say(
            "success",
            format!("{} Gerät(e) gefunden, das Senden kann losgehen.", s.found),
        );
    } else if s.unwilling > 0 {
        say(
            "warning",
            "Ein Gerät antwortet, nimmt aber nur von Kontakten an. Am iPhone AirDrop auf „10 Minuten für alle“ stellen.".into(),
        );
    } else if s.channels.iter().any(|h| h.devices > 0) {
        say(
            "warning",
            "Geräte sind zu hören, aber keines meldet sich als Empfänger. Am iPhone AirDrop auf „10 Minuten für alle“ stellen und den Bildschirm anlassen.".into(),
        );
    } else {
        say(
            "warning",
            "Kein Gerät zu hören. Am iPhone WLAN und Bluetooth einschalten, persönlichen Hotspot und VPN aus, Bildschirm an und AirDrop auf „10 Minuten für alle“.".into(),
        );
    }
    out
}

/// `GET /api/airdrop/diagnose` (admin): everything needed to see why
/// AirDrop does not work on this box, as one report.
pub async fn diagnose(_admin: AdminAuth, State(st): State<AppState>) -> Result<Response, ApiError> {
    let stored = load(&st).await?;
    let radio: Value = match radio_status_file() {
        Some(f) => match tokio::fs::read(&f).await {
            Ok(b) => serde_json::from_slice(&b).unwrap_or(Value::Null),
            Err(_) => json!({ "missing": f.display().to_string() }),
        },
        None => Value::Null,
    };
    let engine_state = {
        let e = engine();
        json!({
            "running": e.running,
            "link": e.link,
            "looking": e.looking,
            "beacon": e.beacon,
            "beacon_why": e.beacon_why,
            "error": e.error,
            "peers": e.peers.len(),
            "unwilling": e.unwilling,
        })
    };
    let search = engine().search.clone();
    let (air_status, air_peers) = tokio::join!(radio_api("/status"), radio_api("/peers"));
    let (cards, _) = crate::wifi::scan_hardware().await.unwrap_or_default();
    let bluetooth: Vec<String> = std::fs::read_dir("/sys/class/bluetooth")
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let radio_log: Vec<String> = match radio_status_file() {
        Some(f) => tokio::fs::read_to_string(f.with_file_name("airdrop-radio.log"))
            .await
            .map(|t| {
                let lines: Vec<&str> = t.lines().collect();
                let from = lines.len().saturating_sub(LOG_LINES);
                lines[from..].iter().map(|l| clip(l, 300)).collect()
            })
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let log: Vec<String> = LOG
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect();
    let ready = if !stored.enabled {
        Err("AirDrop ist aus – oben auswählen und speichern.".to_string())
    } else if radio.get("state").and_then(Value::as_str) != Some("active") {
        let why = radio.get("message").and_then(Value::as_str).unwrap_or("");
        Err(format!("Der AirDrop-Funk läuft nicht. {why}")
            .trim()
            .to_string())
    } else if engine_state["running"] != json!(true) {
        let why = engine_state["error"].as_str().unwrap_or("");
        Err(format!("Die AirDrop-Engine läuft nicht. {why}")
            .trim()
            .to_string())
    } else {
        Ok(())
    };
    let body = json!({
        "findings": findings(ready, search.as_ref()),
        "version": env!("CARGO_PKG_VERSION"),
        "time": chrono::Local::now().to_rfc3339(),
        "available": available(),
        "engine_path": engine_path().map(|p| p.display().to_string()),
        "enabled": stored.enabled,
        "name": stored.name,
        "radio": radio,
        "engine": engine_state,
        "search": search,
        "air": { "status": air_status, "peers": air_peers },
        "wifi_cards": cards,
        "bluetooth_controllers": bluetooth,
        "rfkill": rfkill(),
        "radio_log": radio_log,
        "engine_log": log,
    });
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response())
}

// ---- Supervisor ----------------------------------------------------------------

struct Child {
    process: tokio::process::Child,
    generation: u64,
    name: String,
    since: Instant,
}

fn spawn(path: &Path, data_dir: &Path, name: &str) -> std::io::Result<Child> {
    let dir = data_dir.join("airdrop");
    let keys = dir.join("keys");
    // Only for the picture a phone sends while the admin waits for it.
    let inbox = dir.join("inbox");
    std::fs::create_dir_all(&keys)?;
    std::fs::create_dir_all(&inbox)?;
    // Left over from an interrupted transfer.
    for f in std::fs::read_dir(&inbox)?.flatten() {
        if f.path().is_file() {
            discard(&f.path());
        }
    }
    let mut process = tokio::process::Command::new(path)
        .arg("--send-only")
        .args(["--name", name, "--model", MODEL, "--iface", "awdl0"])
        .arg("--outdir")
        .arg(&inbox)
        .arg("--keys")
        .arg(&keys)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = process.stdin.take().expect("piped stdin");
    let stdout = process.stdout.take().expect("piped stdout");
    let stderr = process.stderr.take().expect("piped stderr");
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tracing::info!("airdrop-engine: {line}");
            remember(&line);
        }
    });
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let generation = engine().started(tx);

    tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            let mut buf = line.into_bytes();
            buf.push(b'\n');
            if stdin.write_all(&buf).await.is_err() || stdin.flush().await.is_err() {
                break;
            }
        }
    });
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                engine().event(generation, &v);
            }
        }
        engine().stopped(generation, "");
    });
    tracing::info!("AirDrop-Engine gestartet ({})", path.display());
    Ok(Child {
        process,
        generation,
        name: name.to_string(),
        since: Instant::now(),
    })
}

async fn stop(mut child: Child) {
    engine().command(json!({"do": "quit"}));
    if tokio::time::timeout(Duration::from_secs(3), child.process.wait())
        .await
        .is_err()
    {
        let _ = child.process.kill().await;
    }
    engine().stopped(child.generation, "");
}

/// Runs for the life of the server: keeps the engine running exactly while
/// AirDrop is switched on, restarts it after a crash (with backoff) and ends
/// searches the kiosk no longer asks for.
pub async fn supervise(st: AppState) {
    let Some(path) = engine_path() else {
        return;
    };
    let mut child: Option<Child> = None;
    let mut backoff = Duration::from_secs(2);
    let mut next_start = Instant::now();
    let mut good_channel = String::new();
    loop {
        let now = Instant::now();
        let wanted = match load(&st).await {
            Ok(s) if s.enabled && radio_status_file().is_some() => Some(s.name),
            _ => None,
        };

        if let Some(c) = child.as_mut() {
            if let Ok(Some(status)) = c.process.try_wait() {
                tracing::warn!("AirDrop-Engine beendet: {status}");
                let gen = c.generation;
                if c.since.elapsed() > Duration::from_secs(60) {
                    backoff = Duration::from_secs(2);
                }
                child = None;
                engine().stopped(gen, "Die AirDrop-Engine wurde beendet.");
                next_start = now + backoff;
                backoff = (backoff * 2).min(Duration::from_secs(60));
            }
        }
        // A new sender name needs a restart.
        let restart = matches!((&child, &wanted), (Some(c), Some(n)) if &c.name != n);
        if wanted.is_none() || restart {
            if let Some(c) = child.take() {
                stop(c).await;
            }
            if wanted.is_none() {
                let mut e = engine();
                e.look_until = None;
                e.error.clear();
            }
        }
        if let (None, Some(name)) = (&child, &wanted) {
            if now >= next_start {
                match spawn(&path, &st.config.data_dir, name) {
                    Ok(c) => child = Some(c),
                    Err(e) => {
                        tracing::warn!("AirDrop-Engine startet nicht: {e}");
                        engine().error = format!("Die AirDrop-Engine startet nicht: {e}");
                        next_start = now + backoff;
                        backoff = (backoff * 2).min(Duration::from_secs(60));
                    }
                }
            }
        }
        engine().expire_look(Instant::now());
        follow_channel(&mut good_channel).await;

        tokio::select! {
            _ = tokio::time::sleep(TICK) => {}
            _ = wake().notified() => {}
        }
    }
}

/// While somebody searches: change to the other channel when nobody answers on
/// this one, and remember the channel a device was found on.
async fn follow_channel(good: &mut String) {
    let (searching, found) = {
        let e = engine();
        let sender = e.receive.as_ref().is_some_and(|r| r.state != "waiting");
        (
            e.look_until.is_some() && e.link,
            sender || !e.peers.is_empty(),
        )
    };
    if !searching {
        return;
    }
    let Some(radio) = radio_status().await.filter(|r| r.state == "active") else {
        return;
    };
    let mut heard = 0;
    if let Some(Value::Array(peers)) = radio_api("/peers").await {
        heard = peers.len();
        engine().heard(&radio.channel, heard);
    }
    if found {
        if *good != radio.channel && matches!(radio.channel.as_str(), "44" | "149") {
            if let Some(f) = radio_file("airdrop-channel") {
                let _ = tokio::fs::write(f, &radio.channel).await;
            }
            *good = radio.channel;
        }
        return;
    }
    if engine().wants_hop(Instant::now(), heard) {
        tracing::info!(
            "AirDrop: niemand auf Kanal {} – anderer Kanal",
            radio.channel
        );
        if let Some(f) = radio_file("airdrop-hop") {
            let _ = tokio::fs::write(f, b"").await;
        }
    }
}

// ---- Access ------------------------------------------------------------------

fn is_loopback(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => {
            v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback())
        }
    }
}

/// Admits the kiosk on the box itself (loopback) or a logged-in admin. Like
/// [`AdminAuth`], changes need the header only the app's own `fetch()` sets.
pub struct LocalOrAdmin;

impl<S> FromRequestParts<S> for LocalOrAdmin
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let local = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .is_some_and(|c| is_loopback(c.0.ip()));
        if !local {
            return AdminAuth::from_request_parts(parts, state)
                .await
                .map(|_| LocalOrAdmin);
        }
        let safe = matches!(parts.method, Method::GET | Method::HEAD);
        if !safe && !parts.headers.contains_key("x-requested-with") {
            return Err((
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "CSRF-Schutz: ungültige Anfrage" })),
            )
                .into_response());
        }
        Ok(LocalOrAdmin)
    }
}

// ---- API -----------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct RadioStatus {
    #[serde(default)]
    state: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    bluetooth: Option<bool>,
    #[serde(default)]
    channel: String,
}

async fn radio_status() -> Option<RadioStatus> {
    let bytes = tokio::fs::read(radio_status_file()?).await.ok()?;
    Some(serde_json::from_slice(&bytes).unwrap_or_default())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AirdropStatus {
    /// SnapStation-OS with the AirDrop package installed.
    available: bool,
    enabled: bool,
    name: String,
    /// `unavailable`, `off`, `starting`, `ready` or `error`.
    state: String,
    message: String,
    /// Whether iPhones get woken up (Bluetooth works); `None` = not known yet.
    bluetooth: Option<bool>,
    looking: bool,
    /// Devices nearby that take AirDrop from contacts only.
    unwilling: u64,
    peers: Vec<Peer>,
    send: Option<Sending>,
    receive: Option<Receive>,
}

/// State of AirDrop for the kiosk (on the box) and the admin page.
pub async fn status(_who: LocalOrAdmin, State(st): State<AppState>) -> Result<Response, ApiError> {
    let stored = load(&st).await?;
    let available = available();
    let radio = radio_status().await;
    let now = Instant::now();
    let e = engine();
    let (state, message) = if !available {
        (
            "unavailable",
            "AirDrop gibt es nur auf dem SnapStation-OS (Paket snapstation-airdrop).".to_string(),
        )
    } else if !stored.enabled {
        ("off", String::new())
    } else {
        match radio.as_ref().map(|r| r.state.as_str()) {
            Some("error") => (
                "error",
                radio
                    .as_ref()
                    .map(|r| r.message.clone())
                    .unwrap_or_default(),
            ),
            Some("off") => (
                "error",
                "Der AirDrop-Funk ist aus (Wartungsmenü?). Speichern schaltet ihn wieder ein."
                    .to_string(),
            ),
            Some("active") if e.running && (e.link || e.hopping(now)) => (
                "ready",
                radio
                    .as_ref()
                    .map(|r| r.message.clone())
                    .unwrap_or_default(),
            ),
            Some("active") if !e.error.is_empty() => ("error", e.error.clone()),
            _ => ("starting", "AirDrop wird eingeschaltet …".to_string()),
        }
    };
    let bluetooth = match (e.looking, e.beacon) {
        (true, Some(b)) => Some(b),
        _ => radio.as_ref().and_then(|r| r.bluetooth),
    };
    let ready = state == "ready";
    let body = AirdropStatus {
        available,
        enabled: stored.enabled,
        name: stored.name,
        state: state.to_string(),
        message,
        bluetooth,
        looking: ready && (e.looking || e.hopping(now)),
        unwilling: if ready { e.unwilling } else { 0 },
        peers: if ready { e.peers.clone() } else { Vec::new() },
        send: e.send.clone(),
        receive: e.receive.clone(),
    };
    drop(e);
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response())
}

#[derive(Deserialize)]
pub struct LookReq {
    on: bool,
}

/// The kiosk's AirDrop sheet opens (and renews this while open) or closes.
pub async fn look(_who: LocalOrAdmin, Json(req): Json<LookReq>) -> Json<Value> {
    let mut e = engine();
    if req.on {
        e.look_on(Instant::now());
    } else {
        e.look_off(Instant::now());
    }
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
pub struct SendReq {
    token: String,
    peer: String,
}

/// Send one of the booth's photos to a device nearby.
pub async fn send(
    _who: LocalOrAdmin,
    State(st): State<AppState>,
    Json(req): Json<SendReq>,
) -> Result<Json<Value>, ApiError> {
    if !load(&st).await?.enabled {
        return Err(ApiError::new(StatusCode::CONFLICT, "AirDrop ist aus."));
    }
    let photo = Photo::by_token(&st.db, &req.token).await?;
    let file = photo_file(&st.config.photos_dir, &photo.original_path)
        .await
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Bilddatei fehlt"))?;

    let now = Instant::now();
    let mut e = engine();
    if !(e.running && e.link) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "AirDrop ist gerade nicht bereit.",
        ));
    }
    if e.send.as_ref().is_some_and(|s| s.busy(now)) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "Es wird gerade schon ein Foto gesendet.",
        ));
    }
    let Some(peer) = e.peers.iter().find(|p| p.id == req.peer).cloned() else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "Das Gerät ist nicht mehr in der Nähe.",
        ));
    };
    let id = format!("s{}", e.next_send);
    e.next_send += 1;
    e.send = Some(Sending {
        id: id.clone(),
        peer: peer.id.clone(),
        peer_name: peer.name,
        state: "asking".into(),
        done: 0,
        total: 0,
        reason: String::new(),
        updated: Some(now),
    });
    let sent = e.command(json!({
        "do": "send", "id": id, "peer": peer.id, "files": [file.to_string_lossy()],
    }));
    if !sent {
        e.send = None;
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "AirDrop ist gerade nicht bereit.",
        ));
    }
    Ok(Json(json!({ "id": id })))
}

/// Stop the running send (the guest changed their mind).
pub async fn cancel(_who: LocalOrAdmin) -> Json<Value> {
    let e = engine();
    if let Some(s) = e.send.as_ref().filter(|s| s.busy(Instant::now())) {
        e.command(json!({"do": "cancel", "id": s.id}));
    }
    Json(json!({ "ok": true }))
}

// ---- A picture from a phone ------------------------------------------------------

/// `POST /api/airdrop/receive`: the window for a picture from a phone opens
/// (and renews this while open) or closes; closing drops what arrived.
pub async fn receive(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<LookReq>,
) -> Result<Json<Value>, ApiError> {
    if req.on && !load(&st).await?.enabled {
        return Err(ApiError::new(StatusCode::CONFLICT, "AirDrop ist aus."));
    }
    let now = Instant::now();
    if req.on {
        engine().receive_on(now);
    } else {
        engine().receive_off(now);
    }
    Ok(Json(json!({ "ok": true })))
}

/// The picture that arrived, still waiting for the admin's answer.
async fn received() -> Result<Vec<u8>, ApiError> {
    let file = engine().receive.as_ref().and_then(|r| r.file.clone());
    let nothing = || ApiError::new(StatusCode::NOT_FOUND, "Es ist kein Bild angekommen.");
    let file = file.ok_or_else(nothing)?;
    let size = tokio::fs::symlink_metadata(&file)
        .await
        .ok()
        .filter(|m| m.is_file())
        .ok_or_else(nothing)?
        .len();
    if size > crate::intake::MAX_BYTES as u64 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Dieses Bild ist zu groß (höchstens 40 MB).",
        ));
    }
    Ok(tokio::fs::read(&file).await?)
}

/// `GET /api/airdrop/receive/image`: a small version to look at first.
pub async fn received_image(_admin: AdminAuth) -> Result<Response, ApiError> {
    let raw = received().await?;
    let (kind, bytes) = tokio::task::spawn_blocking(move || crate::media::small(&raw))
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok((
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-store"),
        ],
        bytes,
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct TakeReq {
    target: crate::intake::Target,
}

/// `POST /api/airdrop/receive/take`: use the picture in the design.
pub async fn take_received(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<TakeReq>,
) -> Result<Json<Value>, ApiError> {
    let raw = received().await?;
    crate::intake::apply(&st, req.target, "Per AirDrop", raw).await?;
    engine().receive_off(Instant::now());
    Ok(Json(json!({ "ok": true })))
}

/// The photo on disk, only if it really lies inside the photo folder.
async fn photo_file(photos_dir: &Path, relative: &str) -> Option<PathBuf> {
    let root = tokio::fs::canonicalize(photos_dir).await.ok()?;
    let file = tokio::fs::canonicalize(photos_dir.join(relative))
        .await
        .ok()?;
    (file.starts_with(&root) && file.is_file()).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Engine {
        Engine {
            next_send: 1,
            ..Engine::default()
        }
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(
            valid_name("  Hochzeit Anna & Ben ").ok().as_deref(),
            Some("Hochzeit Anna & Ben")
        );
        assert!(valid_name("").is_err());
        assert!(valid_name("a/b").is_err());
        assert!(valid_name("zeile\numbruch").is_err());
        assert!(valid_name(&"x".repeat(64)).is_err());
        assert!(valid_name(&"ü".repeat(63)).is_ok());
    }

    #[test]
    fn loopback_only() {
        assert!(is_loopback("127.0.0.1".parse().unwrap()));
        assert!(is_loopback("::1".parse().unwrap()));
        assert!(is_loopback("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!is_loopback("10.42.0.7".parse().unwrap()));
        assert!(!is_loopback("192.168.1.20".parse().unwrap()));
    }

    #[test]
    fn engine_events_build_the_peer_list_and_send_state() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut e = fresh();
        let gen = e.started(tx);
        for line in [
            r#"{"event":"ready","name":"Fotobox"}"#,
            r#"{"event":"link","up":true}"#,
            r#"{"event":"looking","on":true,"beacon":true,"why":""}"#,
            r#"{"event":"peer","id":"fe80::1.awdl","name":"Annas iPhone","model":"iPhone15,2"}"#,
            r#"{"event":"peer","id":"fe80::2.awdl","name":"Bens iPad","model":"iPad13,1"}"#,
            r#"{"event":"peer_gone","id":"fe80::2.awdl"}"#,
        ] {
            e.event(gen, &serde_json::from_str(line).unwrap());
        }
        assert!(e.running && e.link && e.looking);
        assert_eq!(e.beacon, Some(true));
        assert_eq!(e.peers.len(), 1);
        assert_eq!(e.peers[0].kind, "phone");

        // Events of an older engine process change nothing.
        e.event(gen - 1, &json!({"event": "link", "up": false}));
        assert!(e.link);

        e.send = Some(Sending {
            id: "s1".into(),
            peer: "fe80::1.awdl".into(),
            peer_name: "Annas iPhone".into(),
            state: "asking".into(),
            done: 0,
            total: 0,
            reason: String::new(),
            updated: Some(Instant::now()),
        });
        e.event(
            gen,
            &json!({"event": "send", "id": "s1", "state": "sending", "done": 10, "total": 90}),
        );
        assert!(e.send.as_ref().unwrap().busy(Instant::now()));
        e.event(
            gen,
            &json!({"event": "send", "id": "s1", "state": "sent", "done": 90, "total": 90}),
        );
        let s = e.send.as_ref().unwrap();
        assert_eq!((s.state.as_str(), s.done), ("sent", 90));
        assert!(!s.busy(Instant::now()));

        // The kiosk stopped renewing: the search ends.
        e.look_until = Some(Instant::now());
        e.expire_look(Instant::now() + Duration::from_secs(1));
        assert!(e.look_until.is_none());
        assert_eq!(rx.try_recv().unwrap(), r#"{"do":"look","on":false}"#);

        // The engine dies mid-send: the send fails, the list empties.
        e.send.as_mut().unwrap().state = "sending".into();
        e.stopped(gen, "weg");
        assert!(e.peers.is_empty() && !e.running);
        assert_eq!(e.send.as_ref().unwrap().state, "failed");
    }

    #[test]
    fn a_search_nobody_answers_tries_the_other_channel() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut e = fresh();
        let gen = e.started(tx);
        let looking = json!({"event": "looking", "on": true, "beacon": true, "why": ""});
        e.event(gen, &json!({"event": "ready"}));
        e.event(gen, &json!({"event": "link", "up": true}));
        let start = Instant::now();
        assert!(e.look_on(start));
        e.event(gen, &looking);
        let later = Instant::now() + HOP_AFTER;
        assert!(!e.wants_hop(start, 0), "first give this channel its time");
        assert!(e.wants_hop(later, 0));
        assert!(e.hopping(later) && !e.wants_hop(later, 0), "one at a time");

        // The radio comes back on the other channel: the clock starts anew.
        e.event(gen, &json!({"event": "link", "up": false}));
        e.event(gen, &json!({"event": "looking", "on": false}));
        assert!(e.hopping(later), "the kiosk still sees a running search");
        e.event(gen, &json!({"event": "link", "up": true}));
        e.event(gen, &looking);
        assert!(!e.hopping(later) && !e.wants_hop(Instant::now(), 0));

        // Somebody is here, even if only for contacts: stay.
        let later = Instant::now() + HOP_AFTER;
        e.event(gen, &json!({"event": "unwilling", "count": 1}));
        assert!(!e.wants_hop(later, 0));
        e.event(gen, &json!({"event": "unwilling", "count": 0}));
        e.event(
            gen,
            &json!({"event": "peer", "id": "a", "name": "A", "model": "iPhone15,2"}),
        );
        assert!(!e.wants_hop(later, 0));
        e.event(gen, &json!({"event": "peer_gone", "id": "a"}));
        assert!(e.wants_hop(later, 0));

        // Not forever: the radio settles after a few changes.
        for _ in 0..10 {
            e.event(gen, &looking);
            e.wants_hop(Instant::now() + HOP_AFTER, 0);
        }
        assert_eq!(e.hops, MAX_HOPS);

        e.heard("44", 0);
        e.heard("149", 2);
        e.heard("149", 1);
        let l = e.search.as_ref().unwrap();
        assert_eq!((l.found, l.unwilling, l.beacon), (1, 1, Some(true)));
        assert_eq!(
            (l.channels[1].channel.as_str(), l.channels[1].devices),
            ("149", 2)
        );
    }

    #[test]
    fn closing_the_sheet_frees_the_booth_for_the_next_guest() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut e = fresh();
        e.started(tx);
        let now = Instant::now();
        let mut open_with = |e: &mut Engine, state: &str| {
            e.look_on(now);
            e.send = Some(Sending {
                id: "s1".into(),
                peer: "p".into(),
                peer_name: "iPhone".into(),
                state: state.into(),
                done: 0,
                total: 0,
                reason: String::new(),
                updated: Some(now),
            });
            while rx.try_recv().is_ok() {}
            e.look_off(now);
            std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>()
        };
        let asked = open_with(&mut e, "asking");
        assert_eq!(asked.len(), 2);
        assert!(asked[0].contains("cancel") && asked[0].contains("s1"));
        // The photo is already on its way: let it arrive.
        assert_eq!(
            open_with(&mut e, "sending"),
            [r#"{"do":"look","on":false}"#]
        );
        // An unanswered question does not block the booth for long.
        let s = e.send.as_mut().unwrap();
        s.state = "asking".into();
        assert!(s.busy(now) && !s.busy(now + ASK_STALE));
    }

    #[test]
    fn a_picture_comes_in_only_while_the_window_is_open() {
        let dir = std::env::temp_dir().join(format!("snap-inbox-{}", snap_core::ids::new_token()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut e = fresh();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let gen = e.started(tx);
        let mut said = move || {
            let mut v = Vec::new();
            while let Ok(l) = rx.try_recv() {
                v.push(serde_json::from_str::<Value>(&l).unwrap());
            }
            v
        };
        let ask = |id: &str, name: &str, total: u64| json!({"event": "asked", "id": id, "sender": "Annas iPhone", "total": total, "files": [{"name": name, "size": total, "type": "public.data"}]});
        let state = |e: &Engine| e.receive.as_ref().map(|r| r.state);

        // Closed: refused.
        e.event(gen, &ask("r1", "a.png", 10));
        assert_eq!(
            said(),
            [json!({"do": "answer", "id": "r1", "accept": false})]
        );

        let now = Instant::now();
        e.receive_on(now);
        assert!(said().contains(&json!({"do": "receive", "on": true})));
        e.event(gen, &json!({"event": "receiving", "on": true}));
        assert!(e.receive.as_ref().unwrap().listening);
        // No picture, or far too much.
        e.event(gen, &ask("r2", "film.mov", 10));
        e.event(gen, &ask("r3", "a.png", u64::MAX));
        assert!(said().iter().all(|c| c["accept"] == false));
        assert!(!e.receive.as_ref().unwrap().problem.is_empty());

        // A picture is taken; a second phone has to wait.
        e.event(gen, &ask("r4", "Logo.PNG", 10));
        e.event(gen, &ask("r5", "b.jpg", 10));
        let answers: Vec<_> = said().iter().map(|c| c["accept"].clone()).collect();
        assert_eq!(answers, [true, false]);
        // Broken off: ready for another try.
        e.event(gen, &json!({"event": "lost", "id": "r4", "reason": "x"}));
        assert_eq!(state(&e), Some("waiting"));
        e.event(gen, &ask("r6", "Logo.PNG", 10));
        for f in ["Logo.PNG", "Logo.mov"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        said();
        e.event(
            gen,
            &json!({"event": "stored", "id": "r6", "folder": dir, "names": ["Logo.mov", "Logo.PNG", "../x.png"]}),
        );
        assert_eq!(state(&e), Some("received"));
        assert_eq!(said(), [json!({"do": "receive", "on": false})]);
        assert!(!dir.join("Logo.mov").exists());
        // Renewing keeps the picture, closing the window drops it.
        e.receive_on(now);
        assert_eq!(state(&e), Some("received"));
        e.expire_look(now + LOOK_LEASE);
        assert_eq!(state(&e), None);
        assert!(!dir.join("Logo.PNG").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn waiting_for_a_sender_stays_where_devices_are_heard() {
        let mut e = fresh();
        let (tx, _rx) = mpsc::unbounded_channel();
        let gen = e.started(tx);
        e.event(gen, &json!({"event": "link", "up": true}));
        e.receive_on(Instant::now());
        e.event(
            gen,
            &json!({"event": "looking", "on": true, "beacon": true}),
        );
        let later = Instant::now() + HOP_AFTER_RECEIVING;
        assert!(!e.wants_hop(Instant::now() + HOP_AFTER, 0), "more patience");
        assert!(!e.wants_hop(later, 1));
        assert!(e.wants_hop(later, 0));
    }

    #[test]
    fn findings_name_the_problem() {
        let last = |s: &Search| findings(Ok(()), Some(s)).pop().unwrap();
        assert_eq!(findings(Err("aus".into()), None).len(), 1);
        let mut s = Search {
            beacon: Some(true),
            channels: vec![Heard {
                channel: "44".into(),
                devices: 0,
            }],
            ..Search::default()
        };
        assert!(last(&s).text.starts_with("Kein Gerät zu hören"));
        s.channels[0].devices = 1;
        assert!(last(&s).text.starts_with("Geräte sind zu hören"));
        s.unwilling = 1;
        assert!(last(&s).text.contains("nur von Kontakten"));
        s.found = 1;
        assert_eq!(last(&s).tone, "success");
        s.beacon = Some(false);
        assert!(findings(Ok(()), Some(&s)).iter().any(|f| f.tone == "error"));
    }

    #[test]
    fn peer_list_is_bounded() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut e = fresh();
        let gen = e.started(tx);
        for i in 0..100 {
            e.event(gen, &json!({"event": "peer", "id": format!("p{i}"), "name": "x".repeat(500), "model": "iPhone1,1"}));
        }
        assert_eq!(e.peers.len(), MAX_PEERS);
        assert_eq!(e.peers[0].name.chars().count(), 64);
    }

    #[tokio::test]
    async fn only_files_inside_the_photo_folder_are_sent() {
        let dir = std::env::temp_dir().join(format!("snap-airdrop-{}", std::process::id()));
        let photos = dir.join("photos");
        std::fs::create_dir_all(&photos).unwrap();
        std::fs::write(photos.join("a.jpg"), b"x").unwrap();
        std::fs::write(dir.join("secret.txt"), b"x").unwrap();
        assert!(photo_file(&photos, "a.jpg").await.is_some());
        assert!(photo_file(&photos, "../secret.txt").await.is_none());
        assert!(photo_file(&photos, "missing.jpg").await.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
