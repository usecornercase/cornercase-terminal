use std::fmt::Write;
use std::ops::Range;
use std::path::Path;

use regex::{Regex, RegexBuilder};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub(crate) mod stretch;

pub(crate) const CRUMB_SEPARATOR: &str = " › ";
pub(crate) const TAB: &str = "    ";
pub(crate) const MB: u64 = 1 << 20;
pub(crate) const GB: u64 = 1 << 30;

pub(crate) fn folder_name(path: &Path, home: Option<&Path>) -> String {
    if home == Some(path) {
        return "~".into();
    }
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

pub(crate) fn display_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

pub(crate) fn truncate_right(s: &str, max: usize) -> String {
    if s.chars().count() <= max || max < 2 {
        return s.to_string();
    }
    let head: String = s.chars().take(max - 1).collect();
    format!("{}…", head.trim_end_matches('…'))
}

pub(crate) fn first_words(s: &str, max: usize) -> String {
    if s.chars().count() <= max || max < 2 {
        return s.to_string();
    }
    let head: String = s.chars().take(max - 1).collect();
    let at_a_word = s.chars().nth(max - 1).is_some_and(char::is_whitespace);
    let kept = if at_a_word { Some(head.as_str()) } else { head.rfind(char::is_whitespace).map(|at| &head[..at]) };
    match kept.map(str::trim_end) {
        Some(kept) if kept.chars().count() * 2 >= max => format!("{}…", kept.trim_end_matches('…').trim_end()),
        _ => truncate_right(s, max),
    }
}

pub(crate) fn cells(s: &str) -> usize {
    s.width()
}

fn grapheme_cells(grapheme: &str) -> usize {
    if grapheme.contains(char::is_control) { 0 } else { cells(grapheme) }
}

pub(crate) fn truncate_cells(s: &str, max: usize) -> String {
    if cells(s) <= max || max < 2 {
        return s.to_string();
    }
    format!("{}…", clip_cells(s, max - 1).trim_end_matches('…'))
}

pub(crate) fn truncate_cells_left(s: &str, max: usize) -> String {
    if cells(s) <= max || max < 2 {
        return s.to_string();
    }
    let mut used = 0;
    let mut tail: Vec<&str> = s
        .graphemes(true)
        .rev()
        .take_while(|grapheme| {
            used += grapheme_cells(grapheme);
            used < max
        })
        .collect();
    tail.reverse();
    format!("…{}", tail.concat().trim_start_matches('…'))
}

pub(crate) fn pad_cells(s: &str, width: usize) -> String {
    format!("{s}{}", " ".repeat(width.saturating_sub(cells(s))))
}

pub(crate) fn clip_cells(s: &str, max: usize) -> String {
    let mut used = 0;
    s.graphemes(true)
        .take_while(|grapheme| {
            used += grapheme_cells(grapheme);
            used <= max
        })
        .collect()
}

pub(crate) fn wrap_cells(s: &str, max: usize) -> Vec<String> {
    let (mut rows, mut row, mut used) = (Vec::new(), String::new(), 0);
    for grapheme in s.graphemes(true) {
        let width = grapheme_cells(grapheme);
        if max > 0 && used > 0 && used + width > max {
            rows.push(std::mem::take(&mut row));
            used = 0;
        }
        used += width;
        row.push_str(grapheme);
    }
    rows.push(row);
    rows
}

pub(crate) fn truncate_left(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max || max < 2 {
        return s.to_string();
    }
    let tail: String = s.chars().skip(n - (max - 1)).collect();
    format!("…{}", tail.trim_start_matches('…'))
}

pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

pub(crate) fn ordinal(position: usize) -> String {
    let suffix = match (position % 10, position % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{position}{suffix}")
}

pub(crate) fn size(bytes: u64) -> String {
    let megabytes = bytes.saturating_add(MB / 2) / MB;
    if megabytes == 0 {
        return format!("{} KB", bytes.saturating_add(512) / 1024);
    }
    if megabytes < 1024 {
        return format!("{megabytes} MB");
    }
    let tenths = bytes.saturating_mul(10).saturating_add(GB / 2) / GB;
    format!("{}.{} GB", tenths / 10, tenths % 10)
}

pub(crate) fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let split = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let unit = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => MB,
        "g" | "gb" | "gib" => GB,
        "t" | "tb" | "tib" => 1 << 40,
        _ => return None,
    };
    let (whole, tenths) = number.split_once('.').unwrap_or((number, ""));
    if whole.is_empty() && tenths.is_empty() || tenths.contains('.') {
        return None;
    }
    let whole: u64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let digits = u32::try_from(tenths.len()).ok().filter(|digits| *digits <= 9)?;
    let fraction: u64 = if tenths.is_empty() { 0 } else { tenths.parse().ok()? };
    let parts = whole.checked_mul(unit)?.checked_add(fraction.checked_mul(unit)? / 10_u64.pow(digits))?;
    (parts > 0).then_some(parts)
}

pub(crate) fn within_bytes(text: &str, max: usize) -> &str {
    let cut = (0..=max.min(text.len())).rev().find(|&at| text.is_char_boundary(at)).unwrap_or_default();
    &text[..cut]
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn without_whitespace(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[derive(Debug, Clone)]
pub(crate) struct Needle(Regex);

impl Needle {
    pub(crate) fn new(query: &str) -> Option<Self> {
        let query = query.trim();
        if query.is_empty() {
            return None;
        }
        RegexBuilder::new(&regex::escape(query)).case_insensitive(true).build().ok().map(Self)
    }

    pub(crate) fn find(&self, text: &str) -> Option<Range<usize>> {
        self.0.find(text).map(|m| m.range())
    }
}

pub(crate) fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{34f}'
                | '\u{600}'..='\u{605}'
                | '\u{61c}'
                | '\u{6dd}'
                | '\u{70f}'
                | '\u{890}'..='\u{891}'
                | '\u{8e2}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffb}'
                | '\u{110bd}'
                | '\u{110cd}'
                | '\u{13430}'..='\u{1343f}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

pub(crate) fn visible(text: &str) -> String {
    text.chars().filter(|&c| !hidden(c)).collect()
}

pub(crate) fn escape_hidden(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
        if hidden(c) {
            let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
        } else {
            out.push(c);
        }
        out
    })
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(crate) fn percent_encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

pub(crate) fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3)).flatten();
        let (byte, width) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()).map_or((bytes[i], 1), |b| (b, 3));
        out.push(byte);
        i += width;
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests;
