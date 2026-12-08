use crate::text::without_whitespace;

const INPUT_MARK: char = '❯';
const ADD_DIR_TITLE: &str = "Addinganewdirectory:";
const ADD_DIR_CUT_OFF: &str = "Adding:";
const ADD_DIR_YES: &str = "Yes, add it";
const ATTACHMENT: &str = "[Image#";
const RULE: char = '─';
const RULE_MIN: usize = 8;
const SURVEY_OPTIONS: [&str; 2] =
    ["1: Bad    2: Fine   3: Good   0: Dismiss", "1: Bad    2: Fine   3: Good   4: Unsure 0: Dismiss"];
const SURVEY_BULLET: &str = "● ";
const SURVEY_INDENT: &str = "  ";
const SURVEY_GAP: usize = 3;
const SURVEY_QUESTION_LINES: usize = 4;

#[expect(clippy::unnecessary_wraps, reason = "Known dispatch shares an optional input-box check across agents")]
pub(in crate::agents) fn input_box(screen: &str) -> Option<bool> {
    Some(box_rule(&screen.lines().collect::<Vec<_>>()).is_some())
}

pub(in crate::agents) fn draft(lines: &[(String, String)]) -> Option<bool> {
    let texts: Vec<&str> = lines.iter().map(|(text, _)| text.as_str()).collect();
    let top = box_rule(&texts)? + 1;
    let inside = lines[top..].iter().take_while(|(text, _)| !rule(text));
    let typed = inside.enumerate().any(|(i, (_, lit))| {
        let lit = if i == 0 { lit.strip_prefix(INPUT_MARK).unwrap_or(lit) } else { lit };
        lit.chars().any(|c| !c.is_whitespace())
    });
    Some(typed)
}

pub(in crate::agents) fn pasted(
    lines: &[(String, String)],
    at: (usize, usize),
    typed: &str,
    files: usize,
) -> Option<usize> {
    let (row, blanks) = at;
    let shown = shown_until(lines, row)?;
    if blanks > 1 {
        return None;
    }
    if attachment(&shown) {
        return (attachments(&shown) == files).then_some(1 + blanks);
    }
    let path = without_whitespace(typed);
    (!path.is_empty() && shown.ends_with(&path)).then(|| typed.trim_end().chars().count() + blanks)
}

fn shown_until(lines: &[(String, String)], row: usize) -> Option<String> {
    let texts: Vec<&str> = lines.iter().map(|(text, _)| text.as_str()).collect();
    let top = box_rule(&texts)? + 1;
    let end = top + lines[top..].iter().take_while(|(text, _)| !rule(text)).count();
    let filled = |line: &str| line.chars().any(|c| !c.is_whitespace());
    if !(top..end).contains(&row) || lines[row + 1..end].iter().any(|(_, after)| filled(after)) {
        return None;
    }
    let shown: String = lines[top..=row]
        .iter()
        .enumerate()
        .map(|(i, (_, lit))| if i == 0 { lit.strip_prefix(INPUT_MARK).unwrap_or(lit) } else { lit })
        .collect();
    Some(without_whitespace(&shown))
}

fn attachment(shown: &str) -> bool {
    let Some(rest) = shown.strip_suffix(']') else { return false };
    let number = rest.trim_end_matches(|c: char| c.is_ascii_digit());
    number.len() < rest.len() && number.ends_with(ATTACHMENT)
}

fn attachments(shown: &str) -> usize {
    let numbered = |rest: &str| {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        digits > 0 && rest[digits..].starts_with(']')
    };
    shown.match_indices(ATTACHMENT).filter(|(at, _)| numbered(&shown[at + ATTACHMENT.len()..])).count()
}

pub(in crate::agents) fn bypass_consent(screen: &str) -> bool {
    let compact = without_whitespace(screen);
    compact.contains("BypassPermissionsmode") && compact.contains("Yes,Iaccept")
}

pub(in crate::agents) fn adds_directory(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().collect();
    let Some(yes) = lines.iter().rposition(|line| line.trim().trim_start_matches(INPUT_MARK).trim() == ADD_DIR_YES)
    else {
        return false;
    };
    let titled = without_whitespace(screen).contains(ADD_DIR_TITLE)
        || lines.iter().any(|l| l.trim_start().starts_with(ADD_DIR_CUT_OFF));
    titled && box_rule(&lines[yes..]).is_none()
}

pub(in crate::agents) fn survey(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().collect();
    let Some(rule) = box_rule(&lines) else { return false };
    let above = &lines[..rule];
    let Some(gap) = above.iter().rev().take(SURVEY_GAP).position(|line| survey_options(line)) else { return false };
    let question = &above[..above.len() - 1 - gap];
    question
        .iter()
        .rev()
        .take(SURVEY_QUESTION_LINES)
        .find(|line| !survey_indented(line))
        .is_some_and(|line| line.starts_with(SURVEY_BULLET))
}

fn rule(line: &str) -> bool {
    let line = line.trim();
    line.chars().count() >= RULE_MIN && line.chars().all(|c| c == RULE)
}

fn named_rule(line: &str) -> bool {
    let line = line.trim();
    let after = line.trim_start_matches(RULE);
    let label = after.trim_end_matches(RULE);
    let name = label.strip_prefix(' ').and_then(|rest| rest.strip_suffix(' '));
    line.chars().take_while(|c| *c == RULE).count() >= RULE_MIN
        && label.len() < after.len()
        && name.is_some_and(|name| name.chars().any(|c| !c.is_whitespace()))
}

fn box_rule(lines: &[&str]) -> Option<usize> {
    lines.windows(2).rposition(|pair| (rule(pair[0]) || named_rule(pair[0])) && pair[1].starts_with(INPUT_MARK))
}

fn survey_options(line: &str) -> bool {
    line.strip_prefix(SURVEY_INDENT).is_some_and(|rest| SURVEY_OPTIONS.contains(&rest.trim_end()))
}

fn survey_indented(line: &str) -> bool {
    line.strip_prefix(SURVEY_INDENT).is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
}

#[cfg(test)]
mod tests;
