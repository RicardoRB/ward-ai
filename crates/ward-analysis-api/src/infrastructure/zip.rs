//! A reader of ZIP archives (jars, the OSV `all.zip`): the names of the entries and the bytes of
//! one entry, stored or deflated, ZIP64 included. It reads only what Ward needs, so it never
//! extracts to disk, follows links or applies permissions. Encrypted entries are an error.
use flate2::read::DeflateDecoder;
use flate2::Crc;
use std::fmt;
use std::io::{self, Read, Seek, SeekFrom};

const END: u32 = 0x0605_4b50;
const END64: u32 = 0x0606_4b50;
const LOCATOR64: u32 = 0x0706_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
const END_LEN: usize = 22;
const LOCATOR64_SIZE: usize = 20;
const LOCATOR64_LEN: u64 = LOCATOR64_SIZE as u64;
/// Bytes of a 32-bit field.
const U32_LEN: usize = 4;
/// Bytes of a 64-bit field.
const U64_LEN: usize = 8;
/// Where the central directory size sits in the end record.
const END_DIRECTORY_LENGTH_AT: usize = 12;
/// Where the ZIP64 end record offset sits in the ZIP64 locator.
const LOCATOR64_END_AT: usize = 8;
/// Bytes of the fixed part of the ZIP64 end record.
const END64_LEN: usize = 56;
/// Where the entry count, directory size and directory offset sit in the ZIP64 end record.
const END64_COUNT_AT: usize = 32;
const END64_LENGTH_AT: usize = 40;
const END64_OFFSET_AT: usize = 48;
/// Bytes of the id and length that head each extra field.
const EXTRA_HEADER_LEN: usize = 4;
/// Where the name length, extra length, compressed size, size and local header offset sit in a
/// central directory entry.
const CENTRAL_NAME_LEN_AT: usize = 28;
const CENTRAL_EXTRA_LEN_AT: usize = 30;
const CENTRAL_COMPRESSED_AT: usize = 20;
const CENTRAL_SIZE_AT: usize = 24;
const CENTRAL_OFFSET_AT: usize = 42;
/// Where the name length and extra length sit in a local header.
const LOCAL_NAME_LEN_AT: usize = 26;
const LOCAL_EXTRA_LEN_AT: usize = 28;
/// The version needed to extract, as the archives of the tests write it.
const VERSION_NEEDED: u16 = 20;
/// The size of the ZIP64 end record after its size field.
const END64_RECORD_SIZE: u64 = 44;
const CENTRAL_LEN: usize = 46;
const LOCAL_LEN: usize = 30;
const MAX_COMMENT: u64 = 0xFFFF;
const ZIP64_EXTRA: u16 = 0x0001;
const FULL16: u64 = 0xFFFF;
const FULL32: u64 = 0xFFFF_FFFF;
const ENCRYPTED: u16 = 1;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// Why an archive or one of its entries could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipError(pub &'static str);

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ZipError {}

impl From<io::Error> for ZipError {
    fn from(_: io::Error) -> Self {
        ZipError("truncated archive")
    }
}

struct Entry {
    name: String,
    flags: u16,
    method: u16,
    crc: u32,
    compressed: u64,
    size: u64,
    offset: u64,
}

/// The entries of an archive read from `source`, in the order of its central directory.
pub struct ZipReader<R> {
    source: R,
    entries: Vec<Entry>,
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, ZipError> {
    bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(ZipError("truncated archive"))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, ZipError> {
    bytes.get(at..at + U32_LEN).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(ZipError("truncated archive"))
}

fn u64_at(bytes: &[u8], at: usize) -> Result<u64, ZipError> {
    Ok(u64::from(u32_at(bytes, at)?) | (u64::from(u32_at(bytes, at + U32_LEN)?) << u32::BITS))
}

fn read_at<R: Read + Seek>(source: &mut R, at: u64, len: usize) -> Result<Vec<u8>, ZipError> {
    source.seek(SeekFrom::Start(at))?;
    let mut bytes = vec![0; len];
    source.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn size(value: u64) -> Result<usize, ZipError> {
    usize::try_from(value).map_err(|_| ZipError("entry too large"))
}

/// The count, size and offset of the central directory, from the end records.
fn directory<R: Read + Seek>(source: &mut R) -> Result<(u64, u64, u64), ZipError> {
    let len = source.seek(SeekFrom::End(0))?;
    let tail_start = len.saturating_sub(MAX_COMMENT + END_LEN as u64);
    let tail = read_at(source, tail_start, size(len - tail_start)?)?;
    let at = (0..=tail.len().saturating_sub(END_LEN))
        .rev()
        .find(|&at| u32_at(&tail, at) == Ok(END))
        .ok_or(ZipError("not an archive"))?;
    let count = u64::from(u16_at(&tail, at + 10)?);
    let length = u64::from(u32_at(&tail, at + END_DIRECTORY_LENGTH_AT)?);
    let offset = u64::from(u32_at(&tail, at + 16)?);
    if count != FULL16 && length != FULL32 && offset != FULL32 {
        return Ok((count, length, offset));
    }
    let locator = read_at(source, (tail_start + at as u64).checked_sub(LOCATOR64_LEN).ok_or(ZipError("not an archive"))?, LOCATOR64_SIZE)?;
    if u32_at(&locator, 0)? != LOCATOR64 {
        return Err(ZipError("not an archive"));
    }
    let end = read_at(source, u64_at(&locator, LOCATOR64_END_AT)?, END64_LEN)?;
    if u32_at(&end, 0)? != END64 {
        return Err(ZipError("not an archive"));
    }
    Ok((u64_at(&end, END64_COUNT_AT)?, u64_at(&end, END64_LENGTH_AT)?, u64_at(&end, END64_OFFSET_AT)?))
}

/// The sizes and offset that the ZIP64 extra field holds in place of the full 32-bit values.
fn widen(extra: &[u8], entry: &mut Entry) -> Result<(), ZipError> {
    let mut at = 0;
    while at + EXTRA_HEADER_LEN <= extra.len() {
        let (id, len) = (u16_at(extra, at)?, usize::from(u16_at(extra, at + 2)?));
        if id == ZIP64_EXTRA {
            let mut field = at + EXTRA_HEADER_LEN;
            for value in [&mut entry.size, &mut entry.compressed, &mut entry.offset] {
                if *value == FULL32 {
                    *value = u64_at(extra, field)?;
                    field += U64_LEN;
                }
            }
            return Ok(());
        }
        at += EXTRA_HEADER_LEN + len;
    }
    Ok(())
}

fn entries(directory: &[u8], count: u64) -> Result<Vec<Entry>, ZipError> {
    let mut found = Vec::with_capacity(size(count.min(FULL16))?);
    let mut at = 0;
    for _ in 0..count {
        if u32_at(directory, at)? != CENTRAL {
            return Err(ZipError("broken central directory"));
        }
        let name_len = usize::from(u16_at(directory, at + CENTRAL_NAME_LEN_AT)?);
        let extra_len = usize::from(u16_at(directory, at + CENTRAL_EXTRA_LEN_AT)?);
        let comment_len = usize::from(u16_at(directory, at + 32)?);
        let name = directory.get(at + CENTRAL_LEN..at + CENTRAL_LEN + name_len).ok_or(ZipError("truncated archive"))?;
        let extra_at = at + CENTRAL_LEN + name_len;
        let extra = directory.get(extra_at..extra_at + extra_len).ok_or(ZipError("truncated archive"))?;
        let mut entry = Entry {
            name: String::from_utf8_lossy(name).into_owned(),
            flags: u16_at(directory, at + 8)?,
            method: u16_at(directory, at + 10)?,
            crc: u32_at(directory, at + 16)?,
            compressed: u64::from(u32_at(directory, at + CENTRAL_COMPRESSED_AT)?),
            size: u64::from(u32_at(directory, at + CENTRAL_SIZE_AT)?),
            offset: u64::from(u32_at(directory, at + CENTRAL_OFFSET_AT)?),
        };
        widen(extra, &mut entry)?;
        found.push(entry);
        at = extra_at + extra_len + comment_len;
    }
    Ok(found)
}

impl<R: Read + Seek> ZipReader<R> {
    /// The archive of `source`; bytes without a readable central directory are an error.
    pub fn new(mut source: R) -> Result<Self, ZipError> {
        let (count, length, offset) = directory(&mut source)?;
        let directory = read_at(&mut source, offset, size(length)?)?;
        let entries = entries(&directory, count)?;
        Ok(Self { source, entries })
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the archive holds no entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The name of each entry, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name.as_str())
    }

    /// The name, CRC-32 and size of each entry, in order, as the central directory records them.
    pub fn checksums(&self) -> impl Iterator<Item = (&str, u32, u64)> {
        self.entries.iter().map(|entry| (entry.name.as_str(), entry.crc, entry.size))
    }

    /// The bytes of entry `index`, checked against its size and CRC-32.
    pub fn contents(&mut self, index: usize) -> Result<Vec<u8>, ZipError> {
        let entry = self.entries.get(index).ok_or(ZipError("no such entry"))?;
        if entry.flags & ENCRYPTED != 0 {
            return Err(ZipError("encrypted entry"));
        }
        let local = read_at(&mut self.source, entry.offset, LOCAL_LEN)?;
        if u32_at(&local, 0)? != LOCAL {
            return Err(ZipError("broken local header"));
        }
        let skip = u64::from(u16_at(&local, LOCAL_NAME_LEN_AT)?) + u64::from(u16_at(&local, LOCAL_EXTRA_LEN_AT)?);
        let data = read_at(&mut self.source, entry.offset + LOCAL_LEN as u64 + skip, size(entry.compressed)?)?;
        let mut bytes = Vec::with_capacity(size(entry.size.min(FULL32))?);
        match entry.method {
            STORED => bytes = data,
            DEFLATED => {
                DeflateDecoder::new(data.as_slice()).take(entry.size + 1).read_to_end(&mut bytes)?;
            }
            _ => return Err(ZipError("unsupported compression")),
        }
        let mut crc = Crc::new();
        crc.update(&bytes);
        if bytes.len() as u64 != entry.size || crc.sum() != entry.crc {
            return Err(ZipError("corrupt entry"));
        }
        Ok(bytes)
    }
}

/// An archive of stored entries, as a test builds a jar or an OSV archive.
#[must_use]
pub fn stored_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    archive(entries, STORED, false)
}

fn le32(value: usize) -> [u8; 4] {
    u32::try_from(value).unwrap_or(u32::MAX).to_le_bytes()
}

fn le16(value: usize) -> [u8; 2] {
    u16::try_from(value).unwrap_or(u16::MAX).to_le_bytes()
}

fn packed(body: &[u8], method: u16) -> Vec<u8> {
    if method != DEFLATED {
        return body.to_vec();
    }
    let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    io::Write::write_all(&mut encoder, body).and_then(|()| encoder.finish()).unwrap_or_default()
}

fn archive(entries: &[(&str, &[u8])], method: u16, zip64: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, body) in entries {
        let mut crc = Crc::new();
        crc.update(body);
        let data = packed(body, method);
        let offset = le32(out.len());
        let common = [&VERSION_NEEDED.to_le_bytes()[..], &[0; 2], &method.to_le_bytes(), &[0; 4], &crc.sum().to_le_bytes(), &le32(data.len()), &le32(body.len()), &le16(name.len()), &[0; 2]].concat();
        out.extend([&LOCAL.to_le_bytes()[..], &common, name.as_bytes(), &data].concat());
        central.extend([&CENTRAL.to_le_bytes()[..], &VERSION_NEEDED.to_le_bytes(), &common, &[0; 10], &offset, name.as_bytes()].concat());
    }
    let (start, length, count) = (out.len(), central.len(), entries.len());
    out.extend(central);
    if zip64 {
        let end64 = out.len() as u64;
        let wide = |value: usize| (value as u64).to_le_bytes();
        out.extend([&END64.to_le_bytes()[..], &END64_RECORD_SIZE.to_le_bytes(), &[0; 12], &wide(count), &wide(count), &wide(length), &wide(start)].concat());
        out.extend([&LOCATOR64.to_le_bytes()[..], &[0; 4], &end64.to_le_bytes(), &1_u32.to_le_bytes()].concat());
        out.extend([&END.to_le_bytes()[..], &[0; 4], &[0xFF; 12], &[0; 2]].concat());
    } else {
        out.extend([&END.to_le_bytes()[..], &[0; 4], &le16(count), &le16(count), &le32(length), &le32(start), &[0; 2]].concat());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn read(bytes: Vec<u8>) -> ZipReader<Cursor<Vec<u8>>> {
        ZipReader::new(Cursor::new(bytes)).expect("archive")
    }

    fn central_flags(bytes: &[u8]) -> usize {
        u32_at(bytes, bytes.len() - END_LEN + 16).expect("offset") as usize + 8
    }

    #[test]
    fn stored_entries_give_their_names_and_bytes() {
        let mut zip = read(stored_archive(&[("a/B.class", b"one"), ("c.json", b"")]));
        assert_eq!(zip.names().collect::<Vec<_>>(), ["a/B.class", "c.json"]);
        assert_eq!(zip.contents(0), Ok(b"one".to_vec()));
        assert_eq!(zip.contents(1), Ok(Vec::new()));
        assert_eq!(zip.contents(2), Err(ZipError("no such entry")));
    }

    #[test]
    fn the_zip64_end_records_are_read() {
        let mut zip = read(archive(&[("x", b"zip64")], STORED, true));
        assert_eq!(zip.len(), 1);
        assert_eq!(zip.contents(0), Ok(b"zip64".to_vec()));
    }

    #[test]
    fn a_deflated_entry_is_inflated_and_checked() {
        let body = b"deflated deflated deflated deflated".as_slice();
        let mut zip = read(archive(&[("d", body)], DEFLATED, false));
        assert_eq!(zip.contents(0), Ok(body.to_vec()));
    }

    #[test]
    fn broken_bytes_are_refused() {
        assert_eq!(ZipReader::new(Cursor::new(b"nope".to_vec())).err(), Some(ZipError("not an archive")));
        let mut bytes = stored_archive(&[("a", b"abc")]);
        bytes[LOCAL_LEN + 1] ^= 1;
        assert_eq!(read(bytes.clone()).contents(0), Err(ZipError("corrupt entry")));
        let flags = central_flags(&bytes);
        bytes[flags] = 1;
        assert_eq!(read(bytes).contents(0), Err(ZipError("encrypted entry")));
        let mut other = stored_archive(&[("a", b"abc")]);
        let method = central_flags(&other) + 2;
        other[method] = 12;
        assert_eq!(read(other).contents(0), Err(ZipError("unsupported compression")));
        let truncated = stored_archive(&[("a", b"abc")]);
        assert!(ZipReader::new(Cursor::new(truncated[..truncated.len() - 1].to_vec())).is_err());
    }
}
