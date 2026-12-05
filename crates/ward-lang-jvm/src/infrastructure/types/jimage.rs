//! Reads the classes of a JDK from its `lib/modules` image (the `jimage` format of JDK 9 and
//! later): a header, a perfect-hash index of every resource, and the resources themselves. An
//! image whose resources are compressed reads as holding no class.
use crate::domain::types::JvmLibrary;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const MAGIC: u32 = 0xCAFE_DADA;
const HEADER: usize = 28;
const HASH_MULTIPLIER: u32 = 0x0100_0193;
const MODULES: [&str; 28] = [
    "java.base", "java.sql", "java.xml", "java.logging", "java.desktop", "java.net.http", "java.management",
    "java.naming", "java.prefs", "java.compiler", "java.rmi", "java.scripting", "java.security.sasl",
    "java.security.jgss", "java.xml.crypto", "java.datatransfer", "java.instrument", "java.sql.rowset",
    "java.transaction.xa", "java.management.rmi", "java.smartcardio", "jdk.httpserver", "jdk.unsupported",
    "jdk.jfr", "jdk.management", "jdk.net", "jdk.compiler", "jdk.jartool",
];
const ROOTS: [&str; 5] = ["java.", "javax.", "jdk.", "sun.", "com.sun."];

/// The location of one resource in the image.
struct Location {
    offset: u64,
    compressed: u64,
    size: u64,
}

struct Index {
    swap: bool,
    table_length: usize,
    redirect: Vec<u8>,
    offsets: Vec<u8>,
    locations: Vec<u8>,
    strings: Vec<u8>,
    content_at: u64,
}

/// A JDK image opened for reading.
pub struct JdkImage {
    index: Index,
    file: Mutex<File>,
    known: Mutex<HashMap<String, bool>>,
}

impl JdkImage {
    /// The image at `path` (`<jdk>/lib/modules`), none when it is not readable as a jimage.
    #[must_use]
    pub fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut header = [0u8; HEADER];
        file.read_exact(&mut header).ok()?;
        let swap = word(&header, 0, false) != MAGIC;
        if swap && word(&header, 0, true) != MAGIC {
            return None;
        }
        let table_length = word(&header, 16, swap) as usize;
        let locations_size = word(&header, 20, swap) as usize;
        let strings_size = word(&header, 24, swap) as usize;
        let size = table_length * 8 + locations_size + strings_size;
        let mut body = vec![0u8; size];
        file.read_exact(&mut body).ok()?;
        let (redirect, rest) = body.split_at(table_length * 4);
        let (offsets, rest) = rest.split_at(table_length * 4);
        let (locations, strings) = rest.split_at(locations_size);
        let index = Index {
            swap,
            table_length,
            redirect: redirect.to_vec(),
            offsets: offsets.to_vec(),
            locations: locations.to_vec(),
            strings: strings.to_vec(),
            content_at: (HEADER + size) as u64,
        };
        Some(Self { index, file: Mutex::new(file), known: Mutex::new(HashMap::new()) })
    }

    /// The image of the JDK `JAVA_HOME` names, else of the `java` first on the `PATH`.
    #[must_use]
    pub fn from_environment() -> Option<Self> {
        java_homes().into_iter().find_map(|home| Self::open(&home.join("lib").join("modules")))
    }

    fn locate(&self, resource: &str) -> Option<Location> {
        let index = &self.index;
        if index.table_length == 0 {
            return None;
        }
        let hashed = hash(resource, HASH_MULTIPLIER) as usize % index.table_length;
        let value = word(&index.redirect, hashed * 4, index.swap) as i32;
        let slot = match value {
            0 => return None,
            negative if negative < 0 => (-1 - negative) as usize,
            seed => hash(resource, seed as u32) as usize % index.table_length,
        };
        let start = word(&index.offsets, slot * 4, index.swap) as usize;
        let location = parse_location(index, start)?;
        (location.0 == resource).then_some(location.1)
    }

    fn resource_of(&self, binary: &str) -> Option<(String, Location)> {
        let path = binary.replace('.', "/");
        MODULES.iter().find_map(|module| {
            let resource = format!("/{module}/{path}.class");
            self.locate(&resource).map(|location| (resource, location))
        })
    }
}

impl JvmLibrary for JdkImage {
    fn class_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        let (_, location) = self.resource_of(binary)?;
        if location.compressed != 0 {
            return None;
        }
        let mut bytes = vec![0u8; usize::try_from(location.size).ok()?];
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.seek(SeekFrom::Start(self.index.content_at + location.offset)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }

    fn exists(&self, binary: &str) -> bool {
        if !ROOTS.iter().any(|root| binary.starts_with(root)) {
            return false;
        }
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = known.get(binary) {
            return *found;
        }
        let found = self.resource_of(binary).is_some();
        known.insert(binary.to_owned(), found);
        found
    }
}

fn word(bytes: &[u8], at: usize, swap: bool) -> u32 {
    let raw: [u8; 4] = bytes.get(at..at + 4).and_then(|slice| slice.try_into().ok()).unwrap_or([0; 4]);
    if swap { u32::from_be_bytes(raw) } else { u32::from_le_bytes(raw) }
}

fn hash(name: &str, seed: u32) -> u32 {
    name.bytes().fold(seed, |acc, byte| acc.wrapping_mul(HASH_MULTIPLIER) ^ u32::from(byte)) & 0x7FFF_FFFF
}

/// Reads the attributes of a location and joins its name back together.
fn parse_location(index: &Index, start: usize) -> Option<(String, Location)> {
    let mut attributes = [0u64; 8];
    let mut at = start;
    loop {
        let data = *index.locations.get(at)?;
        let kind = usize::from(data >> 3);
        if kind == 0 {
            break;
        }
        let length = usize::from(data & 7) + 1;
        let value = index.locations.get(at + 1..at + 1 + length)?.iter().fold(0u64, |acc, byte| acc << 8 | u64::from(*byte));
        *attributes.get_mut(kind)? = value;
        at += 1 + length;
    }
    let string = |offset: u64| -> Option<String> {
        let tail = index.strings.get(usize::try_from(offset).ok()?..)?;
        let end = tail.iter().position(|byte| *byte == 0)?;
        String::from_utf8(tail[..end].to_vec()).ok()
    };
    let (module, parent, base, extension) = (string(attributes[1])?, string(attributes[2])?, string(attributes[3])?, string(attributes[4])?);
    let mut name = String::new();
    if !module.is_empty() {
        name.push_str(&format!("/{module}/"));
    }
    if !parent.is_empty() {
        name.push_str(&format!("{parent}/"));
    }
    name.push_str(&base);
    if !extension.is_empty() {
        name.push_str(&format!(".{extension}"));
    }
    Some((name, Location { offset: attributes[5], compressed: attributes[6], size: attributes[7] }))
}

fn java_homes() -> Vec<PathBuf> {
    let mut homes = Vec::new();
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        homes.push(PathBuf::from(home));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    for directory in std::env::split_paths(&path) {
        if let Ok(real) = directory.join("java").canonicalize() {
            homes.extend(real.parent().and_then(Path::parent).map(Path::to_path_buf));
        }
    }
    homes
}
