//! Small formatting helpers shared by views.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Compact age: `now`, `4m`, `2h`, `3d`.
pub fn age(timestamp_ms: i64) -> String {
    let delta = (now_ms() - timestamp_ms).max(0);
    let minutes = delta / 60_000;
    if timestamp_ms <= 0 {
        return "—".into();
    }
    if minutes < 1 {
        "now".into()
    } else if minutes < 60 {
        format!("{minutes}m")
    } else if minutes < 60 * 24 {
        format!("{}h", minutes / 60)
    } else {
        format!("{}d", minutes / (60 * 24))
    }
}

pub fn clock(timestamp_ms: i64) -> String {
    use chrono::{Local, TimeZone};
    Local
        .timestamp_millis_opt(timestamp_ms)
        .single()
        .map(|time| time.format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".into())
}

pub fn duration(from_ms: i64, to_ms: i64) -> String {
    let seconds = ((to_ms - from_ms).max(0) / 1000) as u64;
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60)
    }
}

/// 40_600 -> `40.6K`, 1_240_000 -> `1.24M`.
pub fn compact(value: u64) -> String {
    if value >= 1_000_000 {
        let millions = value as f64 / 1_000_000.;
        if millions >= 10. {
            format!("{millions:.1}M")
        } else {
            format!("{millions:.2}M")
        }
    } else if value >= 1_000 {
        let thousands = value as f64 / 1_000.;
        if thousands >= 100. {
            format!("{thousands:.0}K")
        } else {
            format!("{thousands:.1}K")
        }
    } else {
        value.to_string()
    }
}

pub fn money(value: f64) -> String {
    if value <= 0. {
        return "$0.00".into();
    }
    if value < 0.01 {
        format!("${value:.4}")
    } else {
        format!("${value:.2}")
    }
}

pub fn shorten(text: &str, max: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out.replace('\n', " ")
}

pub fn basename(path: &str) -> &str {
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

pub fn provider_label(provider_id: &str) -> String {
    match provider_id {
        "opencode" | "opencode-go" | "opencode-zen" => "OpenCode Go".into(),
        "anthropic" => "Anthropic".into(),
        "openai" => "OpenAI".into(),
        "google" => "Google".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

/// The platform's primary shortcut modifier, for hints.
pub fn mod_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_tokens_are_stable() {
        assert_eq!(compact(950), "950");
        assert_eq!(compact(40_600), "40.6K");
        assert_eq!(compact(1_240_000), "1.24M");
        assert_eq!(compact(12_400_000), "12.4M");
    }

    #[test]
    fn money_keeps_precision_for_small_costs() {
        assert_eq!(money(0.0), "$0.00");
        assert_eq!(money(0.0034), "$0.0034");
        assert_eq!(money(2.0777), "$2.08");
    }

    #[test]
    fn path_helpers() {
        assert_eq!(basename("/home/cmo/code/R-Code"), "R-Code");
        assert_eq!(basename("plain"), "plain");
        assert!(provider_label("opencode-go").contains("OpenCode"));
    }

    #[test]
    fn age_is_compact() {
        let now = now_ms();
        assert_eq!(age(now), "now");
        assert_eq!(age(now - 5 * 60_000), "5m");
        assert_eq!(age(now - 3 * 60 * 60_000), "3h");
    }
}
