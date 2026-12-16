//! A minimal ZIP writer for photo exports.
//!
//! JPEGs are already compressed, so entries are *stored* (method 0): writing
//! an export costs one read per photo plus a CRC, which is as fast as copying
//! the files. The writer only needs [`Write`] (no seeking), so the same code
//! streams a download to the browser and writes an archive onto a USB drive.
//! ZIP64 records are added automatically once the archive passes 4 GiB or
//! 65 535 entries.

use std::io::{self, Write};

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL_DIR: u32 = 0x0605_4b50;
const ZIP64_END_OF_CENTRAL_DIR: u32 = 0x0606_4b50;
const ZIP64_LOCATOR: u32 = 0x0706_4b50;
/// General purpose flag: file names are UTF-8.
const FLAG_UTF8: u16 = 1 << 11;
const VERSION_DEFAULT: u16 = 20;
const VERSION_ZIP64: u16 = 45;
/// "Made by" Unix (high byte 3), so the file mode below is honoured.
const MADE_BY_UNIX: u16 = 3 << 8;

/// MS-DOS date and time of an entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DosTime {
    pub date: u16,
    pub time: u16,
}

impl DosTime {
    /// From calendar values (local time); years before 1980 clamp to 1980.
    pub fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Self {
        let year = (year.clamp(1980, 2107) - 1980) as u16;
        Self {
            date: (year << 9) | ((month.clamp(1, 12) as u16) << 5) | day.clamp(1, 31) as u16,
            time: ((hour.min(23) as u16) << 11)
                | ((minute.min(59) as u16) << 5)
                | (second.min(59) / 2) as u16,
        }
    }
}

struct Entry {
    name: Vec<u8>,
    crc: u32,
    size: u64,
    offset: u64,
    when: DosTime,
}

/// Writes a stored ZIP archive to `W`.
pub struct ZipStore<W: Write> {
    out: W,
    offset: u64,
    entries: Vec<Entry>,
}

impl<W: Write> ZipStore<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            offset: 0,
            entries: Vec::new(),
        }
    }

    /// Bytes written so far.
    pub fn written(&self) -> u64 {
        self.offset
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.out.write_all(bytes)?;
        self.offset += bytes.len() as u64;
        Ok(())
    }

    /// Add one file. Single entries must stay below 4 GiB (photos do).
    pub fn add(&mut self, name: &str, data: &[u8], when: DosTime) -> io::Result<()> {
        let size = u32::try_from(data.len())
            .ok()
            .filter(|s| *s != u32::MAX)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Datei zu groß"))?;
        let name_bytes = name.as_bytes().to_vec();
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Dateiname zu lang"))?;
        let crc = crc32fast::hash(data);
        let offset = self.offset;

        let mut h = Vec::with_capacity(30 + name_bytes.len());
        h.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        h.extend_from_slice(&VERSION_DEFAULT.to_le_bytes());
        h.extend_from_slice(&FLAG_UTF8.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes()); // stored
        h.extend_from_slice(&when.time.to_le_bytes());
        h.extend_from_slice(&when.date.to_le_bytes());
        h.extend_from_slice(&crc.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes()); // compressed
        h.extend_from_slice(&size.to_le_bytes()); // uncompressed
        h.extend_from_slice(&name_len.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes()); // extra
        h.extend_from_slice(&name_bytes);
        self.put(&h)?;
        self.put(data)?;

        self.entries.push(Entry {
            name: name_bytes,
            crc,
            size: u64::from(size),
            offset,
            when,
        });
        Ok(())
    }

    /// Write the central directory and return the inner writer.
    pub fn finish(mut self) -> io::Result<W> {
        let cd_start = self.offset;
        let entries = std::mem::take(&mut self.entries);
        for e in &entries {
            let zip64 = e.offset >= u64::from(u32::MAX);
            let mut extra = Vec::new();
            if zip64 {
                extra.extend_from_slice(&1u16.to_le_bytes()); // ZIP64 extra id
                extra.extend_from_slice(&8u16.to_le_bytes());
                extra.extend_from_slice(&e.offset.to_le_bytes());
            }
            let version = if zip64 {
                VERSION_ZIP64
            } else {
                VERSION_DEFAULT
            };
            let mut h = Vec::with_capacity(46 + e.name.len() + extra.len());
            h.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
            h.extend_from_slice(&(MADE_BY_UNIX | version).to_le_bytes());
            h.extend_from_slice(&version.to_le_bytes());
            h.extend_from_slice(&FLAG_UTF8.to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            h.extend_from_slice(&e.when.time.to_le_bytes());
            h.extend_from_slice(&e.when.date.to_le_bytes());
            h.extend_from_slice(&e.crc.to_le_bytes());
            h.extend_from_slice(&(e.size as u32).to_le_bytes());
            h.extend_from_slice(&(e.size as u32).to_le_bytes());
            h.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            h.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // comment
            h.extend_from_slice(&0u16.to_le_bytes()); // disk
            h.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
            h.extend_from_slice(&(0o100_644u32 << 16).to_le_bytes()); // -rw-r--r--
            let offset32 = if zip64 { u32::MAX } else { e.offset as u32 };
            h.extend_from_slice(&offset32.to_le_bytes());
            h.extend_from_slice(&e.name);
            h.extend_from_slice(&extra);
            self.put(&h)?;
        }
        let cd_size = self.offset - cd_start;
        let count = entries.len() as u64;

        let need64 =
            count >= 0xFFFF || cd_start >= u64::from(u32::MAX) || cd_size >= u64::from(u32::MAX);
        if need64 {
            let eocd64 = self.offset;
            let mut z = Vec::with_capacity(56 + 20);
            z.extend_from_slice(&ZIP64_END_OF_CENTRAL_DIR.to_le_bytes());
            z.extend_from_slice(&44u64.to_le_bytes());
            z.extend_from_slice(&(MADE_BY_UNIX | VERSION_ZIP64).to_le_bytes());
            z.extend_from_slice(&VERSION_ZIP64.to_le_bytes());
            z.extend_from_slice(&0u32.to_le_bytes());
            z.extend_from_slice(&0u32.to_le_bytes());
            z.extend_from_slice(&count.to_le_bytes());
            z.extend_from_slice(&count.to_le_bytes());
            z.extend_from_slice(&cd_size.to_le_bytes());
            z.extend_from_slice(&cd_start.to_le_bytes());
            z.extend_from_slice(&ZIP64_LOCATOR.to_le_bytes());
            z.extend_from_slice(&0u32.to_le_bytes());
            z.extend_from_slice(&eocd64.to_le_bytes());
            z.extend_from_slice(&1u32.to_le_bytes());
            self.put(&z)?;
        }
        let clamp16 = |v: u64| if need64 { 0xFFFF } else { v as u16 };
        let clamp32 = |v: u64| if need64 { u32::MAX } else { v as u32 };
        let mut e = Vec::with_capacity(22);
        e.extend_from_slice(&END_OF_CENTRAL_DIR.to_le_bytes());
        e.extend_from_slice(&0u16.to_le_bytes());
        e.extend_from_slice(&0u16.to_le_bytes());
        e.extend_from_slice(&clamp16(count).to_le_bytes());
        e.extend_from_slice(&clamp16(count).to_le_bytes());
        e.extend_from_slice(&clamp32(cd_size).to_le_bytes());
        e.extend_from_slice(&clamp32(cd_start).to_le_bytes());
        e.extend_from_slice(&0u16.to_le_bytes());
        self.put(&e)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn archive_opens_with_a_standard_reader() {
        let when = DosTime::new(2026, 12, 16, 18, 30, 12);
        let mut z = ZipStore::new(Vec::new());
        z.add("Hochzeit/0001.jpg", b"\xFF\xD8hello\xFF\xD9", when)
            .unwrap();
        z.add("Hochzeit/Café.jpg", &[7u8; 5000], when).unwrap();
        let bytes = z.finish().unwrap();

        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 2);
        let mut first = archive.by_index(0).unwrap();
        assert_eq!(first.name(), "Hochzeit/0001.jpg");
        let mut data = Vec::new();
        first.read_to_end(&mut data).unwrap();
        assert_eq!(data, b"\xFF\xD8hello\xFF\xD9");
        drop(first);
        let second = archive.by_name("Hochzeit/Café.jpg").unwrap();
        assert_eq!(second.size(), 5000);
        let dt = second.last_modified().unwrap();
        assert_eq!((dt.year(), dt.month(), dt.day()), (2026, 12, 16));
        assert_eq!((dt.hour(), dt.minute()), (18, 30));
    }

    #[test]
    fn many_entries_use_zip64_records() {
        let mut z = ZipStore::new(Vec::new());
        for i in 0..70_000 {
            z.add(&format!("{i}.jpg"), b"x", DosTime::default())
                .unwrap();
        }
        let bytes = z.finish().unwrap();
        let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 70_000);
    }
}
