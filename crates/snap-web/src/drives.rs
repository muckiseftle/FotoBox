//! USB drives for photo exports.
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
    let drive = find(device).await?;
    if let Some(mp) = drive.mountpoint {
        return Ok(mp);
    }
    #[cfg(target_os = "linux")]
    {
        linux::udisks(&["mount", "-b", device]).await?;
        if let Some(mp) = find(device).await?.mountpoint {
            return Ok(mp);
        }
    }
    Err("Der Datenträger konnte nicht eingebunden werden.".into())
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
            let msg = err.lines().last().unwrap_or("").trim();
            Err(if msg.contains("NotAuthorized") {
                "Keine Berechtigung zum Einbinden (polkit-Regel fehlt).".to_string()
            } else if msg.contains("target is busy") || msg.contains("busy") {
                "Der Datenträger wird noch benutzt – kurz warten und erneut versuchen.".to_string()
            } else {
                format!("Datenträger: {msg}")
            })
        }
    }

    async fn lsblk() -> Option<Value> {
        let out = Command::new("lsblk")
            .args([
                "-J",
                "-b",
                "-o",
                "PATH,TYPE,RM,HOTPLUG,TRAN,FSTYPE,LABEL,SIZE,MOUNTPOINT,MODEL",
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

    /// Mountable file systems on removable / USB disks.
    pub fn parse(json: &Value) -> Vec<Drive> {
        let mut out = Vec::new();
        let Some(disks) = json.get("blockdevices").and_then(Value::as_array) else {
            return out;
        };
        for disk in disks {
            let removable = truthy(&disk["rm"])
                || truthy(&disk["hotplug"])
                || disk["tran"].as_str() == Some("usb");
            if !removable || disk["type"].as_str() != Some("disk") {
                continue;
            }
            let model = text(&disk["model"]);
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
        }
        out
    }

    pub async fn list() -> Option<Vec<Drive>> {
        Some(parse(&lsblk().await?))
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
                   "fstype":"exfat","label":null,"size":"64000000000","mountpoint":"/media/snapstation/X","model":"Stick"}
                ]}"#,
            )
            .unwrap();
            let d = parse(&json);
            assert_eq!(d.len(), 2);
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
