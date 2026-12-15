use quotabar_core::contract::{
    ContractError, Provider, ProviderStatus, ProviderUsage, Source, UsagePeriod,
};
use quotabar_providers::{
    AdapterRegistry, ClaudeCliAdapter, GeminiCliAdapter, ProviderAdapter, normalize_codex_response,
};
use serde_json::json;

const OBSERVED_AT: &str = "2026-12-08T12:00:00Z";

#[test]
fn codex_normalization_maps_only_reported_rate_limit_windows() {
    let response = json!({
        "rateLimits": {
            "planType": "plus",
            "accountId": "must-not-escape",
            "primary": {
                "usedPercent": 42,
                "windowDurationMins": 300,
                "resetsAt": 1_767_225_600_i64
            },
            "secondary": {
                "usedPercent": 68,
                "windowDurationMins": 10_080,
                "resetsAt": null
            }
        }
    });

    let usage = normalize_codex_response(&response, OBSERVED_AT).unwrap();

    assert_eq!(usage.provider, Provider::Codex);
    assert_eq!(usage.status, ProviderStatus::Available);
    assert_eq!(usage.plan.as_deref(), Some("plus"));
    assert_eq!(usage.account, None);
    assert_eq!(usage.updated_at.as_deref(), Some(OBSERVED_AT));
    assert_eq!(usage.windows.len(), 2);
    assert_eq!(usage.windows[0].period, UsagePeriod::Session);
    assert_eq!(usage.windows[0].duration_seconds, Some(18_000));
    assert_eq!(usage.windows[0].used_percent, Some(42.0));
    assert_eq!(usage.windows[0].remaining_percent, Some(58.0));
    assert_eq!(
        usage.windows[0].resets_at.as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(usage.windows[0].model, None);
    assert_eq!(usage.windows[1].period, UsagePeriod::Weekly);
    assert_eq!(usage.windows[1].duration_seconds, Some(604_800));
    assert_eq!(usage.windows[1].resets_at, None);
    assert_eq!(usage.error, None);
}

#[test]
fn codex_normalization_keeps_missing_fields_missing_and_unknown_period_custom() {
    let response = json!({
        "rateLimits": {
            "primary": {
                "windowDurationMins": 45,
                "usedPercent": null
            }
        }
    });

    let usage = normalize_codex_response(&response, OBSERVED_AT).unwrap();

    assert_eq!(usage.windows.len(), 1);
    let window = &usage.windows[0];
    assert_eq!(window.period, UsagePeriod::Custom);
    assert_eq!(window.duration_seconds, Some(2_700));
    assert_eq!(window.used_percent, None);
    assert_eq!(window.remaining_percent, None);
    assert_eq!(window.resets_at, None);
    assert_eq!(window.model, None);
    assert_eq!(usage.plan, None);
    assert_eq!(usage.account, None);
}

#[test]
fn codex_normalization_rejects_invalid_data_without_echoing_provider_payload() {
    let response = json!({
        "rateLimits": {
            "primary": {
                "usedPercent": 145,
                "windowDurationMins": 300
            }
        },
        "accountId": "private-account-value"
    });

    let error = normalize_codex_response(&response, OBSERVED_AT).unwrap_err();
    let message = format!("{} {}", error.code, error.message);
    assert!(!message.contains("private-account-value"));
    assert!(!message.contains("145"));
}

#[test]
fn claude_and_gemini_are_independently_reported_unavailable_without_interactive_parsing() {
    let registry =
        AdapterRegistry::new(vec![Box::new(ClaudeCliAdapter), Box::new(GeminiCliAdapter)]);
    assert!(registry.adapter(Provider::Claude, Source::Cli).is_some());
    assert!(registry.adapter(Provider::Claude, Source::Web).is_none());
    let results = registry.collect_all();

    let claude = results
        .iter()
        .find(|item| item.provider == Provider::Claude)
        .unwrap();
    let gemini = results
        .iter()
        .find(|item| item.provider == Provider::Gemini)
        .unwrap();
    assert_eq!(claude.status, ProviderStatus::Unavailable);
    assert_eq!(gemini.status, ProviderStatus::Unavailable);
    assert_eq!(claude.windows, Vec::new());
    assert_eq!(gemini.windows, Vec::new());
    assert_ne!(claude.error, gemini.error);
}

#[test]
fn registry_keeps_provider_failures_isolated() {
    struct FailingCodex;

    impl ProviderAdapter for FailingCodex {
        fn provider(&self) -> Provider {
            Provider::Codex
        }

        fn source(&self) -> Source {
            Source::Cli
        }

        fn collect(&self) -> Result<ProviderUsage, ContractError> {
            Err(ContractError::new(
                "unavailable",
                "simulated transport failure containing private data",
            ))
        }
    }

    let adapters = AdapterRegistry::new(vec![Box::new(FailingCodex), Box::new(ClaudeCliAdapter)]);

    let results = adapters.collect_all();

    assert_eq!(results.len(), 2);
    assert_eq!(results[0].provider, Provider::Codex);
    assert_eq!(results[0].status, ProviderStatus::Error);
    let error = results[0].error.as_ref().unwrap();
    assert_eq!(error.code, "unavailable");
    assert!(!error.message.contains("simulated transport failure"));
    assert_eq!(results[1].provider, Provider::Claude);
    assert_eq!(results[1].status, ProviderStatus::Unavailable);
}
