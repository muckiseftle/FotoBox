//! CUPS backend driving the `lp`/`lpstat` command-line tools.
//!
//! These calls compile on every platform (the tools just won't exist off
//! Linux), so the pure parsing/mapping logic below is unit-tested here.
//!
//! The tools translate their output ("Drucker X ist im Leerlauf"), so they are
//! always run in English – see [`tool`].

use crate::{JobState, PrintError, PrinterInfo, PrinterState};
use snap_core::usb::{self, UsbDevice};
use std::collections::HashMap;
use std::path::Path;
use tokio::process::Command;

/// A CUPS tool with untranslated output.
fn tool(name: &str) -> Command {
    let mut cmd = Command::new(name);
    cmd.env("LC_ALL", "C")
        .env("LANG", "C")
        .env_remove("LANGUAGE");
    cmd
}

async fn lpstat(args: &[&str]) -> Result<String, PrintError> {
    let out =
        tool("lpstat").args(args).output().await.map_err(|e| {
            PrintError::Failed(format!("Das Drucksystem (CUPS) antwortet nicht: {e}"))
        })?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Map a CUPS `printer-state-reason` token to a clear German message.
/// The trailing severity (`-error`/`-warning`/`-report`) is stripped first.
pub fn map_reason(reason: &str) -> Option<String> {
    let base = reason
        .trim()
        .trim_end_matches("-error")
        .trim_end_matches("-warning")
        .trim_end_matches("-report");
    let msg = match base {
        "none" | "" => return None,
        "media-empty" | "media-needed" => "kein Papier",
        "media-low" => "Papier fast leer",
        "media-jam" => "Papierstau",
        "cover-open" | "door-open" => "Abdeckung offen",
        "marker-supply-empty" | "toner-empty" => "Farbband/Toner leer",
        "marker-supply-low" | "toner-low" => "Farbband/Toner fast leer",
        "input-tray-missing" => "Papierfach fehlt",
        "output-area-full" | "output-tray-missing" => "Ausgabefach voll/fehlt",
        "offline" | "connecting-to-device" | "shutdown" => "Drucker offline",
        "paused" | "moving-to-paused" => "Drucker pausiert",
        "spool-area-full" => "Warteschlange voll",
        "timed-out" => "Drucker antwortet nicht",
        other => return Some(format!("Drucker meldet: {other}")),
    };
    Some(msg.to_string())
}

/// The words of the Gutenprint drivers for dye-sublimation printers, as CUPS
/// passes them on: "Printer error: No Paper (03)".
fn driver_reason(line: &str) -> Option<String> {
    let words = line.trim().strip_prefix("Printer error: ")?;
    let words = words.split(" (").next().unwrap_or(words).trim();
    Some(match words {
        "No Paper" => "kein Papier".into(),
        "Paper Feed" => "Papier wird nicht eingezogen".into(),
        "Incorrect Paper loaded" | "Incorrect media for job" => {
            "Papier und Farbkassette passen nicht zusammen".into()
        }
        "Ink Cassette Empty" | "No Ink" => "Farbkassette leer oder nicht eingesetzt".into(),
        "No Paper and Ink" => "Papier und Farbkassette fehlen".into(),
        "Paper jam" | "Paper Jam" => "Papierstau".into(),
        other => format!("Drucker meldet: {other}"),
    })
}

/// Parse `lpstat -l -p` output into printer infos. The long form adds an
/// "Alerts:" line with the reasons the printer reports.
pub fn parse_printers(stdout: &str, default: Option<&str>) -> Vec<PrinterInfo> {
    let mut printers: Vec<PrinterInfo> = Vec::new();
    for line in stdout.lines() {
        if let Some(alerts) = line.trim().strip_prefix("Alerts:") {
            if let Some(p) = printers.last_mut() {
                apply_alerts(p, alerts);
            }
            continue;
        }
        let Some(rest) = line.strip_prefix("printer ") else {
            // The line below a stopped printer says why.
            if let (Some(p), Some(reason)) = (printers.last_mut(), driver_reason(line)) {
                if p.state == PrinterState::Stopped {
                    p.message = reason;
                }
            }
            continue;
        };
        let mut parts = rest.splitn(2, ' ');
        let Some(name) = parts.next() else { continue };
        let tail = parts.next().unwrap_or("");

        let (state, message) = if tail.contains("now printing") {
            (PrinterState::Printing, "druckt …".to_string())
        } else if tail.contains("is idle") {
            (PrinterState::Idle, "bereit".to_string())
        } else if tail.contains("disabled") {
            // A reason sometimes follows " - "; map it if recognised.
            let reason = tail.split(" - ").nth(1).unwrap_or("").trim();
            let msg = map_reason(reason).unwrap_or_else(|| "angehalten".to_string());
            (PrinterState::Stopped, msg)
        } else {
            (PrinterState::Unknown, "unbekannt".to_string())
        };

        printers.push(PrinterInfo {
            is_default: default == Some(name),
            name: name.to_string(),
            state,
            message,
            connected: true,
            discovered: false,
        });
    }
    printers
}

fn apply_alerts(p: &mut PrinterInfo, alerts: &str) {
    let mut texts: Vec<String> = alerts
        .split([',', ' '])
        // "cups-…" are notes of the spooler, not of the printer.
        .filter(|r| !r.starts_with("cups-"))
        .filter_map(map_reason)
        .collect();
    texts.dedup();
    // "paused" says nothing new about a stopped printer.
    if p.state == PrinterState::Stopped && p.message != "angehalten" {
        return;
    }
    if !texts.is_empty() {
        p.message = texts.join(", ");
    }
}

/// `lpstat -v`: queue name → device address.
fn parse_devices(stdout: &str) -> HashMap<String, String> {
    stdout
        .lines()
        .filter_map(|l| l.trim().strip_prefix("device for ")?.split_once(": "))
        .map(|(name, uri)| (name.to_string(), uri.to_string()))
        .collect()
}

/// Whether the USB printer behind `uri` is there. `None`: not a USB printer.
///
/// Only a clear "no" counts – a wrong one would keep guests from printing. So
/// any printer of the same make will do.
fn usb_connected(uri: &str, devices: &[UsbDevice]) -> Option<bool> {
    let (scheme, rest) = uri.split_once("://")?;
    if scheme != "usb" && !scheme.ends_with("+usb") {
        return None;
    }
    let rest = rest.to_ascii_lowercase();
    Some(
        devices
            .iter()
            .filter(|d| d.has_class(usb::CLASS_PRINTER))
            .any(|d| {
                let maker = d.maker.to_ascii_lowercase();
                let maker = maker.split_whitespace().next().unwrap_or("");
                maker.is_empty()
                    || rest.contains(maker)
                    || (!d.serial.is_empty() && rest.contains(&d.serial.to_ascii_lowercase()))
            }),
    )
}

/// Extract the request id from `lp` output ("request id is PRINTER-42 (1 file)").
pub fn parse_request_id(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("request id is "))
        .map(|s| s.split_whitespace().next().unwrap_or(s).to_string())
}

/// Parse the system default destination from `lpstat -d`.
fn parse_default(stdout: &str) -> Option<String> {
    stdout.lines().find_map(|l| {
        l.trim()
            .strip_prefix("system default destination: ")
            .map(|s| s.trim().to_string())
    })
}

pub async fn list() -> Result<Vec<PrinterInfo>, PrintError> {
    let (long, default, devices, all) = tokio::try_join!(
        lpstat(&["-l", "-p"]),
        lpstat(&["-d"]),
        lpstat(&["-v"]),
        lpstat(&["-e"]),
    )?;
    let default = parse_default(&default);
    let mut printers = parse_printers(&long, default.as_deref());

    if cfg!(target_os = "linux") {
        let uris = parse_devices(&devices);
        let plugged = usb::devices();
        for p in &mut printers {
            let connected = uris.get(&p.name).and_then(|u| usb_connected(u, &plugged));
            if connected == Some(false) {
                p.connected = false;
                p.state = PrinterState::Unknown;
                p.message = "ausgeschaltet oder nicht angesteckt".to_string();
            }
        }
    }
    // Printers that announce themselves on the network: CUPS can print there
    // right away, without a queue of their own.
    for name in all.lines().map(str::trim).filter(|n| !n.is_empty()) {
        if !printers.iter().any(|p| p.name == name) {
            printers.push(PrinterInfo {
                name: name.to_string(),
                is_default: default.as_deref() == Some(name),
                state: PrinterState::Idle,
                message: "im Netzwerk gefunden".to_string(),
                connected: true,
                discovered: true,
            });
        }
    }
    Ok(printers)
}

pub async fn submit(
    printer: &str,
    file: &Path,
    opts: &crate::PrintOptions,
) -> Result<String, PrintError> {
    let mut cmd = tool("lp");
    cmd.arg("-d").arg(printer);
    cmd.arg("-n").arg(opts.copies.max(1).to_string());
    if let Some(media) = &opts.media {
        cmd.arg("-o").arg(format!("media={media}"));
    }
    if opts.fit {
        cmd.arg("-o").arg("fit-to-page");
    }
    cmd.arg(file);

    let out = cmd
        .output()
        .await
        .map_err(|e| PrintError::Failed(format!("lp nicht verfügbar: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(PrintError::Failed(format!(
            "Druckauftrag abgelehnt: {}",
            err.trim()
        )));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_request_id(&stdout)
        .ok_or_else(|| PrintError::Failed("Auftrags-ID nicht erkannt".to_string()))
}

/// Everything that waits or prints, in this order.
pub async fn waiting(printer: &str) -> Result<Vec<String>, PrintError> {
    let stdout = lpstat(&["-o", printer]).await?;
    Ok(parse_jobs(&stdout))
}

fn parse_jobs(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|l| !l.starts_with(char::is_whitespace))
        .filter_map(|l| l.split_whitespace().next())
        .map(String::from)
        .collect()
}

/// Take back a job of our own. Those of others stay, that needs root.
pub async fn cancel(job_id: &str) {
    if let Err(e) = tool("cancel").arg(job_id).output().await {
        tracing::warn!("print: cancel {job_id}: {e}");
    }
}

pub async fn job_status(_printer: &str, job_id: &str) -> Result<JobState, PrintError> {
    // Active jobs appear in `lpstat -o`; absence means it completed.
    let stdout = lpstat(&["-o"]).await?;
    let active = stdout
        .lines()
        .any(|l| l.split_whitespace().next() == Some(job_id));
    Ok(if active {
        JobState::Printing
    } else {
        JobState::Done
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_reasons() {
        assert_eq!(
            map_reason("media-empty-error").as_deref(),
            Some("kein Papier")
        );
        assert_eq!(
            map_reason("media-jam-warning").as_deref(),
            Some("Papierstau")
        );
        assert_eq!(map_reason("cover-open").as_deref(), Some("Abdeckung offen"));
        assert_eq!(
            map_reason("marker-supply-low-report").as_deref(),
            Some("Farbband/Toner fast leer")
        );
        assert_eq!(map_reason("none"), None);
        assert!(map_reason("weird-vendor-thing")
            .unwrap()
            .contains("weird-vendor-thing"));
    }

    #[test]
    fn parses_printer_states_and_default() {
        let out = "printer DNP_DS620 is idle.  enabled since Mon\n\
                   printer Selphy now printing Selphy-7.  enabled since Tue\n\
                   printer OldOne disabled since Wed - media-empty-error\n\
                   system default destination: DNP_DS620\n";
        let printers = parse_printers(out, Some("DNP_DS620"));
        assert_eq!(printers.len(), 3);
        assert_eq!(printers[0].name, "DNP_DS620");
        assert_eq!(printers[0].state, PrinterState::Idle);
        assert!(printers[0].is_default);
        assert_eq!(printers[1].state, PrinterState::Printing);
        assert_eq!(printers[2].state, PrinterState::Stopped);
        assert_eq!(printers[2].message, "kein Papier");
    }

    #[test]
    fn alerts_become_plain_words() {
        // `lpstat -l -p` of CUPS 2.4.
        let out = "printer Canon_SELPHY_CP1300 is idle.  enabled since Mon\n\
                   \tDescription: Canon SELPHY CP1300\n\
                   \tAlerts: media-empty-error\n\
                   \tConnection: direct\n\
                   printer Other is idle.  enabled since Mon\n\
                   \tAlerts: none\n\
                   printer Office disabled since Mon -\n\
                   \treason unknown\n\
                   \tAlerts: paused\n";
        let p = parse_printers(out, None);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].message, "kein Papier");
        assert_eq!(p[1].message, "bereit");
        assert_eq!(p[2].message, "Drucker pausiert");
    }

    #[test]
    fn a_stopped_photo_printer_says_why() {
        let out = "printer Canon_SELPHY_CP1300 disabled since Sat Dec 26 19:36:14 2026 -\n\
                   \tPrinter error: No Paper (03)\n\
                   \tDescription: Canon SELPHY CP1300\n\
                   \tAlerts: paused\n";
        let p = parse_printers(out, None);
        assert_eq!(p[0].state, PrinterState::Stopped);
        assert_eq!(p[0].message, "kein Papier");
        let jobs = "S-4  root  1024   Sat Dec 26 19:35:38 2026\nS-5  root  1024   Sat\n";
        assert_eq!(parse_jobs(jobs), ["S-4", "S-5"]);
    }

    #[test]
    fn notices_an_unplugged_usb_printer() {
        let selphy = UsbDevice {
            vendor: 0x04a9,
            product_id: 0x32db,
            maker: "Canon".into(),
            product: "SELPHY CP1300".into(),
            serial: "ABC123".into(),
            bus: 1,
            dev: 4,
            classes: vec![7],
        };
        let uri = "gutenprint53+usb://canon-cp1300/ABC123";
        assert_eq!(
            usb_connected(uri, std::slice::from_ref(&selphy)),
            Some(true)
        );
        assert_eq!(usb_connected(uri, &[]), Some(false));
        assert_eq!(usb_connected("usb://HP/LaserJet", &[selphy]), Some(false));
        assert_eq!(usb_connected("ipp://10.0.0.5/ipp/print", &[]), None);
        assert_eq!(
            parse_devices(&format!("device for Canon_SELPHY_CP1300: {uri}\n"))
                ["Canon_SELPHY_CP1300"],
            uri
        );
    }

    #[test]
    fn parses_request_id() {
        assert_eq!(
            parse_request_id("request id is DNP_DS620-42 (1 file(s))").as_deref(),
            Some("DNP_DS620-42")
        );
        assert_eq!(parse_request_id("nope"), None);
    }
}
