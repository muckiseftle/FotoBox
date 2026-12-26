//! Network page of the admin: WiFi cards, joining a WiFi network, and which
//! card does the guest WiFi / AirDrop (with two cards both run at once).
//!
//! Everything goes through NetworkManager (`nmcli`). On SnapStation-OS a
//! polkit rule lets the service user do that; elsewhere the page only shows
//! what it finds.

use crate::auth::AdminAuth;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use snap_core::settings::{self, keys};
use std::time::Duration;
use tokio::process::Command;

/// Connection name the hotspot helper uses.
const HOTSPOT_CON: &str = "SnapStation-Hotspot";

/// Split one line of `nmcli -t` output (`:` separated, `\:` / `\\` escaped).
fn split_terse(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.last_mut().expect("field").push(n);
                }
            }
            ':' => out.push(String::new()),
            c => out.last_mut().expect("field").push(c),
        }
    }
    out
}

async fn nmcli(args: &[&str], secs: u64) -> Result<String, String> {
    let out = tokio::time::timeout(
        Duration::from_secs(secs),
        Command::new("nmcli").args(args).output(),
    )
    .await
    .map_err(|_| "NetworkManager antwortet nicht.".to_string())?
    .map_err(|_| "NetworkManager (nmcli) fehlt.".to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(nm_error(&String::from_utf8_lossy(&out.stderr)))
    }
}

/// Turn an nmcli error into a sentence for the admin.
fn nm_error(stderr: &str) -> String {
    let msg = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .trim_start_matches("Error: ")
        .to_string();
    let lower = msg.to_lowercase();
    if lower.contains("not authorized") || lower.contains("insufficient privileges") {
        "Keine Berechtigung für NetworkManager (polkit-Regel fehlt).".into()
    } else if lower.contains("secrets were required") || lower.contains("802-1x supplicant") {
        "Das WLAN-Passwort stimmt nicht.".into()
    } else if lower.contains("no network with ssid") {
        "Dieses WLAN ist gerade nicht zu sehen.".into()
    } else if lower.contains("timeout") {
        "Keine Antwort vom WLAN – zu weit weg oder Passwort falsch?".into()
    } else if msg.is_empty() {
        "NetworkManager meldet einen Fehler.".into()
    } else {
        msg
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Card {
    pub device: String,
    /// Kernel driver (`iwlwifi`, `carl9170`, …).
    driver: String,
    /// Plugged in via USB (a stick) rather than built in.
    usb: bool,
    /// NetworkManager state (`connected`, `disconnected`, `unavailable`, …).
    state: String,
    /// Active connection (network name for a client).
    connection: String,
    /// `client`, `hotspot`, `airdrop`, `free` or `off`.
    role: String,
    /// Can open an access point (guest WiFi).
    ap: bool,
    /// AirDrop needs ad-hoc (IBSS) and monitor mode.
    airdrop_modes: bool,
    /// Whether `ap` / `airdrop_modes` could be read at all (needs `iw`).
    modes_known: bool,
    /// `verified`, `unsupported` or `unknown` (driver experience from airdropd).
    airdrop_support: &'static str,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Wired {
    device: String,
    state: String,
    connection: String,
}

/// Interfaces the AirDrop radio adds on top of its card: not cards themselves.
fn is_helper_iface(dev: &str) -> bool {
    matches!(dev, "awdlibss0" | "awdl0" | "mon0")
}

/// Parse `nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device status`.
fn parse_devices(text: &str) -> (Vec<(String, String, String)>, Vec<Wired>) {
    let mut wifi = Vec::new();
    let mut wired = Vec::new();
    for line in text.lines() {
        let f = split_terse(line);
        if f.len() < 4 {
            continue;
        }
        let (dev, kind, state, con) = (&f[0], &f[1], &f[2], &f[3]);
        match kind.as_str() {
            "wifi" if is_helper_iface(dev) => {}
            "wifi" => wifi.push((dev.clone(), state.clone(), con.clone())),
            "ethernet" => wired.push(Wired {
                device: dev.clone(),
                state: state.clone(),
                connection: con.clone(),
            }),
            _ => {}
        }
    }
    (wifi, wired)
}

/// Interface modes from `iw phy <phy> info`.
fn parse_modes(info: &str) -> (bool, bool, bool) {
    let mut in_modes = false;
    let (mut ap, mut ibss, mut monitor) = (false, false, false);
    for line in info.lines() {
        let t = line.trim();
        if t.starts_with("Supported interface modes") {
            in_modes = true;
            continue;
        }
        if in_modes {
            match t.strip_prefix("* ") {
                Some(m) => match m {
                    "AP" => ap = true,
                    "IBSS" => ibss = true,
                    "monitor" => monitor = true,
                    _ => {}
                },
                None => in_modes = false,
            }
        }
    }
    (ap, ibss, monitor)
}

fn airdrop_support(driver: &str) -> &'static str {
    match driver {
        // airdropd: Intel AX201 and AR9170 USB sticks are verified.
        "iwlwifi" | "carl9170" => "verified",
        // Realtek rtw88/rtw89 drop the frames AirDrop needs.
        "rtw88_pci" | "rtw88_usb" | "rtw88_8822ce" | "rtw89_pci" => "unsupported",
        d if d.starts_with("rtw88") || d.starts_with("rtw89") => "unsupported",
        _ => "unknown",
    }
}

fn sys_link(path: String) -> Option<String> {
    std::fs::read_link(path)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

async fn card(dev: String, state: String, con: String, airdrop_iface: Option<&str>) -> Card {
    let driver = sys_link(format!("/sys/class/net/{dev}/device/driver"))
        .and_then(|p| p.rsplit('/').next().map(str::to_string))
        .unwrap_or_default();
    let usb = std::fs::canonicalize(format!("/sys/class/net/{dev}/device"))
        .map(|p| p.to_string_lossy().contains("/usb"))
        .unwrap_or(false);
    let phy = std::fs::canonicalize(format!("/sys/class/net/{dev}/phy80211"))
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    let modes = match phy {
        Some(phy) => match Command::new("iw")
            .args(["phy", &phy, "info"])
            .output()
            .await
        {
            Ok(o) if o.status.success() => Some(parse_modes(&String::from_utf8_lossy(&o.stdout))),
            _ => None,
        },
        None => None,
    };
    let modes_known = modes.is_some();
    let (ap, ibss, monitor) = modes.unwrap_or((false, false, false));
    let role = if con == HOTSPOT_CON {
        "hotspot"
    } else if airdrop_iface == Some(dev.as_str()) && state == "unmanaged" {
        "airdrop"
    } else if state == "connected" || state.starts_with("connecting") {
        "client"
    } else if state == "unavailable" || state == "unmanaged" {
        "off"
    } else {
        "free"
    };
    Card {
        airdrop_support: airdrop_support(&driver),
        device: dev,
        driver,
        usb,
        state,
        connection: con,
        role: role.to_string(),
        ap,
        airdrop_modes: ibss && monitor,
        modes_known,
    }
}

/// All WiFi cards and wired ports, or `None` without NetworkManager.
pub(crate) async fn scan_hardware() -> Option<(Vec<Card>, Vec<Wired>)> {
    let text = nmcli(
        &[
            "-t",
            "-f",
            "DEVICE,TYPE,STATE,CONNECTION",
            "device",
            "status",
        ],
        10,
    )
    .await
    .ok()?;
    let (wifi, wired) = parse_devices(&text);
    let airdrop_iface = crate::airdrop::radio_iface().await;
    let mut cards = Vec::new();
    for (dev, state, con) in wifi {
        cards.push(card(dev, state, con, airdrop_iface.as_deref()).await);
    }
    Some((cards, wired))
}

/// Number of WiFi cards (0 without NetworkManager).
pub(crate) async fn card_count() -> usize {
    scan_hardware().await.map(|(c, _)| c.len()).unwrap_or(0)
}

async fn known_card(device: &str) -> Result<Card, ApiError> {
    let (cards, _) = scan_hardware()
        .await
        .ok_or_else(|| ApiError::bad_request("NetworkManager läuft nicht."))?;
    cards
        .into_iter()
        .find(|c| c.device == device)
        .ok_or_else(|| ApiError::bad_request("Diese WLAN-Karte gibt es nicht (mehr)."))
}

// ---- API ----------------------------------------------------------------------

/// `GET /api/network/wifi`
pub async fn overview(
    _admin: AdminAuth,
    State(st): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    let hw = scan_hardware().await;
    let hotspot_iface = settings::get_or(&st.db, keys::HOTSPOT_IFACE, "").await?;
    let airdrop_iface = settings::get_or(&st.db, keys::AIRDROP_IFACE, "").await?;
    let hotspot_on = settings::get_or(&st.db, keys::HOTSPOT_ENABLED, "false").await? == "true";
    let airdrop_on = settings::get_or(&st.db, keys::AIRDROP_ENABLED, "false").await? == "true";
    let (cards, wired) = hw.clone().unwrap_or_default();
    Ok(Json(json!({
        "available": hw.is_some(),
        "cards": cards,
        "wired": wired,
        "hotspot_iface": hotspot_iface,
        "airdrop_iface": airdrop_iface,
        "hotspot_enabled": hotspot_on,
        "airdrop_enabled": airdrop_on,
        "addresses": crate::network::list_ipv4(),
    })))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Network {
    ssid: String,
    signal: u8,
    secured: bool,
    in_use: bool,
}

/// Parse `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list`: one entry
/// per name (strongest), hidden networks left out, strongest first.
fn parse_networks(text: &str) -> Vec<Network> {
    let mut out: Vec<Network> = Vec::new();
    for line in text.lines() {
        let f = split_terse(line);
        if f.len() < 4 || f[1].is_empty() || f[1] == HOTSPOT_CON {
            continue;
        }
        let net = Network {
            ssid: f[1].clone(),
            signal: f[2].parse().unwrap_or(0),
            secured: !f[3].trim().is_empty() && f[3].trim() != "--",
            in_use: f[0].trim() == "*",
        };
        match out.iter_mut().find(|n| n.ssid == net.ssid) {
            Some(n) => {
                n.in_use |= net.in_use;
                if net.signal > n.signal {
                    n.signal = net.signal;
                    n.secured = net.secured;
                }
            }
            None => out.push(net),
        }
    }
    out.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
    out
}

#[derive(Deserialize)]
pub struct ScanQuery {
    device: String,
}

/// `GET /api/network/wifi/scan?device=wlan0`
pub async fn scan(_admin: AdminAuth, Query(q): Query<ScanQuery>) -> Result<Json<Value>, ApiError> {
    let card = known_card(&q.device).await?;
    if card.role == "hotspot" || card.role == "airdrop" {
        return Err(ApiError::bad_request(
            "Diese Karte macht gerade Gäste-WLAN/AirDrop und kann nicht suchen.",
        ));
    }
    let text = nmcli(
        &[
            "-t",
            "-f",
            "IN-USE,SSID,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "ifname",
            &card.device,
            "--rescan",
            "yes",
        ],
        25,
    )
    .await
    .map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "networks": parse_networks(&text) })))
}

#[derive(Deserialize)]
pub struct ConnectReq {
    device: String,
    ssid: String,
    #[serde(default)]
    password: String,
}

/// `POST /api/network/wifi/connect`
pub async fn connect(
    _admin: AdminAuth,
    Json(req): Json<ConnectReq>,
) -> Result<Json<Value>, ApiError> {
    let card = known_card(&req.device).await?;
    if card.role == "hotspot" || card.role == "airdrop" {
        return Err(ApiError::bad_request(
            "Diese Karte macht gerade Gäste-WLAN/AirDrop. Mit einer zweiten WLAN-Karte (z. B. USB-Stick) geht beides.",
        ));
    }
    let ssid = req.ssid.trim();
    if ssid.is_empty() || ssid.len() > 32 || ssid.chars().any(char::is_control) {
        return Err(ApiError::bad_request("Ungültiger WLAN-Name."));
    }
    if req.password.chars().any(char::is_control) || req.password.len() > 63 {
        return Err(ApiError::bad_request("Ungültiges Passwort."));
    }
    let mut args = vec!["--wait", "45", "device", "wifi", "connect", ssid];
    if !req.password.is_empty() {
        args.extend(["password", req.password.as_str()]);
    }
    args.extend(["ifname", card.device.as_str()]);
    nmcli(&args, 60).await.map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct DeviceReq {
    device: String,
}

/// `POST /api/network/wifi/disconnect`
pub async fn disconnect(
    _admin: AdminAuth,
    Json(req): Json<DeviceReq>,
) -> Result<Json<Value>, ApiError> {
    let card = known_card(&req.device).await?;
    if card.role != "client" {
        return Err(ApiError::bad_request(
            "Diese Karte ist mit keinem WLAN verbunden.",
        ));
    }
    nmcli(&["device", "disconnect", &card.device], 20)
        .await
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct RolesReq {
    /// Card for the guest WiFi; empty = choose automatically.
    #[serde(default)]
    hotspot_iface: String,
    /// Card for AirDrop; empty = choose automatically.
    #[serde(default)]
    airdrop_iface: String,
}

/// `POST /api/network/roles`: which card does what.
pub async fn set_roles(
    _admin: AdminAuth,
    State(st): State<AppState>,
    Json(req): Json<RolesReq>,
) -> Result<Json<Value>, ApiError> {
    let hs = req.hotspot_iface.trim();
    let ad = req.airdrop_iface.trim();
    if !hs.is_empty() && hs == ad {
        return Err(ApiError::bad_request(
            "Gäste-WLAN und AirDrop brauchen verschiedene Karten.",
        ));
    }
    for dev in [hs, ad] {
        if !dev.is_empty() {
            known_card(dev).await?;
        }
    }
    settings::set(&st.db, keys::HOTSPOT_IFACE, hs).await?;
    settings::set(&st.db, keys::AIRDROP_IFACE, ad).await?;
    crate::hotspot::push_helper_config(&st).await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terse_lines_are_unescaped() {
        assert_eq!(
            split_terse(r"wlan0:wifi:connected:Café\: Gäste"),
            vec!["wlan0", "wifi", "connected", "Café: Gäste"]
        );
        assert_eq!(split_terse(r"a\\b:"), vec![r"a\b", ""]);
    }

    #[test]
    fn devices_are_sorted_by_type() {
        let (wifi, wired) = parse_devices(
            "wlp0s20f3:wifi:connected:Büro\nwlx00c0ca:wifi:connected:SnapStation-Hotspot\n\
             enp0s31f6:ethernet:unavailable:\nlo:loopback:connected (externally):lo\n\
             awdlibss0:wifi:unmanaged:\nmon0:wifi:unmanaged:\n",
        );
        // The AirDrop radio's helper interfaces are not cards of their own.
        assert_eq!(wifi.len(), 2);
        assert_eq!(wifi[1].2, HOTSPOT_CON);
        assert_eq!(wired.len(), 1);
        assert_eq!(wired[0].device, "enp0s31f6");
    }

    #[test]
    fn modes_come_from_iw() {
        let info = "Wiphy phy0\n\tSupported interface modes:\n\t\t * IBSS\n\t\t * managed\n\t\t * AP\n\t\t * monitor\n\tBand 1:\n";
        assert_eq!(parse_modes(info), (true, true, true));
        assert_eq!(parse_modes("Wiphy phy1\n"), (false, false, false));
    }

    #[test]
    fn networks_are_merged_and_sorted() {
        let nets = parse_networks(
            " :Gast:40:WPA2\n*:Büro\\:5G:70:WPA2 WPA3\n :Gast:80:WPA2\n ::90:WPA2\n :Offen:20:\n",
        );
        assert_eq!(nets.len(), 3);
        assert_eq!(nets[0].ssid, "Büro:5G");
        assert!(nets[0].in_use);
        assert_eq!(nets[1].ssid, "Gast");
        assert_eq!(nets[1].signal, 80);
        assert!(!nets[2].secured);
    }
}
