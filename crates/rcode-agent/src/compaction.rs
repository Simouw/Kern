use rcode_schema::llm::{LlmContent, LlmMessage, LlmRole};

/// Deterministic context compaction.
///
/// The current implementation keeps the most recent messages and replaces the
/// dropped prefix with an explicit note. A model-generated summary is a planned
/// upgrade (documented in `docs/PARITY.md`); truncation is never silent.
pub fn compact_history(messages: &mut Vec<LlmMessage>, keep: usize) -> bool {
    let keep = keep.max(2);
    if messages.len() <= keep {
        return false;
    }
    let dropped = messages.len() - keep;
    let suffix = messages.split_off(dropped);
    let note = format!(
        "[Earlier conversation compacted: {dropped} message(s) omitted to fit the context window. \
         File contents and tool results may be missing; re-read files if needed.]"
    );
    let mut compacted = Vec::with_capacity(suffix.len() + 1);
    compacted.push(LlmMessage {
        role: LlmRole::User,
        content: vec![LlmContent::Text { text: note }],
    });
    compacted.extend(suffix);
    *messages = compacted;
    true
}

/// Roughly how much of the context window a conversation consumes.
pub fn usage_ratio(messages: &[LlmMessage], context_limit: u64) -> f64 {
    if context_limit == 0 {
        return 0.0;
    }
    let tokens: u64 = messages
        .iter()
        .map(|message| (message.text().len() as u64).div_ceil(4) + message.content.len() as u64 * 4)
        .sum();
    tokens as f64 / context_limit as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compaction_keeps_recent_tail_and_is_explicit() {
        let mut messages: Vec<LlmMessage> =
            (0..10).map(|i| LlmMessage::user(format!("m{i}"))).collect();
        assert!(compact_history(&mut messages, 4));
        assert_eq!(messages.len(), 5);
        assert!(messages[0].text().contains("compacted"));
        assert_eq!(messages[4].text(), "m9");
        assert!(!compact_history(&mut messages, 10));
    }

    #[test]
    fn ratio_is_bounded() {
        let messages = vec![LlmMessage::user("abcd".repeat(100))];
        let ratio = usage_ratio(&messages, 1000);
        assert!(ratio > 0.0 && ratio < 1.0);
    }
}
