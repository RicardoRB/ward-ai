//! The packaging files of a release (#1405): `packaging/render.sh` fills the Homebrew formula and the
//! Scoop manifest from the checksums of a release, and the release workflows publish what they name.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(repository().join(path)).expect(path)
}

#[test]
fn every_archive_of_the_formula_and_the_manifest_is_one_the_release_builds() {
    let package = read(".github/workflows/rust-package.yml");
    let templates = read("packaging/homebrew/ward.rb.template") + &read("packaging/scoop/ward.json.template");
    let archives: Vec<&str> = templates
        .split("/download/v")
        .skip(1)
        .filter_map(|rest| rest.split_once('/')?.1.split('"').next())
        .collect();
    assert_eq!(archives.len(), 8, "six downloads and the two of autoupdate: {archives:?}");
    for archive in archives {
        let platform = archive.strip_prefix("ward-").and_then(|name| name.split_once('.')).map(|(platform, _)| platform);
        let platform = platform.unwrap_or_else(|| panic!("{archive} is not a ward-<platform> archive"));
        assert!(package.contains(&format!("\"platform\": \"{platform}\"")), "rust-package.yml builds no {archive}");
    }
}

#[test]
fn the_release_renders_the_files_and_writes_them_to_the_tap_and_the_bucket() {
    let release = read(".github/workflows/release.yml");
    for part in [
        "needs: publish",
        "packaging/render.sh",
        "ward-ai-hq/homebrew-tap",
        "homebrew/Formula/ward.rb",
        "ward-ai-hq/scoop-bucket",
        "scoop/bucket/ward.json",
    ] {
        assert!(release.contains(part), "release.yml does not hold {part}");
    }
}

#[cfg(unix)]
mod render {
    use super::{read, repository};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    /// A fresh folder with a copy of the made-up checksums in `checksums` and nothing in `out`.
    struct Release(PathBuf);

    impl Release {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("ward-packaging-{name}-{}", std::process::id()));
            ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
            fs::create_dir_all(root.join("checksums")).expect("checksums");
            for entry in fs::read_dir(repository().join("testdata/packaging/checksums")).expect("testdata") {
                let entry = entry.expect("entry");
                fs::copy(entry.path(), root.join("checksums").join(entry.file_name())).expect("copy");
            }
            Self(root)
        }

        fn render(&self, version: &str) -> Output {
            Command::new("sh")
                .arg(repository().join("packaging/render.sh"))
                .arg(version)
                .args([self.0.join("checksums"), self.0.join("out")])
                .output()
                .expect("sh runs")
        }

        fn refuses(&self, version: &str, reason: &str) {
            let output = self.render(version);
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "version {version:?} was rendered");
            assert!(error.contains(reason), "{error} does not say {reason}");
            assert!(!self.0.join("out").exists(), "a refused release wrote files");
        }

        fn checksum(&self, archive: &str) -> PathBuf {
            self.0.join("checksums").join(format!("{archive}.sha256"))
        }
    }

    impl Drop for Release {
        fn drop(&mut self) {
            ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
        }
    }

    fn rendered(release: &Release, path: &str) -> String {
        fs::read_to_string(release.0.join("out").join(Path::new(path))).expect(path)
    }

    #[test]
    fn a_release_gives_the_expected_formula_and_manifest() {
        let release = Release::new("expected");
        let output = release.render("1.2.3");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(rendered(&release, "homebrew/Formula/ward.rb"), read("testdata/packaging/expected/ward.rb"));
        let manifest = rendered(&release, "scoop/bucket/ward.json");
        assert_eq!(manifest, read("testdata/packaging/expected/ward.json"));
        serde_json::from_str::<serde_json::Value>(&manifest).expect("the manifest is JSON");
    }

    #[test]
    fn a_version_that_is_not_x_y_z_is_refused() {
        let release = Release::new("version");
        for version in ["v1.2.3", "1.2", "1.2.3-rc1", "1.2.3\n4.5.6", ""] {
            release.refuses(version, "not a version");
        }
    }

    #[test]
    fn a_missing_or_wrong_checksum_is_refused() {
        let archive = "ward-windows-aarch64.zip";
        let release = Release::new("checksum");
        for (content, reason) in [
            (format!("{}  {archive}\n", "A".repeat(64)), "lowercase hex"),
            (format!("{}  {archive}\n", "a".repeat(63)), "lowercase hex"),
            (format!("{}  ward-windows-x86_64.zip\n", "a".repeat(64)), "is not the checksum of"),
        ] {
            fs::write(release.checksum(archive), content).expect("write");
            release.refuses("1.2.3", reason);
        }
        fs::remove_file(release.checksum(archive)).expect("remove");
        release.refuses("1.2.3", "missing");
    }
}
