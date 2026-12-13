//! Presentation only. Provider keys and quality ranking always use the original spelling.
//! spec: docs/specs/live-tv.spec.md#sources

/// A numbered station like #2 is not a divider. Some genuine dividers have bogus guide IDs.
pub(super) fn heading(label: &str) -> Option<String> {
    let text = label.trim();
    (text.starts_with("###") && text.ends_with("###"))
        .then(|| readable(text.trim_matches('#').trim()))
}

/// Preserve provider spelling for authored names. Recasing a whole token at once also
/// handles accented languages, while punctuation starts a fresh word inside a title.
pub(super) fn readable(title: &str) -> String {
    let mut result = String::with_capacity(title.len());
    for word in title.split_whitespace() {
        if !result.is_empty() {
            result.push(' ');
        }
        for part in word.split_inclusive(|c: char| !c.is_alphanumeric() && c != '\'') {
            let token = part.trim_end_matches(|c: char| !c.is_alphanumeric());
            if token.chars().any(char::is_lowercase)
                || token.chars().count() <= 2
                || token.chars().any(|c| c.is_ascii_digit())
                || matches!(
                    token,
                    "VIP"
                        | "UHD"
                        | "FHD"
                        | "HEVC"
                        | "HDR"
                        | "DVR"
                        | "VOD"
                        | "PPV"
                        | "RAW"
                        | "SDR"
                        | "AAC"
                        | "BBC"
                        | "CNN"
                        | "CBS"
                        | "CBC"
                        | "CTV"
                        | "NBC"
                        | "ABC"
                        | "HBO"
                        | "CNBC"
                        | "MSNBC"
                        | "FOX"
                        | "PBS"
                        | "TBS"
                        | "TNT"
                        | "MTV"
                        | "ITV"
                        | "AMC"
                        | "RTL"
                        | "RTP"
                        | "TLC"
                        | "WWE"
                        | "USA"
                        | "ESPN"
                        | "DAZN"
                        | "NFL"
                        | "NHL"
                        | "NBA"
                        | "MLB"
                        | "UFC"
                        | "FIFA"
                        | "UEFA"
                        | "EPL"
                        | "TSN"
                        | "RDS"
                        | "CCTV"
                        | "TVA"
                        | "TVP"
                        | "NRK"
                        | "ARD"
                        | "ZDF"
                        | "RAI"
                        | "RTE"
                        | "RMC"
                        | "CBBC"
                        | "CMT"
                        | "AXN"
                        | "CGTN"
                        | "CBSN"
                        | "ALB"
                        | "MMA"
                        | "EFL"
                        | "MLS"
                        | "TUDN"
                )
            {
                result.push_str(part);
            } else if let Some(first) = part.chars().next() {
                result.push(first);
                result.extend(part.chars().skip(1).flat_map(char::to_lowercase));
            }
        }
    }
    result
}

/// Provider separators bordering a country tag.
fn separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '|' | ':' | '-' | '[' | ']' | '(' | ')' | '·' | '/' | '•' | '–'
        )
}

/// Recognize common provider aliases and ISO region tags, avoiding TV and SD
/// which are ambiguous in unstructured programme labels.
fn region_code(value: &str) -> Option<String> {
    let code = value.to_ascii_uppercase();
    let alias = match code.as_str() {
        "USA" | "UNITED STATES" => "US",
        "UK" | "GBR" | "UNITED KINGDOM" => "GB",
        "CAN" | "CANADA" => "CA",
        "BRA" | "BRAZIL" | "BRASIL" => "BR",
        "FRA" | "FRANCE" => "FR",
        "GER" | "DEU" | "GERMANY" => "DE",
        "ESP" | "SPAIN" => "ES",
        "PRT" | "PORTUGAL" => "PT",
        "ITA" | "ITALY" => "IT",
        "MEX" | "MEXICO" => "MX",
        "AUS" | "AUSTRALIA" => "AU",
        "IND" | "INDIA" => "IN",
        "ALB" | "ALBANIA" => "AL",
        "TUR" | "TURKEY" => "TR",
        _ => {
            const REGIONS: &str = "AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS XK YE YT ZA ZM ZW";
            return (code.len() == 2 && REGIONS.split_ascii_whitespace().any(|tag| tag == code))
                .then_some(code);
        }
    };
    Some(alias.into())
}

/// Extract provider prefixes such as |CA|, UK: or `[US]` while retaining category text.
fn prefix(value: &str) -> (Option<String>, &str) {
    let text = value.trim_matches(separator);
    let first = text.split(separator).next().unwrap_or_default();
    let Some(code) = region_code(first) else {
        return (None, text);
    };
    let rest = text
        .strip_prefix(first)
        .unwrap_or_default()
        .trim_start_matches(separator);
    (Some(code), rest)
}

/// Prefer explicit metadata and specific section titles. Never turn numeric category IDs into labels.
// spec: docs/specs/live-tv.spec.md#filters
pub(super) fn filters(country: &str, group: &str, section: &str, name: &str) -> (String, String) {
    let country = country.trim();
    let (group_region, group_title) = prefix(group);
    let (section_region, section_title) = prefix(section);
    let region = if country.is_empty() {
        prefix(name)
            .0
            .or(section_region)
            .or(group_region)
            .unwrap_or_default()
    } else {
        region_code(country).unwrap_or_else(|| readable(country))
    };
    let title = if section_title.is_empty() {
        group_title
    } else {
        section_title
    };
    let category = if title.bytes().all(|b| b.is_ascii_digit())
        || matches!(title, "HD" | "SD" | "FHD" | "UHD" | "4K" | "VIP")
    {
        String::new()
    } else {
        readable(title)
    };
    (region, category)
}

/// Normalize explicitly declared codes, preserving provider names and multi-language lists.
pub(super) fn language(value: &str) -> String {
    let value = value.trim();
    if matches!(value.len(), 2 | 3) && value.bytes().all(|b| b.is_ascii_alphabetic()) {
        value.to_ascii_lowercase()
    } else {
        readable(value)
    }
}

/// Keep provider and section context searchable while avoiding repeated labels.
pub(super) fn group_label(group: &str, section: &str) -> String {
    let category = readable(group);
    if category.is_empty() {
        section.to_owned()
    } else if section.is_empty() || section == category {
        category
    } else {
        format!("{category} · {section}")
    }
}

/// Some Xtream lists encode language as a section, without a per-stream field.
/// Match a full label only. A country or a programme title does not identify audio.
pub(super) fn section_language(section: &str) -> &'static str {
    match section.strip_prefix("24/7 ").unwrap_or(section) {
        "English" => "en",
        "French" | "Français" => "fr",
        "Arabic" => "ar",
        "Spanish" | "Español" => "es",
        "Portuguese" | "Português" => "pt",
        "German" | "Deutsch" => "de",
        "Italian" | "Italiano" => "it",
        "Hindi" => "hi",
        "Tamil" => "ta",
        "Punjabi" => "pa",
        "Turkish" => "tr",
        "Russian" => "ru",
        "Polish" => "pl",
        "Dutch" => "nl",
        "Chinese" => "zh",
        "Japanese" => "ja",
        "Korean" => "ko",
        "Urdu" => "ur",
        _ => "",
    }
}
