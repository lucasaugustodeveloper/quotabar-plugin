use quotabar_core::contract::{
    IpcRequest, IpcResponse, Provider, ProviderModelSetting, ProviderUsage, ProviderWindowSetting,
    Settings, SnapshotResult, UsageWindow,
};
use serde_json::json;

#[test]
fn decodes_and_validates_versioned_requests() {
    let request: IpcRequest = serde_json::from_value(json!({
        "version": 1,
        "id": "req-1",
        "method": "get_snapshot",
        "params": {}
    }))
    .unwrap();

    assert_eq!(request.method, "get_snapshot");
    assert!(request.validate().is_ok());
}

#[test]
fn rejects_unsupported_versions_unknown_methods_and_invalid_params() {
    for value in [
        json!({"version": 2, "id": "x", "method": "get_snapshot", "params": {}}),
        json!({"version": 1, "id": "x", "method": "unknown", "params": {}}),
        json!({"version": 1, "id": "x", "method": "refresh", "params": {"extra": true}}),
        json!({"version": 1, "id": "x", "method": "update_settings", "params": {"intervalSeconds": 5}}),
    ] {
        let request: IpcRequest = serde_json::from_value(value).unwrap();
        assert!(request.validate().is_err());
    }
}

#[test]
fn response_envelope_contains_exactly_one_of_result_or_error() {
    let success: IpcResponse = serde_json::from_value(json!({
        "version": 1, "id": "req-1", "result": {"providers": [], "updatedAt": null}
    }))
    .unwrap();
    assert!(success.validate().is_ok());

    let error: IpcResponse = serde_json::from_value(json!({
        "version": 1, "id": "req-1", "error": {"code": "unavailable", "message": "Daemon unavailable"}
    }))
    .unwrap();
    assert!(error.validate().is_ok());

    let both: IpcResponse = serde_json::from_value(json!({
        "version": 1, "id": "req-1", "result": {}, "error": {"code": "internal", "message": "Failed"}
    }))
    .unwrap();
    assert!(both.validate().is_err());
}

#[test]
fn accepts_only_documented_settings_options_and_ranges() {
    for value in [
        json!({"version": 1, "id": "x", "method": "update_settings", "params": {"compact": true}}),
        json!({"version": 1, "id": "x", "method": "update_settings", "params": {"visibleProviders": ["codex", "gemini"]}}),
        json!({"version": 1, "id": "x", "method": "update_settings", "params": {"refreshIntervalSeconds": 300}}),
    ] {
        let request: IpcRequest = serde_json::from_value(value).unwrap();
        assert!(request.validate().is_ok());
    }
    let unknown: IpcRequest = serde_json::from_value(json!({
        "version": 1, "id": "x", "method": "update_settings", "params": {"anything": true}
    }))
    .unwrap();
    assert_eq!(unknown.validate().unwrap_err().code, "invalid_request");
}

#[test]
fn settings_defaults_cover_order_visibility_display_and_refresh() {
    let settings = Settings::default();
    assert_eq!(
        settings.provider_order,
        vec![Provider::Codex, Provider::Claude, Provider::Gemini]
    );
    assert_eq!(settings.visible_providers, settings.provider_order);
    assert_eq!(settings.visible_windows, Vec::new());
    assert_eq!(settings.selected_models, Vec::new());
    assert!(!settings.compact);
    assert!(!settings.show_remaining);
    assert_eq!(settings.refresh_interval_seconds, 300);
    assert!(settings.validate().is_ok());
}

#[test]
fn settings_patch_validates_order_windows_and_selected_models() {
    for params in [
        json!({"providerOrder": ["gemini", "codex", "claude"]}),
        json!({"visibleWindows": [{"provider": "codex", "windowId": "weekly", "visible": false}]}),
        json!({"selectedModels": [{"provider": "codex", "model": "gpt-5-codex"}]}),
    ] {
        let request: IpcRequest = serde_json::from_value(json!({
            "version": 1, "id": "settings", "method": "update_settings", "params": params
        }))
        .unwrap();
        assert!(request.validate().is_ok(), "{params}");
    }

    for params in [
        json!({"providerOrder": ["codex", "codex", "gemini"]}),
        json!({"visibleWindows": [{"provider": "unknown", "windowId": "weekly", "visible": true}]}),
        json!({"visibleWindows": [{"provider": "codex", "windowId": "weekly", "visible": true}, {"provider": "codex", "windowId": "weekly", "visible": false}]}),
        json!({"selectedModels": [{"provider": "codex", "model": ""}]}),
        json!({"selectedModels": [{"provider": "codex", "model": "gpt-5"}, {"provider": "codex", "model": "gpt-5-mini"}]}),
    ] {
        let request: IpcRequest = serde_json::from_value(json!({
            "version": 1, "id": "settings", "method": "update_settings", "params": params
        }))
        .unwrap();
        assert_eq!(
            request.validate().unwrap_err().code,
            "invalid_request",
            "{params}"
        );
    }

    let invalid_settings = Settings {
        provider_order: vec![Provider::Codex, Provider::Codex, Provider::Gemini],
        visible_providers: vec![Provider::Codex],
        visible_windows: vec![ProviderWindowSetting {
            provider: Provider::Codex,
            window_id: "weekly".into(),
            visible: false,
        }],
        selected_models: vec![ProviderModelSetting {
            provider: Provider::Codex,
            model: "gpt-5-codex".into(),
        }],
        ..Settings::default()
    };
    assert_eq!(
        invalid_settings.validate().unwrap_err().code,
        "invalid_data"
    );
}

#[test]
fn provider_and_window_keep_unknown_values_null_and_reject_out_of_range_percentages() {
    let usage: ProviderUsage = serde_json::from_value(json!({
        "provider": "gemini", "source": "cli", "status": "unavailable",
        "plan": null, "account": null, "windows": [], "updatedAt": null, "error": null
    }))
    .unwrap();
    assert!(usage.validate().is_ok());

    let window: UsageWindow = serde_json::from_value(json!({
        "id": "primary", "label": "Primary", "period": "custom",
        "durationSeconds": null, "usedPercent": 25.0, "remainingPercent": 75.0,
        "resetsAt": "2026-12-08T12:00:00Z", "model": null, "sharedQuotaId": null
    }))
    .unwrap();
    assert!(window.validate().is_ok());

    let invalid: UsageWindow = serde_json::from_value(json!({
        "id": "primary", "label": "Primary", "period": "session",
        "durationSeconds": null, "usedPercent": 120.0, "remainingPercent": null,
        "resetsAt": null, "model": null, "sharedQuotaId": null
    }))
    .unwrap();
    assert!(invalid.validate().is_err());
}

#[test]
fn timestamp_must_use_utc_z_form() {
    let offset_timestamp: UsageWindow = serde_json::from_value(json!({
        "id": "primary", "label": "Primary", "period": "session",
        "durationSeconds": null, "usedPercent": null, "remainingPercent": null,
        "resetsAt": "2026-12-08T12:00:00-03:00", "model": null, "sharedQuotaId": null
    }))
    .unwrap();
    assert_eq!(
        offset_timestamp.validate().unwrap_err().code,
        "invalid_data"
    );
}

#[test]
fn sanitized_fixtures_cover_success_missing_error_and_stale_snapshots() {
    for (fixture, is_snapshot) in [
        (
            include_str!("../../../tests/fixtures/ipc/snapshot-success.json"),
            true,
        ),
        (
            include_str!("../../../tests/fixtures/ipc/snapshot-missing-fields.json"),
            true,
        ),
        (
            include_str!("../../../tests/fixtures/ipc/error-unavailable.json"),
            false,
        ),
        (
            include_str!("../../../tests/fixtures/ipc/snapshot-stale.json"),
            true,
        ),
    ] {
        let value: serde_json::Value = serde_json::from_str(fixture).unwrap();
        assert_eq!(value["version"], 1);
        if is_snapshot {
            let snapshot: SnapshotResult = serde_json::from_value(value["result"].clone()).unwrap();
            assert!(snapshot.validate().is_ok());
        } else {
            let response: IpcResponse = serde_json::from_value(value).unwrap();
            assert!(response.validate().is_ok());
        }
    }
}
