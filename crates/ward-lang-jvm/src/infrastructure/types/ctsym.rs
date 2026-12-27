//! The JDK classes as an older Java release declares them: the signatures of `lib/ct.sym`, the
//! data `javac --release N` compiles against, in front of the JDK image. A type whose supertypes
//! changed later (`java.lang.Process` became `Closeable` in Java 26) then reads as the project's
//! release has it, not as the JDK Ward runs on has it.
//!
//! `ct.sym` is a zip of `<releases>/<module>/<package path>/<Class>.sig` class files, where
//! `<releases>` names each release that shares the file by one character (`8`, `9`, `A` for 10,
//! `B` for 11, ...). A class it does not hold for the release (an internal class) reads from the
//! image.
use super::jimage::JdkImage;
use crate::domain::types::JvmLibrary;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::infrastructure::zip::ZipReader;

const SIGNATURE: &str = ".sig";
const FIRST_LETTER_RELEASE: u32 = 10;

/// The JDK image under the signatures of one release.
pub struct ReleaseLibrary {
    image: Arc<dyn JvmLibrary>,
    archive: Mutex<ZipReader<File>>,
    signatures: HashMap<String, usize>,
    /// The digest of the image and of the signatures of the release.
    digest: u64,
}

impl ReleaseLibrary {
    /// The signatures of `release` in `ct_sym` over `image`; none when the file is not readable or
    /// holds nothing for the release (one older than it keeps, or the running JDK's own or newer).
    #[must_use]
    pub fn open(image: Arc<dyn JvmLibrary>, ct_sym: &Path, release: u32) -> Option<Self> {
        let letter = release_letter(release)?;
        let archive = ZipReader::new(File::open(ct_sym).ok()?).ok()?;
        let signatures: HashMap<String, usize> = archive
            .names()
            .enumerate()
            .filter_map(|(index, name)| {
                let (releases, rest) = name.split_once('/')?;
                let (_module, path) = rest.split_once('/')?;
                let class = path.strip_suffix(SIGNATURE)?;
                releases.contains(letter).then(|| (class.replace('/', "."), index))
            })
            .collect();
        let digest = signature_digest(image.digest(), &archive, &signatures);
        (!signatures.is_empty()).then(|| Self { image, archive: Mutex::new(archive), signatures, digest })
    }
}

/// The digest of `image` and of the checksums of the `signatures` that `archive` holds.
fn signature_digest(image: u64, archive: &ZipReader<File>, signatures: &HashMap<String, usize>) -> u64 {
    let checksums: Vec<(u32, u64)> = archive.checksums().map(|(_, crc, size)| (crc, size)).collect();
    let mut classes: Vec<(&String, Option<&(u32, u64)>)> = signatures.iter().map(|(class, index)| (class, checksums.get(*index))).collect();
    classes.sort();
    BuildHasherDefault::<DefaultHasher>::default().hash_one((image, classes))
}

impl JvmLibrary for ReleaseLibrary {
    fn class_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        match self.signatures.get(binary) {
            Some(index) => self.archive.lock().unwrap_or_else(PoisonError::into_inner).contents(*index).ok(),
            None => self.image.class_bytes(binary),
        }
    }

    fn code_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        self.image.code_bytes(binary)
    }

    fn exists(&self, binary: &str) -> bool {
        self.signatures.contains_key(binary) || self.image.exists(binary)
    }

    fn digest(&self) -> u64 {
        self.digest
    }
}

/// The character `ct.sym` names `release` by.
fn release_letter(release: u32) -> Option<char> {
    if release < FIRST_LETTER_RELEASE {
        char::from_digit(release, FIRST_LETTER_RELEASE)
    } else {
        char::from_u32(u32::from('A') + release - FIRST_LETTER_RELEASE).filter(char::is_ascii_uppercase)
    }
}

/// The classes of the JDK found as [`JdkImage::from_environment`] finds it, as `release` declares
/// them when it is known and the JDK's `ct.sym` holds it, else as the JDK itself declares them.
#[must_use]
pub fn jdk_for_release(release: Option<u32>) -> Option<Arc<dyn JvmLibrary>> {
    let (image, home) = JdkImage::with_home()?;
    let image: Arc<dyn JvmLibrary> = Arc::new(image);
    let signed = release.and_then(|release| ReleaseLibrary::open(Arc::clone(&image), &home.join("lib").join("ct.sym"), release));
    log::debug!("event=jdk-release source={}", if signed.is_some() { "ct.sym" } else { "image" });
    Some(signed.map_or(image, |library| Arc::new(library)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use ward_analysis_api::infrastructure::zip::stored_archive;

    struct Image;

    impl JvmLibrary for Image {
        fn class_bytes(&self, binary: &str) -> Option<Vec<u8>> {
            Some(format!("image {binary}").into_bytes())
        }

        fn exists(&self, binary: &str) -> bool {
            binary.starts_with("java.")
        }
    }

    fn ct_sym(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("ward-ct-sym-{name}-{}", std::process::id()));
        let archive = stored_archive(&[
            ("HIJKLMN/java.base/java/lang/Process.sig", b"21"),
            ("OP/java.base/java/lang/Process.sig", b"25"),
            ("9ABCDEFGHIJKLMNOP/java.base/java/util/Map$Entry.sig", b"entry"),
            ("9ABCDEFGHIJKLMNOP/java.base/module-info.sig", b"module"),
            ("OP/system-modules", b"list"),
        ]);
        fs::write(&path, archive).expect("ct.sym");
        path
    }

    #[test]
    fn a_class_reads_as_the_release_declares_it_and_an_internal_one_from_the_image() {
        let path = ct_sym("release");
        let java21 = ReleaseLibrary::open(Arc::new(Image), &path, 21).expect("release 21");
        assert_eq!(java21.class_bytes("java.lang.Process"), Some(b"21".to_vec()));
        assert_eq!(java21.class_bytes("java.util.Map$Entry"), Some(b"entry".to_vec()));
        assert_eq!(java21.class_bytes("jdk.internal.Thing"), Some(b"image jdk.internal.Thing".to_vec()));
        assert!(java21.exists("java.util.Map$Entry") && !java21.exists("org.acme.Missing"));
        let java25 = ReleaseLibrary::open(Arc::new(Image), &path, 25).expect("release 25");
        assert_eq!(java25.class_bytes("java.lang.Process"), Some(b"25".to_vec()));
        fs::remove_file(path).expect("the ct.sym file is removed");
    }

    #[test]
    fn a_release_the_file_does_not_hold_or_an_unreadable_file_is_none() {
        let path = ct_sym("absent");
        assert!(ReleaseLibrary::open(Arc::new(Image), &path, 26).is_none());
        assert!(ReleaseLibrary::open(Arc::new(Image), &path, 7).is_none());
        assert!(ReleaseLibrary::open(Arc::new(Image), &path, 99).is_none());
        assert!(ReleaseLibrary::open(Arc::new(Image), &path.with_extension("gone"), 21).is_none());
        fs::remove_file(path).expect("the ct.sym file is removed");
    }

    #[test]
    fn releases_are_named_by_a_digit_then_by_a_letter() {
        assert_eq!(release_letter(8), Some('8'));
        assert_eq!(release_letter(10), Some('A'));
        assert_eq!(release_letter(21), Some('L'));
        assert_eq!(release_letter(26), Some('Q'));
        assert_eq!(release_letter(35), Some('Z'));
        assert_eq!(release_letter(36), None);
    }
}
