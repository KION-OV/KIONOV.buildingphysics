//! Cell positions in the public data exchange workbook, by service.
//! These are the export record addresses. A successful launcher import
//! alone does not establish that the receiving XLSM contains the same values.
use super::*;

pub(super) fn record(page: &str, col: &str, r: usize) -> Option<(&'static str, String)> {
    let (sheet, (column, num)) = match page {
        HEAT => (HEAT, heating(col, r)?),
        COOL => (COOL, cooling(col, r)?),
        DHW => (DHW, water(col, r)?),
        SOLAR => (
            SOLAR,
            (
                'C',
                match (col, r) {
                    ("L", 6) => 1,
                    ("L", 8) => 2,
                    ("H", 6) => 3,
                    ("G", 7..=10) => r - 3,
                    ("L", 12) => 8,
                    ("G", 14..=16) => r - 5,
                    ("L", 35) => 12,
                    ("H", 39) => 13,
                    ("G", 40..=44) => r - 26,
                    ("J", 40) => 19,
                    _ => return None,
                },
            ),
        ),
        LIGHT => (
            LIGHT,
            (
                'C',
                match (col, r) {
                    ("M", 7 | 8) => r - 6,
                    ("M", 11) => 3,
                    ("I", 12) => 4,
                    _ => return None,
                },
            ),
        ),
        "BACS" => (
            "BACS",
            (
                'C',
                match (col, r) {
                    ("V", 8) => 1,
                    ("V", 18..=25) => r - 16,
                    ("V", 28..=32) => r - 18,
                    ("V", 35..=42) => r - 20,
                    ("V", 45..=51) => r - 22,
                    _ => return None,
                },
            ),
        ),
        services::auxiliary::SHEET => (services::auxiliary::SHEET, auxiliary(col, r)?),
        "Wkw-idrico" => ("Wkw-idrico", rain(col, r)?),
        _ => return None,
    };
    Some((sheet, format!("{column}{num}")))
}
fn heating(c: &str, r: usize) -> Option<(char, usize)> {
    Some(match (c, r) {
        ("L", 7) | ("K", 8) | ("L", 9 | 10) | ("F", 11..=14) => ('C', r - 6),
        ("M", 9) => ('D', 3),
        ("L", 22..=60) if (r - 22) % 4 != 3 => ('C', 9 + 3 * ((r - 22) / 4) + (r - 22) % 4),
        ("H", 86) => ('D', 39),
        ("L", 86 | 87) | ("J", 88..=90) => ('C', r - 47),
        ("H", 114) => ('D', 44),
        ("L", 114..=117) | ("J", 118..=120 | 125..=127) => ('C', r - 70),
        ("J", 121..=124) => ('E', r - 70),
        ("H", 121 | 123) => ('C', r - 70),
        ("I", 121 | 122) => ('D', r - 70),
        ("H", 136 | 161) => ('D', if r == 136 { 58 } else { 75 }),
        ("L", 136..=138) | ("J", 139..=152) => ('C', r - 78),
        ("L", 161..=163) | ("J", 164..=177) => ('C', r - 86),
        ("H", 186) => ('D', 92),
        ("L", 186 | 187 | 191) | ("J", 188..=190) => ('C', r - 94),
        ("H", 197) => ('D', 98),
        ("L", 197) | ("J", 198) => ('C', r - 99),
        _ => return None,
    })
}
fn cooling(c: &str, r: usize) -> Option<(char, usize)> {
    Some(match (c, r) {
        ("L", 6 | 7) => ('C', r - 5),
        ("L", 15 | 21..=23 | 29 | 30) | ("J", 16..=20 | 24..=28) => ('C', r - 12),
        ("K", 20 | 28) => ('D', r - 12),
        ("L", 38) => ('C', 19),
        ("H", 40) | ("L", 41) | ("J", 42) => ('C', r - 20),
        ("H", 48) | ("L", 49 | 50) | ("J", 51) => ('C', r - 25),
        ("H", 57) | ("J", 58 | 61..=63 | 67) | ("L", 59 | 60 | 64..=66) => ('C', r - 30),
        ("H", 70) => ('C', 38),
        ("H", 77) | ("J", 78 | 80 | 84) | ("L", 79 | 81..=83) => ('C', r - 38),
        ("H", 92) | ("J", 93 | 95 | 96) | ("L", 94) => ('C', r - 45),
        _ => return None,
    })
}
fn water(c: &str, r: usize) -> Option<(char, usize)> {
    Some(match (c, r) {
        ("F", 7) | ("L", 8) => ('C', r - 6),
        ("L", 14 | 15) | ("F", 16..=19) => ('C', r - 11),
        ("L", 24 | 25) => ('C', r - 15),
        ("L", 30 | 37 | 54) => (
            'D',
            match r {
                30 => 11,
                37 => 14,
                _ => 26,
            },
        ),
        ("H", 30) | ("J", 31 | 32) => ('C', r - 19),
        ("H", 37) | ("L", 38..=40) | ("J", 41 | 42 | 47 | 48) => ('C', r - 23),
        ("H", 43 | 45) => ('C', r - 23),
        ("I", 43 | 44) => ('D', r - 23),
        ("J", 43..=46) => ('E', r - 23),
        ("H", 54) | ("L", 55 | 56) | ("J", 57..=65) => ('C', r - 28),
        _ => return None,
    })
}
fn auxiliary(c: &str, r: usize) -> Option<(char, usize)> {
    let (keys, row) = match r {
        5 => ("L", 1),
        9..=15 => ("LEMN", r - 7),
        18..=41 => ("ELM", r - 9),
        44 => ("EFHJ", 33),
        51..=56 => ("LEMN", r - 17),
        59..=82 => ("ELM", r - 19),
        85 => ("ELM", 64),
        91..=93 => ("ELJ", r - 26),
        94..=99 => ("ELM", r - 26),
        101 => ("EFHJ", 74),
        _ => return None,
    };
    Some((offset(keys, c, 'C')?, row))
}
fn rain(c: &str, r: usize) -> Option<(char, usize)> {
    Some(match (c, r) {
        ("I", 14 | 15) => ('C', r - 13),
        (_, 16..=32) => (offset("BGI", c, 'C')?, r - 13),
        ("N", 38) | ("G", 39) => ('C', r - 18),
        ("I", 41 | 42) => ('C', r - 19),
        ("H", 44) | ("I", 45..=48) => ('C', r - 20),
        (_, 52..=61) => (offset("BCDEF", c, 'B')?, r - 23),
        _ => return None,
    })
}
fn offset(keys: &str, col: &str, start: char) -> Option<char> {
    if col.len() != 1 {
        return None;
    }
    Some((start as u8 + keys.find(col)? as u8) as char)
}
