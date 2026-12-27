//! Reads the classes of a JDK from its `lib/modules` image (the `jimage` format of JDK 9 and
//! later): a header, a perfect-hash index of every resource, and the resources themselves. An
//! image whose resources are compressed reads as holding no class.
use crate::domain::types::JvmLibrary;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::File;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

/// The offsets in the header of the table length, the size of the locations and the size of the strings.
const TABLE_LENGTH_OFFSET: usize = 16;
const LOCATIONS_SIZE_OFFSET: usize = 20;
const STRINGS_SIZE_OFFSET: usize = 24;
/// The bytes of one number of the image.
const WORD: usize = 4;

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
    /// The digest of the `release` file of the JDK and of the size of the image.
    digest: u64,
}

impl JdkImage {
    /// The image at `path` (`<jdk>/lib/modules`), none when it is not readable as a jimage.
    #[must_use]
    pub fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut header = [0_u8; HEADER];
        file.read_exact(&mut header).ok()?;
        let swap = word(&header, 0, false) != MAGIC;
        if swap && word(&header, 0, true) != MAGIC {
            return None;
        }
        let table_length = word(&header, TABLE_LENGTH_OFFSET, swap) as usize;
        let locations_size = word(&header, LOCATIONS_SIZE_OFFSET, swap) as usize;
        let strings_size = word(&header, STRINGS_SIZE_OFFSET, swap) as usize;
        let size = table_length * 8 + locations_size + strings_size;
        let mut body = vec![0_u8; size];
        file.read_exact(&mut body).ok()?;
        let (redirect, rest) = body.split_at(table_length * WORD);
        let (offsets, rest) = rest.split_at(table_length * WORD);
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
        let digest = stamp(path, &file);
        Some(Self { index, file: Mutex::new(file), known: Mutex::new(HashMap::new()), digest })
    }

    /// The image of the JDK `JAVA_HOME` names, else of the `java` on the `PATH` (through its
    /// links), else, on macOS, of the JDK `/usr/libexec/java_home` names.
    #[must_use]
    pub fn from_environment() -> Option<Self> {
        Self::with_home().map(|(image, _)| image)
    }

    /// The image [`JdkImage::from_environment`] finds, with the home of its JDK.
    #[must_use]
    pub fn with_home() -> Option<(Self, PathBuf)> {
        discover(&SystemHost, |home| Some((Self::open(&home.join("lib").join("modules"))?, home.to_path_buf())))
    }

    fn locate(&self, resource: &str) -> Option<Location> {
        let index = &self.index;
        if index.table_length == 0 {
            return None;
        }
        let hashed = hash(resource, HASH_MULTIPLIER) as usize % index.table_length;
        let value = word(&index.redirect, hashed * WORD, index.swap) as i32;
        let slot = match value {
            0 => return None,
            negative if negative < 0 => (-1 - negative) as usize,
            seed => hash(resource, seed as u32) as usize % index.table_length,
        };
        let start = word(&index.offsets, slot * WORD, index.swap) as usize;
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

/// What tells the JDK of the image at `path`, read from `file`, apart from another: the `release`
/// file of its home, which names its version, and the size of the image.
fn stamp(path: &Path, file: &File) -> u64 {
    let release = path.parent().and_then(Path::parent).and_then(|home| std::fs::read(home.join("release")).ok());
    BuildHasherDefault::<DefaultHasher>::default().hash_one((release, file.metadata().map(|found| found.len()).ok()))
}

impl JvmLibrary for JdkImage {
    fn digest(&self) -> u64 {
        self.digest
    }

    fn class_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        let (_, location) = self.resource_of(binary)?;
        if location.compressed != 0 {
            return None;
        }
        let mut bytes = vec![0_u8; usize::try_from(location.size).ok()?];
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
    let raw: [u8; WORD] = bytes.get(at..at + WORD).and_then(|slice| slice.try_into().ok()).unwrap_or([0; WORD]);
    if swap { u32::from_be_bytes(raw) } else { u32::from_le_bytes(raw) }
}

fn hash(name: &str, seed: u32) -> u32 {
    name.bytes().fold(seed, |acc, byte| acc.wrapping_mul(HASH_MULTIPLIER) ^ u32::from(byte)) & 0x7FFF_FFFF
}

/// Reads the attributes of a location and joins its name back together.
fn parse_location(index: &Index, start: usize) -> Option<(String, Location)> {
    let mut attributes = [0_u64; 8];
    let mut at = start;
    loop {
        let data = *index.locations.get(at)?;
        let kind = usize::from(data >> 3);
        if kind == 0 {
            break;
        }
        let length = usize::from(data & 7) + 1;
        let value = index.locations.get(at + 1..at + 1 + length)?.iter().fold(0_u64, |acc, byte| acc << 8 | u64::from(*byte));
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

/// What the discovery of a JDK reads from the machine.
trait Host {
    fn var(&self, name: &str) -> Option<OsString>;
    /// The path with its links resolved, none when it does not exist.
    fn real_path(&self, path: &Path) -> Option<PathBuf>;
    /// The home `/usr/libexec/java_home` prints, on macOS only.
    fn macos_java_home(&self) -> Option<PathBuf>;
}

struct SystemHost;

impl Host for SystemHost {
    fn var(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    fn real_path(&self, path: &Path) -> Option<PathBuf> {
        path.canonicalize().ok()
    }

    fn macos_java_home(&self) -> Option<PathBuf> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let output = Command::new("/usr/libexec/java_home").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        let printed = String::from_utf8(output.stdout).ok()?;
        (output.status.success() && !printed.trim().is_empty()).then(|| PathBuf::from(printed.trim()))
    }
}

/// The first candidate home that `open` accepts: `JAVA_HOME`, then the home of the `java` on the
/// `PATH`, then the macOS `java_home` tool, which only runs when the others gave nothing. The
/// source that was taken is logged, never the environment.
fn discover<T>(host: &dyn Host, open: impl Fn(&Path) -> Option<T>) -> Option<T> {
    let variable = host.var("JAVA_HOME").filter(|home| !home.is_empty()).map(PathBuf::from).into_iter().map(|home| ("JAVA_HOME", home));
    let path = host.var("PATH").unwrap_or_default();
    let on_path: Vec<PathBuf> = std::env::split_paths(&path)
        .filter_map(|directory| host.real_path(&directory.join(format!("java{}", std::env::consts::EXE_SUFFIX))))
        .filter_map(|java| Some(java.parent()?.parent()?.to_path_buf()))
        .collect();
    let tool = std::iter::once_with(|| host.macos_java_home()).flatten().map(|home| ("java_home", home));
    variable.chain(on_path.into_iter().map(|home| ("PATH", home))).chain(tool).find_map(|(source, home)| {
        let opened = open(&home)?;
        log::debug!("event=jdk-image source={source}");
        Some(opened)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::HashMap;

    struct Fake {
        vars: HashMap<&'static str, &'static str>,
        links: HashMap<PathBuf, PathBuf>,
        tool: Option<&'static str>,
        asked: Cell<bool>,
    }

    impl Fake {
        fn new(vars: &[(&'static str, &'static str)], links: &[(&str, &str)], tool: Option<&'static str>) -> Self {
            Self {
                vars: vars.iter().copied().collect(),
                links: links.iter().map(|(from, to)| (PathBuf::from(from), PathBuf::from(to))).collect(),
                tool,
                asked: Cell::new(false),
            }
        }
    }

    impl Host for Fake {
        fn var(&self, name: &str) -> Option<OsString> {
            self.vars.get(name).map(OsString::from)
        }

        fn real_path(&self, path: &Path) -> Option<PathBuf> {
            self.links.get(path).cloned()
        }

        fn macos_java_home(&self) -> Option<PathBuf> {
            self.asked.set(true);
            self.tool.map(PathBuf::from)
        }
    }

    fn only(jdks: &'static [&str]) -> impl Fn(&Path) -> Option<PathBuf> {
        move |home| jdks.iter().any(|jdk| Path::new(jdk) == home).then(|| home.to_path_buf())
    }

    #[test]
    fn the_stamp_of_an_image_changes_with_the_release_file_of_its_jdk() {
        let home = std::env::temp_dir().join(format!("ward-jdk-stamp-{}", std::process::id()));
        std::fs::create_dir_all(home.join("lib")).expect("lib");
        let image = home.join("lib").join("modules");
        std::fs::write(&image, b"image").expect("image");
        let of = |release: &str| {
            std::fs::write(home.join("release"), release).expect("release");
            stamp(&image, &File::open(&image).expect("open"))
        };
        let first = of("JAVA_VERSION=\"21\"");
        assert_eq!(of("JAVA_VERSION=\"21\""), first);
        assert_ne!(of("JAVA_VERSION=\"25\""), first);
        std::fs::remove_dir_all(home).expect("the scratch folder is removed");
    }

    #[test]
    fn java_home_wins_and_the_tool_is_not_run_when_something_earlier_is_found() {
        let host = Fake::new(&[("JAVA_HOME", "/jdk-a"), ("PATH", "/bin")], &[("/bin/java", "/jdk-b/bin/java")], Some("/jdk-c"));
        assert_eq!(discover(&host, only(&["/jdk-a", "/jdk-b", "/jdk-c"])), Some(PathBuf::from("/jdk-a")));
        assert!(!host.asked.get());
    }

    #[test]
    fn an_unusable_java_home_falls_to_the_java_on_the_path_through_its_links() {
        let path = if cfg!(windows) { "/shim;/bin" } else { "/shim:/bin" };
        let java = format!("/bin/java{}", std::env::consts::EXE_SUFFIX);
        let host = Fake::new(&[("JAVA_HOME", "/gone"), ("PATH", path)], &[(&java, "/jdk-b/bin/java")], Some("/jdk-c"));
        assert_eq!(discover(&host, only(&["/jdk-b", "/jdk-c"])), Some(PathBuf::from("/jdk-b")));
        assert!(!host.asked.get());
    }

    #[test]
    fn the_macos_tool_is_the_last_resort_and_nothing_found_is_none() {
        let host = Fake::new(&[("JAVA_HOME", ""), ("PATH", "/usr/bin")], &[("/usr/bin/java", "/usr/bin/java")], Some("/jdk-c"));
        assert_eq!(discover(&host, only(&["/jdk-c"])), Some(PathBuf::from("/jdk-c")));
        assert!(host.asked.get());
        assert_eq!(discover(&Fake::new(&[], &[], None), only(&["/jdk-c"])), None);
    }
}
