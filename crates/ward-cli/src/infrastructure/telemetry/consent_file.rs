//! The user's answer, in `$XDG_CONFIG_HOME/ward/telemetry` or `~/.config/ward/telemetry`, never in
//! a project. It has an `answer=<granted|declined>` line and, once granted, an `id=` line.

use crate::domain::telemetry::{Consent, ConsentStore};
use crate::infrastructure::best_effort::best_effort;
use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::BuildHasher;
use std::path::PathBuf;

const FILE: &str = "telemetry";
const GRANTED: &str = "answer=granted";
const DECLINED: &str = "answer=declined";
const ID: &str = "id=";
const ID_LENGTH: usize = 36;

pub struct FileConsentStore {
    file: PathBuf,
}

impl FileConsentStore {
    /// The store of the current user; none without an absolute configuration or home directory,
    /// so the answer is never kept relative to where Ward runs.
    pub fn for_user(xdg_config_home: Option<String>, home: Option<String>, user_profile: Option<String>) -> Option<FileConsentStore> {
        let absolute = |value: Option<String>| value.map(PathBuf::from).filter(|path| path.is_absolute());
        let base = absolute(xdg_config_home).or_else(|| absolute(home).or_else(|| absolute(user_profile)).map(|home| home.join(".config")))?;
        Some(FileConsentStore { file: base.join("ward").join(FILE) })
    }
}

impl ConsentStore for FileConsentStore {
    fn read(&self) -> Consent {
        let text = fs::read_to_string(&self.file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        match lines.as_slice() {
            [DECLINED] => Consent::Declined,
            [GRANTED, id] => id.strip_prefix(ID).filter(|id| is_id(id)).map_or(Consent::Unanswered, |id| Consent::Granted(id.to_owned())),
            _ => Consent::Unanswered,
        }
    }

    fn write(&self, consent: &Consent) -> Result<(), String> {
        let text = match consent {
            Consent::Granted(id) => format!("{GRANTED}\n{ID}{id}\n"),
            Consent::Declined => format!("{DECLINED}\n"),
            Consent::Unanswered => String::new(),
        };
        let temporary = self.file.with_file_name(format!("{FILE}.{}.tmp", std::process::id()));
        let stored = self.file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&temporary, text)).and_then(|()| fs::rename(&temporary, &self.file));
        stored.map_err(|_| {
            best_effort("temporary-file-removal-failed", fs::remove_file(&temporary));
            format!("Cannot write {}.", self.file.display())
        })
    }
}

fn is_id(text: &str) -> bool {
    text.len() == ID_LENGTH && text.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// A random UUID version 4.
pub fn random_id() -> String {
    // Each `RandomState` is seeded from the operating system: random enough to tell installations apart.
    let random = || RandomState::new().hash_one(std::process::id());
    let (high, low) = (random(), random());
    format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", high >> 32, (high >> 16) & 0xffff, high & 0x0fff, (low >> 48) & 0x3fff | 0x8000, low & 0xffff_ffff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("ward-consent-{name}-{}", std::process::id()));
        best_effort("temp-dir-removal-failed", fs::remove_dir_all(&home));
        home
    }

    #[test]
    fn the_answer_survives_a_round_trip_and_a_declined_answer_drops_the_id() {
        let home = home("round-trip");
        let store = FileConsentStore::for_user(None, Some(home.display().to_string()), None).unwrap();
        assert_eq!((store.file.clone(), store.read()), (home.join(".config/ward/telemetry"), Consent::Unanswered));
        let id = random_id();
        store.write(&Consent::Granted(id.clone())).unwrap();
        assert_eq!(store.read(), Consent::Granted(id.clone()));
        store.write(&Consent::Declined).unwrap();
        assert_eq!(store.read(), Consent::Declined);
        assert!(!fs::read_to_string(&store.file).unwrap().contains(&id));
        best_effort("temp-dir-removal-failed", fs::remove_dir_all(&home));
    }

    #[test]
    fn a_malformed_or_unreadable_file_is_no_consent() {
        let home = home("malformed");
        let store = FileConsentStore::for_user(Some(home.display().to_string()), None, None).unwrap();
        fs::create_dir_all(home.join("ward")).unwrap();
        for text in ["", "yes", "answer=granted\n", "answer=granted\nid=me@example.com\n", "answer=granted\nid=\n"] {
            fs::write(&store.file, text).unwrap();
            assert_eq!(store.read(), Consent::Unanswered, "{text:?}");
        }
        fs::remove_file(&store.file).unwrap();
        fs::create_dir(&store.file).unwrap();
        assert_eq!(store.read(), Consent::Unanswered);
        assert!(store.write(&Consent::Declined).is_err());
        best_effort("temp-dir-removal-failed", fs::remove_dir_all(&home));
    }

    #[test]
    fn without_an_absolute_home_there_is_no_store() {
        assert!(FileConsentStore::for_user(None, None, None).is_none());
        assert!(FileConsentStore::for_user(Some("config".to_owned()), Some(String::new()), Some("me".to_owned())).is_none());
        let profile = std::env::temp_dir().display().to_string();
        assert!(FileConsentStore::for_user(None, None, Some(profile)).is_some());
    }

    #[test]
    fn an_id_is_a_new_version_4_uuid_each_time() {
        let (first, second) = (random_id(), random_id());
        assert!(first != second && is_id(&first) && first.as_bytes()[14] == b'4', "{first} {second}");
        assert!("89ab".contains(&first[19..20]), "{first}");
    }
}
