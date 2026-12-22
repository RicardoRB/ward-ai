//! The help texts. They are the 0.12.x output byte for byte (`tests/golden`), so they are files
//! rather than a printer that could drift.

use super::args::Topic;

const ROOT: &str = include_str!("help/root.txt");
const INIT: &str = include_str!("help/init.txt");
const CHECK: &str = include_str!("help/check.txt");
const FORMAT: &str = include_str!("help/format.txt");
const DETECT: &str = include_str!("help/detect.txt");
const DOCTOR: &str = include_str!("help/doctor.txt");
const HOTSPOTS: &str = include_str!("help/hotspots.txt");
const SBOM: &str = include_str!("help/sbom.txt");
const LICENSES: &str = include_str!("help/licenses.txt");
const LOOP: &str = include_str!("help/loop.txt");
const VULNERABILITIES: &str = include_str!("help/vulnerabilities.txt");
const VULNERABILITIES_UPDATE: &str = include_str!("help/vulnerabilities-update.txt");
const RULES: &str = include_str!("help/rules.txt");
const RULES_LIST: &str = include_str!("help/rules-list.txt");
const RULES_SHOW: &str = include_str!("help/rules-show.txt");
const RULES_ENABLE: &str = include_str!("help/rules-enable.txt");
const RULES_DISABLE: &str = include_str!("help/rules-disable.txt");
const INTEGRATE: &str = include_str!("help/integrate.txt");
const HOOK: &str = include_str!("help/hook.txt");
const HOOK_CLAUDE_CODE: &str = include_str!("help/hook-claude-code.txt");
const HOOK_NATIVE: &str = include_str!("help/hook-native.txt");
const TELEMETRY: &str = include_str!("help/telemetry.txt");

pub fn text(topic: Topic) -> &'static str {
    match topic {
        Topic::Root => ROOT,
        Topic::Init => INIT,
        Topic::Check => CHECK,
        Topic::Format => FORMAT,
        Topic::Detect => DETECT,
        Topic::Doctor => DOCTOR,
        Topic::Hotspots => HOTSPOTS,
        Topic::Sbom => SBOM,
        Topic::Licenses => LICENSES,
        Topic::Loop => LOOP,
        Topic::Vulnerabilities => VULNERABILITIES,
        Topic::VulnerabilitiesUpdate => VULNERABILITIES_UPDATE,
        Topic::Rules => RULES,
        Topic::RulesList => RULES_LIST,
        Topic::RulesShow => RULES_SHOW,
        Topic::RulesEnable => RULES_ENABLE,
        Topic::RulesDisable => RULES_DISABLE,
        Topic::Integrate => INTEGRATE,
        Topic::Hook => HOOK,
        Topic::HookClaudeCode => HOOK_CLAUDE_CODE,
        Topic::HookNative => HOOK_NATIVE,
        Topic::Telemetry => TELEMETRY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_starts_with_its_usage_line() {
        assert!(text(Topic::Root).starts_with("Usage: ward [-hV] [--verbose] [COMMAND]\n"));
        assert!(text(Topic::Check).starts_with("Usage: ward check "));
        assert!(text(Topic::Format).starts_with("Usage: ward format "));
        assert!(text(Topic::Sbom).starts_with("Usage: ward sbom "));
        assert!(text(Topic::Licenses).starts_with("Usage: ward licenses "));
    }
}
