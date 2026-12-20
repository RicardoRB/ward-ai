//! What an Android Gradle Plugin version needs: the JDK per plugin major and the Gradle minimum of
//! the minors the plugin's release notes name.

const GRADLE_MINIMUM: [(&str, &str); 6] = [("8.3", "8.4"), ("8.4", "8.6"), ("8.9", "8.11.1"), ("8.10", "8.11.1"), ("8.11", "8.13"), ("8.12", "8.13")];

/// The first plugin major that needs JDK 17, and the one before it that needs JDK 11.
const FIRST_PLUGIN_ON_JDK17: u64 = 8;
const LAST_PLUGIN_ON_JDK11: u64 = 7;
const JDK_17: u32 = 17;
const JDK_11: u32 = 11;

pub fn minimum_jdk(plugin: &str) -> Option<u32> {
    match part(&parts(plugin), 0) {
        major if major >= FIRST_PLUGIN_ON_JDK17 => Some(JDK_17),
        LAST_PLUGIN_ON_JDK11 => Some(JDK_11),
        _ => None,
    }
}

pub fn minimum_gradle(plugin: &str) -> Option<&'static str> {
    let parts = parts(plugin);
    if parts.len() < 2 {
        return None;
    }
    let minor = format!("{}.{}", parts[0], parts[1]);
    GRADLE_MINIMUM.iter().find(|(key, _)| *key == minor).map(|(_, gradle)| *gradle)
}

/// Whether `version` is older than `minimum`, comparing numeric parts.
pub fn older(version: &str, minimum: &str) -> bool {
    let (have, need) = (parts(version), parts(minimum));
    (0..have.len().max(need.len())).map(|index| part(&have, index).cmp(&part(&need, index))).find(|order| order.is_ne()).is_some_and(std::cmp::Ordering::is_lt)
}

fn parts(version: &str) -> Vec<&str> {
    version.split('.').collect()
}

/// The leading digits of the part at `index`; a missing or non-numeric part is zero.
fn part(parts: &[&str], index: usize) -> u64 {
    parts.get(index).map_or(0, |part| part.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0))
}
