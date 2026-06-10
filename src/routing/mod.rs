use regex::{Regex, RegexBuilder};
use crate::config::Config;
use std::collections::HashMap;

pub struct Router {
    rules: Vec<CompiledRule>,
    enabled: bool,
}

struct CompiledRule {
    regex: Regex,
    model: String,
    priority: u32,
}

impl Router {
    pub fn new(config: &Config) -> Self {
        let mut rules: Vec<CompiledRule> = config
            .routing
            .rules
            .iter()
            .filter_map(|r| {
                RegexBuilder::new(&r.pattern)
                    .case_insensitive(true)
                    .build()
                    .ok()
                    .map(|regex| CompiledRule {
                        regex,
                        model: r.model.clone(),
                        priority: r.priority,
                    })
            })
            .collect();

        // Sort ascending by priority so lower numbers are checked first.
        rules.sort_by_key(|r| r.priority);

        Router {
            rules,
            enabled: config.routing.enabled,
        }
    }

    /// Selects a backend URL given the explicit model string from the request and
    /// the messages array. Returns the resolved URL or None if no backend is found.
    pub fn select(
        &self,
        explicit_model: Option<&str>,
        messages: &[serde_json::Value],
        alias_map: &HashMap<String, String>,
        default_model: &str,
    ) -> Option<String> {
        // 1. Explicit alias takes priority.
        if let Some(alias) = explicit_model {
            if let Some(url) = alias_map.get(alias) {
                return Some(url.clone());
            }
        }

        // 2. Content analysis (only when routing is enabled).
        if self.enabled && !self.rules.is_empty() {
            let text = extract_text(messages);
            for rule in &self.rules {
                if rule.regex.is_match(&text) {
                    tracing::debug!(pattern = %rule.regex, model = %rule.model, "content rule matched");
                    if let Some(url) = alias_map.get(&rule.model) {
                        return Some(url.clone());
                    }
                }
            }
        }

        // 3. Default fallback.
        alias_map.get(default_model).cloned()
    }
}

fn extract_text(messages: &[serde_json::Value]) -> String {
    messages
        .iter()
        .filter_map(|m| m.get("content").and_then(|c| c.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, ModelConfig, RoutingConfig, RoutingRule, ServerConfig};
    use serde_json::json;

    fn make_config(rules: Vec<RoutingRule>) -> Config {
        Config {
            server: ServerConfig {
                port: 3000,
                default_model: "default-model".to_string(),
                api_keys: vec![],
            },
            models: vec![
                ModelConfig { alias: "explicit-model".to_string(), url: "http://explicit".to_string() },
                ModelConfig { alias: "rule-model".to_string(),     url: "http://rule".to_string() },
                ModelConfig { alias: "low-prio-model".to_string(), url: "http://low-prio".to_string() },
                ModelConfig { alias: "high-prio-model".to_string(),url: "http://high-prio".to_string() },
                ModelConfig { alias: "default-model".to_string(),  url: "http://default".to_string() },
            ],
            routing: RoutingConfig { enabled: true, rules },
        }
    }

    #[test]
    fn test_explicit_alias_wins() {
        let cfg = make_config(vec![RoutingRule {
            pattern: "keyword".to_string(),
            model: "rule-model".to_string(),
            priority: 1,
        }]);
        let alias_map = cfg.alias_map();
        let router = Router::new(&cfg);
        let messages = vec![json!({"role": "user", "content": "keyword trigger"})];
        let url = router.select(Some("explicit-model"), &messages, &alias_map, &cfg.server.default_model);
        assert_eq!(url, Some("http://explicit".to_string()));
    }

    #[test]
    fn test_rule_match() {
        let cfg = make_config(vec![RoutingRule {
            pattern: "keyword".to_string(),
            model: "rule-model".to_string(),
            priority: 1,
        }]);
        let alias_map = cfg.alias_map();
        let router = Router::new(&cfg);
        let messages = vec![json!({"role": "user", "content": "please keyword this"})];
        let url = router.select(None, &messages, &alias_map, &cfg.server.default_model);
        assert_eq!(url, Some("http://rule".to_string()));
    }

    #[test]
    fn test_priority_order() {
        let cfg = make_config(vec![
            RoutingRule { pattern: "match".to_string(), model: "low-prio-model".to_string(),  priority: 2 },
            RoutingRule { pattern: "match".to_string(), model: "high-prio-model".to_string(), priority: 1 },
        ]);
        let alias_map = cfg.alias_map();
        let router = Router::new(&cfg);
        let messages = vec![json!({"role": "user", "content": "this will match both rules"})];
        let url = router.select(None, &messages, &alias_map, &cfg.server.default_model);
        assert_eq!(url, Some("http://high-prio".to_string()));
    }

    #[test]
    fn test_default_fallback() {
        let cfg = make_config(vec![RoutingRule {
            pattern: "nevermatches_xyzzy".to_string(),
            model: "rule-model".to_string(),
            priority: 1,
        }]);
        let alias_map = cfg.alias_map();
        let router = Router::new(&cfg);
        let messages = vec![json!({"role": "user", "content": "ordinary message"})];
        let url = router.select(None, &messages, &alias_map, &cfg.server.default_model);
        assert_eq!(url, Some("http://default".to_string()));
    }
}
