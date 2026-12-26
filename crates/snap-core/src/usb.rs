//! What is plugged into USB, read from sysfs (Linux).
//!
//! Cheap enough to poll every other second and needs no rights at all – so the
//! box can say "a Nikon is connected but …" even when the driver cannot open
//! it. On other systems the list is always empty.

use std::path::{Path, PathBuf};

/// USB interface classes used here.
pub const CLASS_STILL_IMAGE: u8 = 0x06;
pub const CLASS_PRINTER: u8 = 0x07;
pub const CLASS_MASS_STORAGE: u8 = 0x08;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDevice {
    pub vendor: u16,
    pub product_id: u16,
    pub maker: String,
    pub product: String,
    pub serial: String,
    pub bus: u16,
    pub dev: u16,
    /// Interface classes the device offers.
    pub classes: Vec<u8>,
}

impl UsbDevice {
    pub fn has_class(&self, class: u8) -> bool {
        self.classes.contains(&class)
    }

    /// Device node of the raw USB device.
    pub fn node(&self) -> PathBuf {
        PathBuf::from(format!("/dev/bus/usb/{:03}/{:03}", self.bus, self.dev))
    }

    /// Port name as libgphoto2 writes it.
    pub fn port(&self) -> String {
        format!("usb:{:03},{:03}", self.bus, self.dev)
    }

    /// Readable name: "NIKON DSC D7500" → "Nikon D7500".
    pub fn name(&self) -> String {
        let product = self
            .product
            .split_whitespace()
            .filter(|w| !w.eq_ignore_ascii_case("DSC"))
            .collect::<Vec<_>>()
            .join(" ");
        let maker = match self.maker.split_whitespace().next().unwrap_or("") {
            "NIKON" => "Nikon",
            m => m,
        };
        let rest = match product.split_once(' ') {
            Some((first, rest)) if first.eq_ignore_ascii_case(maker) => rest,
            _ => &product,
        };
        let name = format!("{maker} {rest}");
        match name.trim() {
            "" => format!("USB-Gerät {:04x}:{:04x}", self.vendor, self.product_id),
            n => n.to_string(),
        }
    }
}

/// All USB devices, or nothing where there is no sysfs.
pub fn devices() -> Vec<UsbDevice> {
    // The override exists for tests with a virtual camera.
    let root = std::env::var_os("SNAP_USB_SYSFS")
        .map_or_else(|| PathBuf::from("/sys/bus/usb/devices"), PathBuf::from);
    scan(&root)
}

fn scan(root: &Path) -> Vec<UsbDevice> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter().filter_map(|d| read_device(root, d)).collect()
}

fn read_device(root: &Path, dir: &Path) -> Option<UsbDevice> {
    let text = |name: &str| {
        std::fs::read_to_string(dir.join(name))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    // Interfaces ("1-2:1.0") have no idVendor and are skipped here.
    let vendor = u16::from_str_radix(&text("idVendor"), 16).ok()?;
    let name = dir.file_name()?.to_str()?;
    let mut classes = Vec::new();
    for e in std::fs::read_dir(root).ok()?.flatten() {
        let file = e.file_name();
        let of_device = file
            .to_str()
            .and_then(|f| f.strip_prefix(name))
            .is_some_and(|rest| rest.starts_with(':'));
        if of_device {
            let class = std::fs::read_to_string(e.path().join("bInterfaceClass"))
                .ok()
                .and_then(|c| u8::from_str_radix(c.trim(), 16).ok());
            classes.extend(class);
        }
    }
    classes.sort_unstable();
    classes.dedup();
    Some(UsbDevice {
        vendor,
        product_id: u16::from_str_radix(&text("idProduct"), 16).unwrap_or(0),
        maker: text("manufacturer"),
        product: text("product"),
        serial: text("serial"),
        bus: text("busnum").parse().unwrap_or(0),
        dev: text("devnum").parse().unwrap_or(0),
        classes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, dir: &str, files: &[(&str, &str)]) {
        let d = root.join(dir);
        std::fs::create_dir_all(&d).unwrap();
        for (name, value) in files {
            std::fs::write(d.join(name), format!("{value}\n")).unwrap();
        }
    }

    #[test]
    fn reads_a_nikon_from_sysfs() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            "1-2",
            &[
                ("idVendor", "04b0"),
                ("idProduct", "0440"),
                ("manufacturer", "NIKON"),
                ("product", "NIKON DSC D7500"),
                ("busnum", "1"),
                ("devnum", "7"),
            ],
        );
        put(tmp.path(), "1-2:1.0", &[("bInterfaceClass", "06")]);
        // A neighbour whose name starts the same must not be mixed up.
        put(tmp.path(), "1-20", &[("idVendor", "04a9")]);
        put(tmp.path(), "1-20:1.0", &[("bInterfaceClass", "07")]);

        let list = scan(tmp.path());
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name(), "Nikon D7500");
        assert_eq!(list[0].port(), "usb:001,007");
        assert_eq!(list[0].classes, vec![CLASS_STILL_IMAGE]);
        assert_eq!(list[1].classes, vec![CLASS_PRINTER]);
        assert_eq!(list[1].name(), "USB-Gerät 04a9:0000");
    }

    #[test]
    fn names_do_not_repeat_the_maker() {
        let dev = |maker: &str, product: &str| UsbDevice {
            vendor: 1,
            product_id: 2,
            maker: maker.into(),
            product: product.into(),
            serial: String::new(),
            bus: 1,
            dev: 1,
            classes: vec![],
        };
        assert_eq!(
            dev("Canon Inc.", "Canon Digital Camera").name(),
            "Canon Digital Camera"
        );
        assert_eq!(dev("Canon", "SELPHY CP1300").name(), "Canon SELPHY CP1300");
        assert_eq!(dev("", "Something").name(), "Something");
    }
}
