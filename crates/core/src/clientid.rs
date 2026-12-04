//! Telling the client version from `Version.pak`.
//!
//! `Version.pak` holds `Version/GameCenterInfo.bin` (32 `#` characters, CRLF and a short number)
//! and `Version/DataPacksInfo.bin` (the list of all paks, see [`crate::packsinfo`]); the stub of
//! client 7.0 holds one 10 byte file `Version/cork` instead. None of them says the version in
//! words, so the version is recognised by comparing with known samples. The table was made from
//! the `Version.pak` of one installation of every version (names given by the maintainer, see
//! `docs/formats/data-packs-info.md`); it is a recognition by sample, not a documented rule.

/// What was read from a `Version.pak`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionPakInfo {
    /// The number in `GameCenterInfo.bin` (`789`, `13.2000028`).
    pub game_center: Option<String>,
    /// Number of paks in `DataPacksInfo.bin`.
    pub packs: Option<usize>,
    /// Number of files listed in `DataPacksInfo.bin`.
    pub files: Option<usize>,
    /// The pak holds the 10 byte `Version/cork` file of client 7.0 and nothing else.
    pub cork_stub: bool,
}

/// The bytes of `Version/cork` in `Version.pak` of client 7.0.
pub const CORK: [u8; 10] = [0x87, 0xE4, 0xF0, 0xE0, 0xF1, 0xF2, 0xE8, 0xF2, 0xDF, 0x21];

struct Known {
    label: &'static str,
    game_center: &'static str,
    packs: usize,
}

/// One row per sample. Rows with the same `game_center` are told apart by the number of paks.
const KNOWN: &[Known] = &[
    Known {
        label: "Allods Online 11.0",
        game_center: "505",
        packs: 935,
    },
    Known {
        label: "Allods Online 17.0",
        game_center: "359",
        packs: 711,
    },
    Known {
        label: "Allods Online 18.0",
        game_center: "789",
        packs: 719,
    },
    Known {
        label: "Cloud Pirates 1.5",
        game_center: "13.2000028",
        packs: 93,
    },
    Known {
        label: "Cloud Pirates 1.7",
        game_center: "13.2000028",
        packs: 222,
    },
];

/// The number of `GameCenterInfo.bin`: the last non-empty line, trimmed. `None` when the data is
/// not text or has no such line.
#[must_use]
pub fn parse_game_center(data: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(data).ok()?;
    let line = text
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty() && l.chars().any(|c| c != '#'))?;
    (line.len() <= 32 && line.chars().all(|c| c.is_ascii_graphic())).then(|| line.to_owned())
}

/// The recognised client, when the sample matches a known one: the same `GameCenterInfo` number
/// and a pak count within a fifth of the sample's (patches add and remove a few paks); among
/// several rows with the same number the nearest pak count wins. The stub of client 7.0 is
/// recognised by its `cork` file.
#[must_use]
pub fn identify(info: &VersionPakInfo) -> Option<&'static str> {
    if info.cork_stub {
        return Some("Allods Online 7.0");
    }
    let center = info.game_center.as_deref()?;
    let packs = info.packs?;
    KNOWN
        .iter()
        .filter(|k| k.game_center == center)
        .filter(|k| packs.abs_diff(k.packs) * 5 <= k.packs)
        .min_by_key(|k| packs.abs_diff(k.packs))
        .map(|k| k.label)
}

/// One line for the status bar: the recognised client, else the numbers that were read.
#[must_use]
pub fn describe(info: &VersionPakInfo) -> String {
    if let Some(label) = identify(info) {
        return format!("{label} (Version.pak)");
    }
    let mut parts = Vec::new();
    if let Some(c) = &info.game_center {
        parts.push(format!("GameCenter {c}"));
    }
    if let Some(p) = info.packs {
        parts.push(format!("{p} archives"));
    }
    if parts.is_empty() {
        "Version.pak".to_owned()
    } else {
        format!("Version.pak: {}", parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(center: &str, packs: usize) -> VersionPakInfo {
        VersionPakInfo {
            game_center: Some(center.to_owned()),
            packs: Some(packs),
            ..VersionPakInfo::default()
        }
    }

    #[test]
    fn the_game_center_number_is_the_last_line() {
        let d = b"################################\r\n789";
        assert_eq!(parse_game_center(d).as_deref(), Some("789"));
        assert_eq!(
            parse_game_center(b"################################\r\n13.2000028\r\n").as_deref(),
            Some("13.2000028")
        );
        assert_eq!(
            parse_game_center(b"################################\r\n"),
            None
        );
        assert_eq!(parse_game_center(&[0xFF, 0xFE, 0x00]), None);
        assert_eq!(parse_game_center(b""), None);
        // A line with spaces or control characters is not a number.
        assert_eq!(parse_game_center(b"####\r\nhello world"), None);
    }

    #[test]
    fn every_sample_is_recognised() {
        for (c, p, want) in [
            ("505", 935, "Allods Online 11.0"),
            ("359", 711, "Allods Online 17.0"),
            ("789", 719, "Allods Online 18.0"),
            ("13.2000028", 93, "Cloud Pirates 1.5"),
            ("13.2000028", 222, "Cloud Pirates 1.7"),
        ] {
            assert_eq!(identify(&info(c, p)), Some(want), "{c} {p}");
        }
    }

    #[test]
    fn a_patch_with_a_few_more_paks_is_still_the_same_client() {
        assert_eq!(identify(&info("789", 731)), Some("Allods Online 18.0"));
        assert_eq!(
            identify(&info("13.2000028", 100)),
            Some("Cloud Pirates 1.5")
        );
        assert_eq!(
            identify(&info("13.2000028", 210)),
            Some("Cloud Pirates 1.7")
        );
    }

    #[test]
    fn an_unknown_number_or_a_far_pak_count_is_not_guessed() {
        assert_eq!(identify(&info("999", 719)), None);
        assert_eq!(identify(&info("789", 100)), None);
        assert_eq!(identify(&VersionPakInfo::default()), None);
        assert_eq!(
            describe(&info("999", 12)),
            "Version.pak: GameCenter 999, 12 archives"
        );
        assert_eq!(describe(&VersionPakInfo::default()), "Version.pak");
    }

    #[test]
    fn the_stub_of_client_7_is_recognised() {
        let i = VersionPakInfo {
            cork_stub: true,
            ..VersionPakInfo::default()
        };
        assert_eq!(describe(&i), "Allods Online 7.0 (Version.pak)");
    }
}
