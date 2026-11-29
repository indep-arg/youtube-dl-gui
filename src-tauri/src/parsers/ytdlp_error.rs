use crate::logging::redact::hide_addresses;
use crate::models::error::{AppliesTo, DiagnosticEvent, DiagnosticLevel, PatternKind, RulesFile};
use regex::Regex;
use std::sync::LazyLock;

const INPUT_FILTER_SKIPPED_CODE: &str = "input_filter_skipped";

enum LoadedPattern {
  /// Matched case-insensitively, so it is stored in lowercase.
  Substr(String),
  Regex(Regex),
}

struct LoadedRule {
  code: String,
  component_lower: Option<String>,
  applies_to: AppliesTo,
  patterns: Vec<LoadedPattern>,
}

/// The rules shipped with the app, read and compiled once for every run.
pub fn shipped_matcher() -> Result<&'static DiagnosticMatcher, &'static str> {
  static MATCHER: LazyLock<Result<DiagnosticMatcher, String>> =
    LazyLock::new(|| DiagnosticMatcher::from_json(include_str!("../diagnostic_rules.json")));
  MATCHER.as_ref().map_err(String::as_str)
}

pub struct DiagnosticMatcher {
  rules: Vec<LoadedRule>,
  fallback_code: String,
}

impl DiagnosticMatcher {
  pub fn from_json(json: &str) -> Result<Self, String> {
    let parsed: RulesFile =
      serde_json::from_str(json).map_err(|e| format!("Failed to parse rules: {e}"))?;

    let mut rules = Vec::with_capacity(parsed.rules.len());
    for rs in parsed.rules {
      let component_lower = rs.component.as_ref().map(|s| s.to_ascii_lowercase());
      let mut patterns = Vec::with_capacity(rs.patterns.len());
      for ps in rs.patterns {
        patterns.push(match ps.kind {
          PatternKind::Substr => LoadedPattern::Substr(ps.value.to_ascii_lowercase()),
          PatternKind::Regex => LoadedPattern::Regex(
            Regex::new(&ps.value).map_err(|e| format!("Invalid regex in rule {}: {e}", rs.code))?,
          ),
        });
      }
      rules.push(LoadedRule {
        code: rs.code,
        component_lower,
        applies_to: rs.applies_to,
        patterns,
      });
    }

    Ok(Self {
      rules,
      fallback_code: parsed.fallback_code,
    })
  }

  fn match_code(&self, level: &DiagnosticLevel, component: Option<&str>, msg: &str) -> &str {
    let msg_lower = msg.to_ascii_lowercase();
    let comp_lower = component.map(str::to_ascii_lowercase);

    for r in &self.rules {
      match r.applies_to {
        AppliesTo::Error if !matches!(level, DiagnosticLevel::Error) => continue,
        AppliesTo::Warning if !matches!(level, DiagnosticLevel::Warning) => continue,
        _ => {}
      }

      if let Some(rule_comp) = &r.component_lower
        && comp_lower.as_ref() != Some(rule_comp)
      {
        continue;
      }

      let matches = r.patterns.iter().any(|p| match p {
        LoadedPattern::Substr(needle) => msg_lower.contains(needle.as_str()),
        LoadedPattern::Regex(re) => re.is_match(msg),
      });
      if matches {
        return &r.code;
      }
    }

    &self.fallback_code
  }
}

pub struct YtdlpErrorParser {
  id: String,
  group_id: String,
  matcher: &'static DiagnosticMatcher,
}

impl YtdlpErrorParser {
  pub fn new(id: &str, group_id: &str, matcher: &'static DiagnosticMatcher) -> Self {
    Self {
      id: id.into(),
      group_id: group_id.into(),
      matcher,
    }
  }

  pub fn parse_lines(&self, lines: Vec<&str>) -> Vec<DiagnosticEvent> {
    lines
      .into_iter()
      .filter_map(|line| self.parse_line(line))
      .collect()
  }

  pub fn parse_line(&self, line: &str) -> Option<DiagnosticEvent> {
    let line = hide_addresses(line);
    let trimmed = line.trim_end();

    if let Some(event) = self.parse_skip_line(trimmed) {
      return Some(event);
    }

    let (level, rest) = if let Some(msg) = trimmed.strip_prefix("ERROR:") {
      (DiagnosticLevel::Error, msg.trim())
    } else {
      let msg = trimmed.strip_prefix("WARNING:")?;
      (DiagnosticLevel::Warning, msg.trim())
    };

    let (component, rest) = split_component(rest);
    let message = strip_video_id(rest);

    let code = self
      .matcher
      .match_code(&level, component.as_deref(), message)
      .to_string();

    Some(DiagnosticEvent {
      id: self.id.clone(),
      group_id: self.group_id.clone(),
      level,
      code,
      component,
      message: message.to_string(),
      raw: trimmed.to_string(),
      timestamp: crate::models::unix_millis(),
    })
  }

  fn parse_skip_line(&self, line: &str) -> Option<DiagnosticEvent> {
    let message = normalize_skip_message(line)?;

    Some(DiagnosticEvent {
      id: self.id.clone(),
      group_id: self.group_id.clone(),
      level: DiagnosticLevel::Warning,
      code: INPUT_FILTER_SKIPPED_CODE.to_string(),
      component: Some("download".to_string()),
      message,
      raw: line.to_string(),
      timestamp: crate::models::unix_millis(),
    })
  }
}

fn normalize_skip_message(line: &str) -> Option<String> {
  let trimmed = line.trim();
  let lower = trimmed.to_ascii_lowercase();

  if lower.contains("upload date is not in range") {
    return Some("Skipped by upload date filter".to_string());
  }

  if lower.contains("file is larger than max-filesize") {
    return Some("Skipped by maximum filesize filter".to_string());
  }

  if lower.contains("file is smaller than min-filesize") {
    return Some("Skipped by minimum filesize filter".to_string());
  }

  if lower.contains("does not pass filter") {
    if lower.contains("break-match") {
      return Some("Skipped by break-match filter".to_string());
    }
    return Some("Skipped by advanced input filter".to_string());
  }

  if lower.contains("maximum number of downloads reached")
    || lower.contains("max downloads reached")
  {
    return Some("Skipped by maximum downloads filter".to_string());
  }

  if lower.contains("skipping") && lower.contains("age limit") || lower.contains("age restricted") {
    return Some("Skipped by age limit filter".to_string());
  }

  if lower.contains("skipping") && lower.contains("filter") {
    return Some("Skipped by input filter".to_string());
  }

  if lower.contains(" is not in range ") {
    return Some("Skipped by input filter".to_string());
  }

  None
}

/// Splits a leading `[component]` off the message.
fn split_component(s: &str) -> (Option<String>, &str) {
  if let Some(rest) = s.strip_prefix('[')
    && let Some(end) = rest.find(']')
  {
    return (Some(rest[..end].to_string()), rest[end + 1..].trim());
  }
  (None, s)
}

/// Removes a leading `<video id>:` from the message.
fn strip_video_id(s: &str) -> &str {
  match s.split_once(':') {
    Some((first, msg)) if is_probable_id(first.trim()) => msg.trim(),
    _ => s.trim(),
  }
}

fn is_probable_id(s: &str) -> bool {
  let len = s.len();
  (10..=15).contains(&len)
    && s
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
  #[test]
  fn the_shipped_rules_compile() {
    assert!(super::shipped_matcher().is_ok());
  }

  use super::*;

  fn parser() -> YtdlpErrorParser {
    YtdlpErrorParser::new(
      "item-id",
      "group-id",
      Box::leak(Box::new(
        DiagnosticMatcher::from_json(r#"{"rules":[],"fallbackCode":"unknown"}"#).unwrap(),
      )),
    )
  }

  #[test]
  fn parses_upload_date_skip_lines_as_warnings() {
    let event = parser()
      .parse_line("[download] 2022-01-05 upload date is not in range 2026-06-18 to 9999-12-31")
      .unwrap();

    assert!(matches!(event.level, DiagnosticLevel::Warning));
    assert_eq!(event.code, INPUT_FILTER_SKIPPED_CODE);
    assert_eq!(event.message, "Skipped by upload date filter");
    assert_eq!(event.component.as_deref(), Some("download"));
  }

  #[test]
  fn normalizes_advanced_filter_skip_lines() {
    let event = parser()
      .parse_line("[download] Video does not pass filter (!is_live), skipping ..")
      .unwrap();

    assert_eq!(event.message, "Skipped by advanced input filter");
  }

  #[test]
  fn normalizes_filesize_skip_lines() {
    let event = parser()
      .parse_line("[download] File is larger than max-filesize (123 > 100), skipping")
      .unwrap();

    assert_eq!(event.message, "Skipped by maximum filesize filter");
  }

  #[test]
  fn ignores_non_skip_download_lines() {
    assert!(
      parser()
        .parse_line("[download] Destination: /tmp/video.mp4")
        .is_none()
    );
  }

  #[test]
  fn normalizes_plain_break_match_filter_rejection_lines() {
    let event = parser()
      .parse_line("Some title does not pass filter (duration <? 1), skipping ..")
      .unwrap();

    assert_eq!(event.code, INPUT_FILTER_SKIPPED_CODE);
    assert_eq!(event.message, "Skipped by advanced input filter");
  }
}
