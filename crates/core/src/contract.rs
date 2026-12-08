//! Version 1 newline-delimited JSON IPC wire types and validation.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const IPC_VERSION: u32 = 1;
pub const MAX_MESSAGE_BYTES: usize = 65_536;
pub const REQUEST_TIMEOUT_MILLIS: u64 = 5_000;
pub const MIN_REFRESH_INTERVAL_SECONDS: u64 = 60;
pub const MAX_REFRESH_INTERVAL_SECONDS: u64 = 3_600;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IpcRequest {
    pub version: u32,
    pub id: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

impl IpcRequest {
    /// Validates the request envelope, method, and method-specific parameters.
    ///
    /// # Errors
    ///
    /// Returns a sanitized contract error when the request is unsupported or malformed.
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.version != IPC_VERSION {
            return Err(ContractError::new(
                "unsupported_version",
                "Unsupported protocol version",
            ));
        }
        if self.id.is_empty() || self.id.len() > 128 || self.id.chars().any(char::is_control) {
            return Err(ContractError::new(
                "invalid_request",
                "Request id is invalid",
            ));
        }
        let params = self.params.as_object().ok_or_else(|| {
            ContractError::new("invalid_request", "Request params must be an object")
        })?;
        match self.method.as_str() {
            "get_snapshot" | "refresh" | "get_settings" => {
                if !params.is_empty() {
                    return Err(ContractError::new(
                        "invalid_request",
                        "Method does not accept parameters",
                    ));
                }
            }
            "update_settings" => validate_settings_patch(params)?,
            _ => {
                return Err(ContractError::new(
                    "method_not_found",
                    "Method is not supported",
                ));
            }
        }
        Ok(())
    }
}

fn validate_settings_patch(params: &serde_json::Map<String, Value>) -> Result<(), ContractError> {
    if params.is_empty() {
        return Err(ContractError::new(
            "invalid_request",
            "Settings patch must not be empty",
        ));
    }
    for (key, value) in params {
        let valid = match key.as_str() {
            "compact" | "showRemaining" => value.is_boolean(),
            "refreshIntervalSeconds" => value.as_u64().is_some_and(|seconds| {
                (MIN_REFRESH_INTERVAL_SECONDS..=MAX_REFRESH_INTERVAL_SECONDS).contains(&seconds)
            }),
            "visibleProviders" => value.as_array().is_some_and(|providers| {
                providers.iter().all(|provider| {
                    matches!(provider.as_str(), Some("codex" | "claude" | "gemini"))
                })
            }),
            "providerOrder" => value.as_array().is_some_and(|providers| {
                let parsed = providers
                    .iter()
                    .map(|provider| serde_json::from_value::<Provider>(provider.clone()))
                    .collect::<Result<Vec<_>, _>>();
                parsed.is_ok_and(|providers| {
                    providers.len() == 3
                        && providers
                            .iter()
                            .copied()
                            .collect::<std::collections::HashSet<_>>()
                            .len()
                            == 3
                })
            }),
            "visibleWindows" => value.as_array().is_some_and(|windows| {
                let valid_entries = windows
                    .iter()
                    .filter_map(|window| window.as_object())
                    .filter_map(|window| {
                        Some((
                            window.get("provider")?.as_str()?,
                            window.get("windowId")?.as_str()?,
                        ))
                    })
                    .collect::<std::collections::HashSet<_>>();
                windows.len() <= 256
                    && valid_entries.len() == windows.len()
                    && windows.iter().all(|window| {
                        let Some(window) = window.as_object() else {
                            return false;
                        };
                        if window.len() != 3
                            || !window.contains_key("provider")
                            || !window.contains_key("windowId")
                            || !window.contains_key("visible")
                            || !window["visible"].is_boolean()
                        {
                            return false;
                        }
                        serde_json::from_value::<Provider>(window["provider"].clone()).is_ok()
                            && valid_setting_text(&window["windowId"], 128)
                    })
            }),
            "selectedModels" => value.as_array().is_some_and(|models| {
                models.len() <= 3
                    && models.iter().all(|model| {
                        let Some(model) = model.as_object() else {
                            return false;
                        };
                        model.len() == 2
                            && model.contains_key("provider")
                            && model.contains_key("model")
                            && serde_json::from_value::<Provider>(model["provider"].clone()).is_ok()
                            && valid_setting_text(&model["model"], 256)
                    })
                    && models
                        .iter()
                        .filter_map(|model| model.get("provider"))
                        .filter_map(Value::as_str)
                        .collect::<std::collections::HashSet<_>>()
                        .len()
                        == models.len()
            }),
            _ => false,
        };
        if !valid {
            return Err(ContractError::new(
                "invalid_request",
                "Settings patch contains an unsupported option or value",
            ));
        }
    }
    Ok(())
}

fn valid_setting_text(value: &Value, max_bytes: usize) -> bool {
    value.as_str().is_some_and(|text| {
        !text.is_empty() && text.len() <= max_bytes && !text.chars().any(char::is_control)
    })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IpcResponse {
    pub version: u32,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ContractError>,
}

impl IpcResponse {
    /// Validates the response envelope and its result/error exclusivity.
    ///
    /// # Errors
    ///
    /// Returns a contract error when the version, ID, or envelope is invalid.
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.version != IPC_VERSION {
            return Err(ContractError::new(
                "unsupported_version",
                "Unsupported protocol version",
            ));
        }
        if self.id.is_empty() || self.id.len() > 128 {
            return Err(ContractError::new(
                "invalid_request",
                "Response id is invalid",
            ));
        }
        if self.result.is_some() == self.error.is_some() {
            return Err(ContractError::new(
                "invalid_response",
                "Response must contain exactly one of result or error",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractError {
    pub code: String,
    pub message: String,
}

impl ContractError {
    #[must_use]
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Codex,
    Claude,
    Gemini,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Cli,
    Web,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Available,
    Unavailable,
    AuthenticationRequired,
    Error,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderUsage {
    pub provider: Provider,
    pub source: Source,
    pub status: ProviderStatus,
    pub plan: Option<String>,
    pub account: Option<String>,
    pub windows: Vec<UsageWindow>,
    pub updated_at: Option<String>,
    pub error: Option<ContractError>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotResult {
    pub providers: Vec<ProviderUsage>,
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale: Option<bool>,
}

impl SnapshotResult {
    /// Validates the snapshot timestamp and every provider record.
    ///
    /// # Errors
    ///
    /// Returns a contract error when snapshot data is invalid.
    pub fn validate(&self) -> Result<(), ContractError> {
        if let Some(timestamp) = &self.updated_at {
            validate_utc_timestamp(timestamp)?;
        }
        for provider in &self.providers {
            provider.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderWindowSetting {
    pub provider: Provider,
    pub window_id: String,
    pub visible: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderModelSetting {
    pub provider: Provider,
    pub model: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub compact: bool,
    pub show_remaining: bool,
    pub visible_providers: Vec<Provider>,
    /// Display ordering retained when providers are hidden.
    pub provider_order: Vec<Provider>,
    pub visible_windows: Vec<ProviderWindowSetting>,
    pub selected_models: Vec<ProviderModelSetting>,
    pub refresh_interval_seconds: u64,
}

impl Default for Settings {
    fn default() -> Self {
        let provider_order = vec![Provider::Codex, Provider::Claude, Provider::Gemini];
        Self {
            compact: false,
            show_remaining: false,
            visible_providers: provider_order.clone(),
            provider_order,
            visible_windows: Vec::new(),
            selected_models: Vec::new(),
            refresh_interval_seconds: 300,
        }
    }
}

impl Settings {
    /// Validates persisted preferences and their supported ranges.
    ///
    /// # Errors
    ///
    /// Returns a contract error when a preference is invalid or inconsistent.
    pub fn validate(&self) -> Result<(), ContractError> {
        let all_providers = [Provider::Codex, Provider::Claude, Provider::Gemini];
        if self.provider_order.len() != all_providers.len()
            || all_providers
                .iter()
                .any(|provider| !self.provider_order.contains(provider))
            || self
                .provider_order
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != all_providers.len()
        {
            return Err(ContractError::new(
                "invalid_data",
                "Provider order must contain each supported provider once",
            ));
        }
        if self
            .visible_providers
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != self.visible_providers.len()
            || self
                .visible_providers
                .iter()
                .any(|provider| !self.provider_order.contains(provider))
        {
            return Err(ContractError::new(
                "invalid_data",
                "Visible providers must be unique supported providers",
            ));
        }
        if self.visible_windows.len() > 256
            || self.visible_windows.iter().any(|setting| {
                setting.window_id.is_empty()
                    || setting.window_id.len() > 128
                    || setting.window_id.chars().any(char::is_control)
            })
            || self
                .visible_windows
                .iter()
                .map(|setting| (&setting.provider, &setting.window_id))
                .collect::<std::collections::HashSet<_>>()
                .len()
                != self.visible_windows.len()
        {
            return Err(ContractError::new(
                "invalid_data",
                "Window visibility settings are invalid",
            ));
        }
        if self.selected_models.len() > 3
            || self.selected_models.iter().any(|setting| {
                setting.model.is_empty()
                    || setting.model.len() > 256
                    || setting.model.chars().any(char::is_control)
            })
            || self
                .selected_models
                .iter()
                .map(|setting| &setting.provider)
                .collect::<std::collections::HashSet<_>>()
                .len()
                != self.selected_models.len()
        {
            return Err(ContractError::new(
                "invalid_data",
                "Selected model settings are invalid",
            ));
        }
        if !(MIN_REFRESH_INTERVAL_SECONDS..=MAX_REFRESH_INTERVAL_SECONDS)
            .contains(&self.refresh_interval_seconds)
        {
            return Err(ContractError::new(
                "invalid_data",
                "Refresh interval is outside the supported range",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RefreshResult {
    pub accepted: bool,
}

impl ProviderUsage {
    /// Validates timestamps, windows, and the provider status/error relationship.
    ///
    /// # Errors
    ///
    /// Returns a contract error when provider usage is malformed.
    pub fn validate(&self) -> Result<(), ContractError> {
        if let Some(timestamp) = &self.updated_at {
            validate_utc_timestamp(timestamp)?;
        }
        for window in &self.windows {
            window.validate()?;
        }
        if self.status == ProviderStatus::Available && self.error.is_some() {
            return Err(ContractError::new(
                "invalid_data",
                "Available provider cannot include an error",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsagePeriod {
    Session,
    Daily,
    Weekly,
    Monthly,
    Custom,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageWindow {
    pub id: String,
    pub label: String,
    pub period: UsagePeriod,
    pub duration_seconds: Option<u64>,
    pub used_percent: Option<f64>,
    pub remaining_percent: Option<f64>,
    pub resets_at: Option<String>,
    pub model: Option<String>,
    pub shared_quota_id: Option<String>,
}

impl UsageWindow {
    /// Validates identity, percentages, and reset timestamps.
    ///
    /// # Errors
    ///
    /// Returns a contract error when a window contains invalid data.
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.id.is_empty() || self.label.is_empty() {
            return Err(ContractError::new(
                "invalid_data",
                "Window id and label must not be empty",
            ));
        }
        for percentage in [self.used_percent, self.remaining_percent]
            .into_iter()
            .flatten()
        {
            if !(0.0..=100.0).contains(&percentage) {
                return Err(ContractError::new(
                    "invalid_data",
                    "Usage percentages must be between 0 and 100",
                ));
            }
        }
        if let Some(timestamp) = &self.resets_at {
            validate_utc_timestamp(timestamp)?;
        }
        Ok(())
    }
}

fn validate_utc_timestamp(timestamp: &str) -> Result<(), ContractError> {
    let bytes = timestamp.as_bytes();
    let shape_ok = bytes.len() == 20
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'Z'
        && [0..4, 5..7, 8..10, 11..13, 14..16, 17..19]
            .iter()
            .all(|range| bytes[range.clone()].iter().all(u8::is_ascii_digit));
    if !shape_ok {
        return Err(ContractError::new(
            "invalid_data",
            "Timestamp must be UTC RFC 3339 ending in Z",
        ));
    }
    Ok(())
}
