//! USB drives for photo exports and for pictures brought along (`media.rs`).
//!
//! On Linux the drives come from `lsblk` (no root needed). Drives that are
//! not mounted yet are mounted through udisks (`udisksctl`), which the
//! SnapStation-OS allows the `snapstation` user via a polkit rule – the stick
//! then appears under `/media/snapstation/<label>`, owned by the booth. On
//! Windows and macOS the operating system mounts sticks itself; there the
//! list is simply the mounted volumes.

use serde::Serialize;
use std::path::Path;

/// One export destination.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Drive {
    /// Block device (`/dev/sdb1`) on Linux, else the mount path.
    pub device: String,
    /// Human name: label, else model, else device.
    pub name: String,
    /// Size in bytes (0 = unknown).
    pub size: u64,
    /// File system type (`vfat`, `exfat`, `ntfs`, …), empty if unknown.
    pub fstype: String,
    /// Where it is mounted (`None` = not mounted yet).
    pub mountpoint: Option<String>,
    /// Whether the booth can mount and eject it itself.
    pub managed: bool,
}

impl Drive {
    /// FAT32 cannot hold files of 4 GiB or more.
    pub fn max_file_size(&self) -> Option<u64> {
        (self.fstype == "vfat" || self.fstype == "msdos").then_some(4_000_000_000)
    }
}

/// Removable drives that can take an export.
pub async fn list() -> Vec<Drive> {
    let mut all = plugged_in().await;
    all.retain(|d| !d.managed || !d.fstype.is_empty());
    all
}

/// Everything plugged in, also disks without a file system the booth knows
/// (`managed` with an empty `fstype`).
pub async fn plugged_in() -> Vec<Drive> {
    #[cfg(target_os = "linux")]
    {
        if let Some(drives) = linux::list().await {
            return drives;
        }
    }
    mounted_volumes()
}

/// Mount `device` (one of [`list`]) and return its mount point.
pub async fn mount(device: &str) -> Result<String, String> {
    // Possibly open read-only, for looking through its pictures.
    crate::media::release(device).await;
    let drive = find(device).await?;
    if let Some(mp) = drive.mountpoint {
        return Ok(mp);
    }
    #[cfg(target_os = "linux")]
    {
        linux::mount(device, &[]).await?;
        if let Some(mp) = find(device).await?.mountpoint {
            return Ok(mp);
        }
    }
    Err("Der Datenträger konnte nicht eingebunden werden.".into())
}

/// Mount `device` read-only, to look for pictures on it.
pub async fn mount_to_look(device: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::mount(device, &["-o", "ro"]).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device;
        Err("Das Laufwerk ist nicht eingebunden.".into())
    }
}

pub async fn unmount(device: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::udisks(&["unmount", "-b", device]).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device;
        Ok(())
    }
}

/// Unmount and power off `device` so the stick can be pulled safely.
pub async fn eject(device: &str) -> Result<(), String> {
    let drive = find(device).await?;
    if !drive.managed {
        return Err("Bitte den Datenträger über das Betriebssystem auswerfen.".into());
    }
    #[cfg(target_os = "linux")]
    {
        if drive.mountpoint.is_some() {
            linux::udisks(&["unmount", "-b", device]).await?;
        }
        // Powering off is a courtesy (LED off); unmounted is what matters.
        if let Some(disk) = linux::parent_disk(device).await {
            let _ = linux::udisks(&["power-off", "-b", &disk]).await;
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = drive;
        Err("Auswerfen wird hier nicht unterstützt.".into())
    }
}

/// The drive `device` from the current list (never an arbitrary path).
pub async fn find(device: &str) -> Result<Drive, String> {
    list()
        .await
        .into_iter()
        .find(|d| d.device == device)
        .ok_or_else(|| "Datenträger nicht gefunden – ist er noch eingesteckt?".to_string())
}

/// Mounted volumes on systems where the OS mounts sticks by itself.
fn mounted_volumes() -> Vec<Drive> {
    candidate_mounts()
        .into_iter()
        .map(|p| Drive {
            name: Path::new(&p)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| p.clone()),
            device: p.clone(),
            size: 0,
            fstype: String::new(),
            mountpoint: Some(p),
            managed: false,
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn candidate_mounts() -> Vec<String> {
    // Drive letters except the system drive.
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    ('D'..='Z')
        .map(|c| format!("{c}:\\"))
        .filter(|p| !p.starts_with(&system) && Path::new(p).exists())
        .collect()
}

#[cfg(not(target_os = "windows"))]
fn candidate_mounts() -> Vec<String> {
    let mut out = Vec::new();
    for base in ["/Volumes", "/media", "/run/media", "/mnt"] {
        let Ok(entries) = std::fs::read_dir(base) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_dir() || p == Path::new("/Volumes/Macintosh HD") {
                continue;
            }
            // /media/<user>/<label> and /run/media/<user>/<label> are one level deeper.
            if (base == "/media" || base == "/run/media") && !is_mount_point(&p) {
                if let Ok(sub) = std::fs::read_dir(&p) {
                    out.extend(
                        sub.flatten()
                            .map(|s| s.path())
                            .filter(|s| s.is_dir())
                            .map(|s| s.to_string_lossy().to_string()),
                    );
                }
            } else {
                out.push(p.to_string_lossy().to_string());
            }
        }
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn is_mount_point(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(p), p.parent().map(std::fs::metadata)) {
            (Ok(m), Some(Ok(parent))) => m.dev() != parent.dev(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        false
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::Drive;
    use serde_json::Value;
    use std::time::Duration;
    use tokio::process::Command;

    /// Run `udisksctl <args> --no-user-interaction`.
    pub async fn udisks(args: &[&str]) -> Result<(), String> {
        let out = tokio::time::timeout(
            Duration::from_secs(60),
            Command::new("udisksctl")
                .args(args)
                .arg("--no-user-interaction")
                .output(),
        )
        .await
        .map_err(|_| "Der Datenträger antwortet nicht.".to_string())?
        .map_err(|_| "udisks fehlt – Datenträger bitte am Computer einbinden.".to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            // One paragraph, sometimes with an empty line after it.
            let msg = err.split_whitespace().collect::<Vec<_>>().join(" ");
            Err(if msg.contains("NotAuthorized") {
                "Keine Berechtigung zum Einbinden (polkit-Regel fehlt).".to_string()
            } else if msg.contains("target is busy") || msg.contains("busy") {
                "Der Datenträger wird noch benutzt – kurz warten und erneut versuchen.".to_string()
            } else if msg.contains("dirty") || msg.contains("hibernat") || msg.contains("unclean") {
                "Windows hat dieses Laufwerk nicht sauber geschlossen. Bitte dort noch einmal anstecken und „Auswerfen“ wählen.".to_string()
            } else {
                tracing::warn!("udisksctl {}: {msg}", args.join(" "));
                "Das Laufwerk lässt sich nicht öffnen. Bitte neu anstecken oder ein anderes nehmen."
                    .to_string()
            })
        }
    }

    /// Mount, with a little patience: a drive just plugged in is there for the
    /// kernel a moment before udisks knows it.
    pub async fn mount(device: &str, options: &[&str]) -> Result<(), String> {
        let args = [&["mount", "-b", device], options].concat();
        let mut tries = 0;
        loop {
            tries += 1;
            match udisks(&args).await {
                Err(why) if tries < 8 => {
                    tracing::debug!("{device}, try {tries}: {why}");
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                done => return done,
            }
        }
    }

    async fn lsblk() -> Option<Value> {
        let out = Command::new("lsblk")
            .args([
                "-J",
                "-b",
                "-o",
                // Without NAME, lsblk prints a flat list: no partitions below
                // their disk, and so no drive at all.
                "NAME,PATH,TYPE,RM,HOTPLUG,TRAN,FSTYPE,LABEL,SIZE,MOUNTPOINT,MODEL,PARTTYPE",
            ])
            .output()
            .await
            .ok()?;
        out.status
            .success()
            .then(|| serde_json::from_slice(&out.stdout).ok())
            .flatten()
    }

    fn truthy(v: &Value) -> bool {
        v.as_bool()
            .unwrap_or_else(|| matches!(v.as_str(), Some("1" | "true")))
    }

    fn text(v: &Value) -> String {
        v.as_str().unwrap_or("").trim().to_string()
    }

    fn size(v: &Value) -> u64 {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            .unwrap_or(0)
    }

    /// Partitions people never put pictures on: EFI system, Microsoft
    /// recovery and reserved, Apple boot.
    const SYSTEM_PARTITIONS: [&str; 4] = [
        "c12a7328-f81f-11d2-ba4b-00a0c93ec93b",
        "de94bba4-06d1-4d40-a16a-bfd50179d6ac",
        "e3c9e316-0b5c-4db8-817d-f92df00215ae",
        "426f6f74-0000-11aa-aa11-00306543ecac",
    ];

    /// Whether a disk hangs on a port that is reachable from outside although
    /// it does not call itself removable, like an SSD on Thunderbolt/USB4.
    pub fn external(device: &str) -> bool {
        let Some(name) = device.strip_prefix("/dev/") else {
            return false;
        };
        let Ok(mut dir) = std::fs::canonicalize(format!("/sys/block/{name}/device")) else {
            return false;
        };
        while dir.starts_with("/sys/devices") {
            if std::fs::read_to_string(dir.join("removable")).is_ok_and(|r| r.trim() == "removable")
            {
                return true;
            }
            if !dir.pop() {
                break;
            }
        }
        false
    }

    /// File systems on removable / USB disks; a disk without any is listed
    /// itself, with an empty `fstype`.
    pub fn parse(json: &Value, external: impl Fn(&str) -> bool) -> Vec<Drive> {
        let mut out = Vec::new();
        let Some(disks) = json.get("blockdevices").and_then(Value::as_array) else {
            return out;
        };
        for disk in disks {
            let removable = truthy(&disk["rm"])
                || truthy(&disk["hotplug"])
                || disk["tran"].as_str() == Some("usb")
                || external(&text(&disk["path"]));
            // An empty card reader is a disk of size 0, a floppy drive one of 4 KB.
            if !removable
                || disk["type"].as_str() != Some("disk")
                || size(&disk["size"]) < 1_000_000
            {
                continue;
            }
            let model = text(&disk["model"]);
            let before = out.len();
            let parts: Vec<&Value> = disk
                .get("children")
                .and_then(Value::as_array)
                .map(|c| c.iter().collect())
                .unwrap_or_else(|| vec![disk]); // file system without partition table
            for p in parts {
                let fstype = text(&p["fstype"]);
                if fstype.is_empty() || fstype == "swap" || fstype.ends_with("_member") {
                    continue;
                }
                let kind = text(&p["parttype"]).to_lowercase();
                if SYSTEM_PARTITIONS.contains(&kind.as_str()) {
                    continue;
                }
                let device = text(&p["path"]);
                if device.is_empty() {
                    continue;
                }
                let label = text(&p["label"]);
                let name = if !label.is_empty() {
                    label
                } else if !model.is_empty() {
                    model.clone()
                } else {
                    device.clone()
                };
                let mountpoint = p["mountpoint"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                    .map(str::to_string);
                out.push(Drive {
                    device,
                    name,
                    size: size(&p["size"]),
                    fstype,
                    mountpoint,
                    managed: true,
                });
            }
            if out.len() == before {
                let device = text(&disk["path"]);
                out.push(Drive {
                    name: if model.is_empty() {
                        device.clone()
                    } else {
                        model
                    },
                    device,
                    size: size(&disk["size"]),
                    fstype: String::new(),
                    mountpoint: None,
                    managed: true,
                });
            }
        }
        out
    }

    pub async fn list() -> Option<Vec<Drive>> {
        Some(parse(&lsblk().await?, external))
    }

    /// The whole disk a partition belongs to (for power-off).
    pub async fn parent_disk(device: &str) -> Option<String> {
        let out = Command::new("lsblk")
            .args(["-n", "-o", "PKNAME", device])
            .output()
            .await
            .ok()?;
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if name.is_empty() {
            Some(device.to_string()) // already a whole disk
        } else {
            Some(format!("/dev/{name}"))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn picks_usb_partitions_only() {
            let json: Value = serde_json::from_str(
                r#"{"blockdevices":[
                  {"path":"/dev/nvme0n1","type":"disk","rm":false,"hotplug":false,"tran":"nvme",
                   "fstype":null,"label":null,"size":512110190592,"mountpoint":null,"model":"WD SN730",
                   "children":[{"path":"/dev/nvme0n1p2","type":"part","rm":false,"hotplug":false,"tran":null,
                     "fstype":"ext4","label":null,"size":500000000000,"mountpoint":"/","model":null}]},
                  {"path":"/dev/sda","type":"disk","rm":true,"hotplug":true,"tran":"usb",
                   "fstype":null,"label":null,"size":31914983424,"mountpoint":null,"model":"SanDisk 3.2Gen1",
                   "children":[{"path":"/dev/sda1","type":"part","rm":true,"hotplug":true,"tran":null,
                     "fstype":"vfat","label":"FOTOS","size":31913934848,"mountpoint":null,"model":null}]},
                  {"path":"/dev/sdb","type":"disk","rm":"1","hotplug":"1","tran":"usb",
                   "fstype":"exfat","label":null,"size":"64000000000","mountpoint":"/media/snapstation/X","model":"Stick"},
                  {"path":"/dev/sdc","type":"disk","rm":false,"hotplug":true,"tran":"usb",
                   "fstype":null,"label":null,"size":2000398934016,"mountpoint":null,"model":"Elements",
                   "children":[
                    {"path":"/dev/sdc1","type":"part","fstype":"vfat","label":"EFI","size":209715200,"mountpoint":null,
                     "parttype":"C12A7328-F81F-11D2-BA4B-00A0C93EC93B"},
                    {"path":"/dev/sdc2","type":"part","fstype":"ntfs","label":"Bilder","size":2000000000000,"mountpoint":null,
                     "parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"}]},
                  {"path":"/dev/sdd","type":"disk","rm":true,"hotplug":true,"tran":"usb",
                   "fstype":null,"label":null,"size":0,"mountpoint":null,"model":"Card Reader"},
                  {"path":"/dev/sde","type":"disk","rm":true,"hotplug":true,"tran":"usb",
                   "fstype":null,"label":null,"size":8000000000,"mountpoint":null,"model":"Leer"},
                  {"path":"/dev/nvme1n1","type":"disk","rm":false,"hotplug":false,"tran":"nvme",
                   "fstype":"ntfs","label":"T7","size":1000000000,"mountpoint":null,"model":"X"}
                ]}"#,
            )
            .unwrap();
            let d = parse(&json, |dev| dev == "/dev/nvme1n1");
            let names: Vec<_> = d.iter().map(|x| x.name.as_str()).collect();
            assert_eq!(names, ["FOTOS", "Stick", "Bilder", "Leer", "T7"]);
            assert_eq!(d[3].fstype, "");
            assert_eq!(d[0].device, "/dev/sda1");
            assert_eq!(d[0].name, "FOTOS");
            assert_eq!(d[0].mountpoint, None);
            assert_eq!(d[0].max_file_size(), Some(4_000_000_000));
            assert_eq!(d[1].device, "/dev/sdb");
            assert_eq!(d[1].name, "Stick");
            assert_eq!(d[1].size, 64_000_000_000);
            assert_eq!(d[1].mountpoint.as_deref(), Some("/media/snapstation/X"));
        }
    }
}
