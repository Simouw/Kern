use serde::{Deserialize, Serialize};

/// Three-state permission decision, as in OpenCode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionAction {
    Allow,
    Ask,
    Deny,
}

impl PermissionAction {
    /// Deny always wins when merging (a plugin can never remove a deny).
    pub fn merge(self, other: PermissionAction) -> PermissionAction {
        use PermissionAction::*;
        match (self, other) {
            (Deny, _) | (_, Deny) => Deny,
            (Ask, _) | (_, Ask) => Ask,
            _ => Allow,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRule {
    /// Tool or capability name; `*` matches everything.
    pub permission: String,
    /// Resource glob (path, command, URL). Empty means "any".
    #[serde(default)]
    pub pattern: String,
    pub action: PermissionAction,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct PermissionRules {
    pub rules: Vec<PermissionRule>,
}

impl PermissionRules {
    pub fn new(rules: Vec<PermissionRule>) -> Self {
        Self { rules }
    }

    /// Ordered evaluation: the last matching rule wins, like OpenCode.
    pub fn evaluate(&self, permission: &str, resource: &str) -> Option<PermissionAction> {
        self.rules
            .iter()
            .rev()
            .find(|rule| {
                wildcard_match(&rule.permission, permission)
                    && (rule.pattern.is_empty() || wildcard_match(&rule.pattern, resource))
            })
            .map(|rule| rule.action)
    }

    pub fn merge(&mut self, other: &PermissionRules) {
        self.rules.extend(other.rules.iter().cloned());
    }
}

/// Minimal glob matcher (`*`, `**`, `?`) with no allocation-heavy regex dependency.
pub fn wildcard_match(pattern: &str, value: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    let p: Vec<char> = pattern.chars().collect();
    let v: Vec<char> = value.chars().collect();
    fn go(p: &[char], v: &[char]) -> bool {
        match p.first() {
            None => v.is_empty(),
            Some('*') => {
                let double = p.get(1) == Some(&'*');
                let rest = if double { &p[2..] } else { &p[1..] };
                if double && rest.first() == Some(&'/') {
                    // `**/` may match zero directories.
                    if go(&rest[1..], v) {
                        return true;
                    }
                }
                (0..=v.len()).any(|i| go(rest, &v[i..]))
            }
            Some('?') => !v.is_empty() && go(&p[1..], &v[1..]),
            Some(c) => v.first() == Some(c) && go(&p[1..], &v[1..]),
        }
    }
    go(&p, &v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(permission: &str, pattern: &str, action: PermissionAction) -> PermissionRule {
        PermissionRule {
            permission: permission.into(),
            pattern: pattern.into(),
            action,
        }
    }

    #[test]
    fn last_matching_rule_wins() {
        let rules = PermissionRules::new(vec![
            rule("*", "", PermissionAction::Allow),
            rule("bash", "rm *", PermissionAction::Deny),
            rule("bash", "git *", PermissionAction::Allow),
        ]);
        assert_eq!(
            rules.evaluate("read", "/tmp/a"),
            Some(PermissionAction::Allow)
        );
        assert_eq!(
            rules.evaluate("bash", "rm -rf /"),
            Some(PermissionAction::Deny)
        );
        assert_eq!(
            rules.evaluate("bash", "git status"),
            Some(PermissionAction::Allow)
        );
        assert_eq!(
            rules.evaluate("bash", "echo hi"),
            Some(PermissionAction::Allow)
        );
    }

    #[test]
    fn deny_cannot_be_removed_by_merge() {
        assert_eq!(
            PermissionAction::Deny.merge(PermissionAction::Allow),
            PermissionAction::Deny
        );
        assert_eq!(
            PermissionAction::Ask.merge(PermissionAction::Allow),
            PermissionAction::Ask
        );
    }

    #[test]
    fn globs_cover_paths_and_double_star() {
        assert!(wildcard_match("**/*.rs", "/home/me/src/main.rs"));
        assert!(wildcard_match("*.rs", "main.rs"));
        assert!(wildcard_match("*.rs", "src/main.rs"));
        assert!(!wildcard_match("*.ts", "src/main.rs"));
        assert!(wildcard_match("src/**/mod.rs", "src/a/b/mod.rs"));
        assert!(wildcard_match("src/**/mod.rs", "src/mod.rs"));
    }
}
