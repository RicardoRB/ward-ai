//! The classes of the JDK that runs the check, read as 0.12.x read its image: `JAVA_HOME` first,
//! then the JDK of the `java` on the `PATH`. The JDK tool `jimage` lists the image; when no JDK is
//! found or the listing fails, the list bundled for JDK 25 stands in.

use std::path::{Path, PathBuf};
use std::time::Duration;
use ward_lang_jvm::domain::api::JdkClasses;
use ward_native_gates::domain::process::CommandRunner;

const LISTING_LIMIT: Duration = Duration::from_secs(120);

/// The classes of the running JDK, or the bundled list.
pub fn running_jdk(runner: &dyn CommandRunner) -> JdkClasses {
    let home = jdk_home(std::env::var("JAVA_HOME").ok(), std::env::var("PATH").ok());
    home.and_then(|home| read(runner, &home)).unwrap_or_else(|| {
        log::debug!("api-compat: no readable JDK image, using the bundled class list");
        JdkClasses::bundled()
    })
}

/// The home of a JDK whose image exists: `JAVA_HOME`, else the JDK that the first `java` of the
/// `PATH` belongs to.
pub fn jdk_home(java_home: Option<String>, path: Option<String>) -> Option<PathBuf> {
    let from_environment = java_home
        .filter(|home| !home.trim().is_empty())
        .map(PathBuf::from)
        .filter(|home| image(home).is_file());
    from_environment.or_else(|| {
        let path = path?;
        std::env::split_paths(&path)
            .filter_map(|dir| dir.join(format!("java{}", std::env::consts::EXE_SUFFIX)).canonicalize().ok())
            .filter_map(|java| Some(java.parent()?.parent()?.to_path_buf()))
            .find(|home| image(home).is_file())
    })
}

fn image(home: &Path) -> PathBuf {
    home.join("lib").join("modules")
}

fn read(runner: &dyn CommandRunner, home: &Path) -> Option<JdkClasses> {
    let arguments = [
        home.join("bin").join("jimage").to_string_lossy().into_owned(),
        "list".to_owned(),
        image(home).to_string_lossy().into_owned(),
    ];
    let output = runner.run(&arguments, home, LISTING_LIMIT);
    if output.execution_error.is_some() || output.exit_code != 0 {
        return None;
    }
    let classes = JdkClasses::from_listing(&output.stdout);
    (!classes.is_empty()).then_some(classes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_native_gates::domain::process::CommandOutput;

    struct Listing(CommandOutput);

    impl CommandRunner for Listing {
        fn run(&self, _arguments: &[String], _directory: &Path, _limit: Duration) -> CommandOutput {
            self.0.clone()
        }
    }

    fn output(exit_code: i32, stdout: &str, error: Option<&str>) -> CommandOutput {
        CommandOutput {
            exit_code,
            stdout: stdout.to_owned(),
            stderr: String::new(),
            execution_error: error.map(str::to_owned),
        }
    }

    fn jdk(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("ward-jdk-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&home));
        assert!(std::fs::create_dir_all(home.join("lib")).is_ok());
        assert!(std::fs::write(home.join("lib").join("modules"), b"x").is_ok());
        home
    }

    #[test]
    fn java_home_wins_when_it_holds_an_image_and_is_skipped_when_it_does_not() {
        let home = jdk("home");
        let found = jdk_home(Some(home.to_string_lossy().into_owned()), None);
        assert_eq!(found, Some(home.clone()));
        let missing = jdk_home(Some("/no/such/jdk".to_owned()), Some(String::new()));
        assert_eq!(missing, None);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(home));
    }

    #[test]
    fn the_listing_of_the_image_gives_the_classes() {
        let listing = "Module: m\n    a/B.class\n";
        let classes = read(&Listing(output(0, listing, None)), Path::new("/jdk"));
        assert!(classes.is_some_and(|c| c.exists("a.B")));
    }

    #[test]
    fn a_failed_or_empty_listing_gives_nothing() {
        let home = Path::new("/jdk");
        assert!(read(&Listing(output(1, "Module: m\n    a/B.class\n", None)), home).is_none());
        assert!(read(&Listing(output(0, "", Some("could not start"))), home).is_none());
        assert!(read(&Listing(output(0, "no classes\n", None)), home).is_none());
    }
}
