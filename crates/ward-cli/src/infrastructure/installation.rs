//! How the running `ward` was installed, read from where its binary is. It starts no process, and
//! whatever it cannot recognize for certain counts as the install script.

use crate::domain::doctor::{Installation, InstallationInspection};
use std::fs;
use std::path::{Path, PathBuf};

/// The architectures that release assets and Linux packages are built for.
const PACKAGED_ARCHITECTURES: [&str; 2] = ["x86_64", "aarch64"];
const FORMULA: &str = "ward";
/// Homebrew writes this file into every installed version of a formula.
const HOMEBREW_RECEIPT: &str = "INSTALL_RECEIPT.json";
/// Scoop writes this file beside every installed version of an application.
const SCOOP_RECEIPT: &str = "install.json";
/// Where the `.deb` and `.rpm` packages put the binary, below the filesystem root.
const PACKAGE_BINARY: [&str; 3] = ["usr", "bin", "ward"];
/// The file those packages ship, and `install.sh` does not, that says which of the two it was.
const PACKAGE_MARKER: [&str; 4] = ["usr", "share", "ward", "package"];

pub struct FileSystemInstallationInspection {
    executable: Option<PathBuf>,
    os: &'static str,
    architecture: &'static str,
    root: PathBuf,
}

impl FileSystemInstallationInspection {
    /// `os` and `architecture` are named as `std::env::consts` names them; `root` is the
    /// filesystem root that holds installed packages.
    pub fn new(executable: Option<PathBuf>, os: &'static str, architecture: &'static str, root: PathBuf) -> FileSystemInstallationInspection {
        FileSystemInstallationInspection { executable, os, architecture, root }
    }

    /// The installation of a package manager; none for any other.
    fn managed(&self) -> Option<Installation> {
        let binary = fs::canonicalize(self.executable.as_ref()?).ok()?;
        match self.os {
            "macos" => homebrew(&binary),
            "linux" => homebrew(&binary).or_else(|| self.linux_package(&binary)),
            "windows" => scoop(&binary),
            _ => None,
        }
    }

    /// A binary at `/usr/bin/ward` beside the marker of a package; a copy anywhere else, or
    /// without the marker, is not the package's.
    fn linux_package(&self, binary: &Path) -> Option<Installation> {
        let architecture = PACKAGED_ARCHITECTURES.into_iter().find(|name| *name == self.architecture)?;
        let packaged = below(&fs::canonicalize(&self.root).ok()?, &PACKAGE_BINARY);
        if binary != packaged {
            return None;
        }
        match fs::read_to_string(below(&self.root, &PACKAGE_MARKER)).ok()?.trim() {
            "deb" => Some(Installation::Deb(architecture)),
            "rpm" => Some(Installation::Rpm(architecture)),
            _ => None,
        }
    }
}

impl InstallationInspection for FileSystemInstallationInspection {
    fn installation(&self) -> Installation {
        let script = if self.os == "windows" { Installation::WindowsScript } else { Installation::UnixScript };
        let installation = self.managed().unwrap_or(script);
        log::debug!("event=installation-inspection status=complete installation={installation:?}");
        installation
    }
}

fn below(root: &Path, names: &[&str]) -> PathBuf {
    names.iter().fold(root.to_path_buf(), |path, name| path.join(name))
}

fn named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|file| file == name)
}

/// Whether the name matches ignoring ASCII case, as Windows paths do.
fn named_in_any_case(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name))
}

/// `<prefix>/Cellar/ward/<version>/bin/ward` with the receipt of the installed version.
fn homebrew(binary: &Path) -> Option<Installation> {
    let bin = binary.parent()?;
    let keg = bin.parent()?;
    let formula = keg.parent()?;
    let shaped = named(binary, FORMULA) && named(bin, "bin") && named(formula, FORMULA) && named(formula.parent()?, "Cellar");
    (shaped && keg.join(HOMEBREW_RECEIPT).is_file()).then_some(Installation::Homebrew)
}

/// `<scoop>\apps\ward\<version>\ward.exe` with the receipt of the installed version.
fn scoop(binary: &Path) -> Option<Installation> {
    let version = binary.parent()?;
    let application = version.parent()?;
    let shaped = named_in_any_case(binary, "ward.exe") && named_in_any_case(application, FORMULA) && named_in_any_case(application.parent()?, "apps");
    (shaped && version.join(SCOOP_RECEIPT).is_file()).then_some(Installation::Scoop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::best_effort::best_effort;

    /// An empty filesystem root of one test, removed when the test ends.
    struct Root(PathBuf);

    impl Root {
        fn new(test: &str) -> Root {
            let root = std::env::temp_dir().join(format!("ward-installation-{test}-{}", std::process::id()));
            best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
            fs::create_dir_all(&root).unwrap();
            Root(root)
        }

        fn file(&self, path: &str, text: &str) -> PathBuf {
            let file = below(&self.0, &path.split('/').collect::<Vec<_>>());
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, text).unwrap();
            file
        }

        fn inspect(&self, executable: &Path, os: &'static str) -> Installation {
            FileSystemInstallationInspection::new(Some(executable.to_path_buf()), os, "x86_64", self.0.clone()).installation()
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
        }
    }

    #[test]
    fn a_homebrew_keg_with_its_receipt_is_homebrew() {
        let root = Root::new("homebrew");
        let binary = root.file("brew/Cellar/ward/0.14.1/bin/ward", "");
        assert_eq!(root.inspect(&binary, "linux"), Installation::UnixScript);
        root.file("brew/Cellar/ward/0.14.1/INSTALL_RECEIPT.json", "{}");
        assert_eq!(root.inspect(&binary, "linux"), Installation::Homebrew);
        assert_eq!(root.inspect(&binary, "macos"), Installation::Homebrew);
        let other = root.file("brew/Cellar/other/1.0/bin/ward", "");
        root.file("brew/Cellar/other/1.0/INSTALL_RECEIPT.json", "{}");
        assert_eq!(root.inspect(&other, "macos"), Installation::UnixScript);
    }

    #[cfg(unix)]
    #[test]
    fn homebrew_is_recognized_through_the_link_in_its_bin_folder() {
        let root = Root::new("homebrew-link");
        let binary = root.file("brew/Cellar/ward/0.14.1/bin/ward", "");
        root.file("brew/Cellar/ward/0.14.1/INSTALL_RECEIPT.json", "{}");
        let link = root.0.join("brew/bin/ward");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&binary, &link).unwrap();
        assert_eq!(root.inspect(&link, "macos"), Installation::Homebrew);
    }

    #[test]
    fn a_scoop_application_with_its_receipt_is_scoop() {
        let root = Root::new("scoop");
        let binary = root.file("scoop/apps/ward/0.14.1/ward.exe", "");
        assert_eq!(root.inspect(&binary, "windows"), Installation::WindowsScript);
        root.file("scoop/apps/ward/0.14.1/install.json", "{}");
        assert_eq!(root.inspect(&binary, "windows"), Installation::Scoop);
        let elsewhere = root.file("tools/ward.exe", "");
        root.file("tools/install.json", "{}");
        assert_eq!(root.inspect(&elsewhere, "windows"), Installation::WindowsScript);
    }

    #[test]
    fn the_binary_of_a_linux_package_is_named_by_its_marker() {
        let root = Root::new("linux-package");
        let binary = root.file("usr/bin/ward", "");
        for (marker, installation) in [("deb\n", Installation::Deb("x86_64")), ("rpm\n", Installation::Rpm("x86_64")), ("apk\n", Installation::UnixScript)] {
            root.file("usr/share/ward/package", marker);
            assert_eq!(root.inspect(&binary, "linux"), installation, "{marker:?}");
        }
        root.file("usr/share/ward/package", "deb\n");
        let unbuilt = FileSystemInstallationInspection::new(Some(binary), "linux", "riscv64", root.0.clone());
        assert_eq!(unbuilt.installation(), Installation::UnixScript);
    }

    #[test]
    fn a_copy_of_the_install_script_is_not_a_package() {
        let root = Root::new("script-copy");
        let own = root.file("usr/local/bin/ward", "");
        let system = root.file("usr/bin/ward", "");
        assert_eq!(root.inspect(&own, "linux"), Installation::UnixScript);
        assert_eq!(root.inspect(&system, "linux"), Installation::UnixScript);
        root.file("usr/share/ward/package", "deb\n");
        assert_eq!(root.inspect(&own, "linux"), Installation::UnixScript);
    }

    #[test]
    fn a_binary_that_cannot_be_found_counts_as_the_script() {
        let root = Root::new("missing");
        root.file("usr/share/ward/package", "deb\n");
        assert_eq!(root.inspect(&root.0.join("usr/bin/ward"), "linux"), Installation::UnixScript);
        let unknown = FileSystemInstallationInspection::new(None, "windows", "x86_64", root.0.clone());
        assert_eq!(unknown.installation(), Installation::WindowsScript);
    }

    /// The markers the packages ship are the ones this adapter reads.
    #[test]
    fn the_shipped_package_markers_are_recognized() {
        let markers = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packaging").join("linux").join("marker");
        let root = Root::new("shipped-markers");
        let binary = root.file("usr/bin/ward", "");
        for (name, installation) in [("deb", Installation::Deb("x86_64")), ("rpm", Installation::Rpm("x86_64"))] {
            root.file("usr/share/ward/package", &fs::read_to_string(markers.join(name)).unwrap());
            assert_eq!(root.inspect(&binary, "linux"), installation);
        }
    }
}
