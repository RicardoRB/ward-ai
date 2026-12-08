//! The `\p{javaXxx}` character properties, the POSIX classes and the `\p{InBlock}` Unicode blocks
//! of `java.util.regex`, as members of a character class for `fancy-regex`, which has none of them
//! with Java's meaning: Java's POSIX classes are US-ASCII only.
//! The block table is partial: a block that is not listed stays as written and does not compile.

/// `(name, members)` of the properties named after `java.lang.Character` methods.
const PROPERTIES: [(&str, &str); 24] = [
    ("javalowercase", r"\p{Lowercase}"),
    ("javauppercase", r"\p{Uppercase}"),
    ("javaalphabetic", r"\p{Alphabetic}"),
    ("javadigit", r"\p{Nd}"),
    ("javaletter", r"\p{L}"),
    ("javaletterordigit", r"\p{L}\p{Nd}"),
    ("javawhitespace", r"\p{White_Space}"),
    ("javaspacechar", r"\p{Z}"),
    ("javatitlecase", r"\p{Lt}"),
    ("javaideographic", r"\p{Ideographic}"),
    ("javaisocontrol", r"\x{0}-\x{1F}\x{7F}-\x{9F}"),
    ("lower", "a-z"),
    ("upper", "A-Z"),
    ("ascii", r"\x{0}-\x{7F}"),
    ("alpha", "a-zA-Z"),
    ("digit", "0-9"),
    ("alnum", "a-zA-Z0-9"),
    ("punct", r"\x{21}-\x{2F}\x{3A}-\x{40}\x{5B}-\x{60}\x{7B}-\x{7E}"),
    ("graph", r"\x{21}-\x{7E}"),
    ("print", r"\x{20}-\x{7E}"),
    ("blank", r"\x{20}\x{9}"),
    ("cntrl", r"\x{0}-\x{1F}\x{7F}"),
    ("xdigit", "0-9a-fA-F"),
    ("space", r"\x{20}\x{9}-\x{D}"),
];

/// `(name, first, last)` of the Unicode blocks, names compared without case, `-`, `_` and spaces.
const BLOCKS: [(&str, u32, u32); 19] = [
    ("basiclatin", 0x0000, 0x007F),
    ("latin1supplement", 0x0080, 0x00FF),
    ("latinextendeda", 0x0100, 0x017F),
    ("latinextendedb", 0x0180, 0x024F),
    ("combiningdiacriticalmarks", 0x0300, 0x036F),
    ("greek", 0x0370, 0x03FF),
    ("greekandcoptic", 0x0370, 0x03FF),
    ("cyrillic", 0x0400, 0x04FF),
    ("hebrew", 0x0590, 0x05FF),
    ("arabic", 0x0600, 0x06FF),
    ("hiragana", 0x3040, 0x309F),
    ("katakana", 0x30A0, 0x30FF),
    ("generalpunctuation", 0x2000, 0x206F),
    ("cjksymbolsandpunctuation", 0x3000, 0x303F),
    ("cjkunifiedideographsextensiona", 0x3400, 0x4DBF),
    ("cjkunifiedideographs", 0x4E00, 0x9FFF),
    ("hangulsyllables", 0xAC00, 0xD7AF),
    ("cjkcompatibilityideographs", 0xF900, 0xFAFF),
    ("halfwidthandfullwidthforms", 0xFF00, 0xFFEF),
];

/// The class members of the Java property or block `name`, none when it is not one of the table.
pub(super) fn members(name: &str) -> Option<String> {
    let key: String = name.chars().filter(|c| !matches!(c, '-' | '_' | ' ')).flat_map(char::to_lowercase).collect();
    if let Some(block) = key.strip_prefix("in") {
        return BLOCKS.iter().find(|(known, _, _)| *known == block).map(|(_, first, last)| format!("\\x{{{first:X}}}-\\x{{{last:X}}}"));
    }
    PROPERTIES.iter().find(|(known, _)| *known == key).map(|(_, members)| (*members).to_owned())
}

#[cfg(test)]
mod tests {
    use super::members;

    #[test]
    fn java_properties_and_listed_blocks_have_members_and_others_none() {
        assert_eq!(members("javaUpperCase").as_deref(), Some(r"\p{Uppercase}"));
        assert_eq!(members("InCombiningDiacriticalMarks").as_deref(), Some(r"\x{300}-\x{36F}"));
        assert_eq!(members("InLatin-1Supplement").as_deref(), Some(r"\x{80}-\x{FF}"));
        assert_eq!(members("InNoSuchBlock"), None);
        assert_eq!(members("Lu"), None);
        assert_eq!(members("Alnum").as_deref(), Some("a-zA-Z0-9"));
        assert_eq!(members("XDigit").as_deref(), Some("0-9a-fA-F"));
        assert_eq!(members("InCJK_Compatibility_Ideographs").as_deref(), Some(r"\x{F900}-\x{FAFF}"));
        assert_eq!(members("NotAClass"), None);
    }
}
