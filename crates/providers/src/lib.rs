//! Provider adapters and conservative normalization of provider data.

use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use quotabar_core::contract::{
    ContractError, Provider, ProviderStatus, ProviderUsage, Source, UsagePeriod, UsageWindow,
};
use serde_json::{Value, json};

const APP_SERVER_TIMEOUT: Duration = Duration::from_secs(10);
const APP_SERVER_MAX_LINE_BYTES: usize = 65_536;

/// A single provider/source collection implementation.
pub trait ProviderAdapter: Send + Sync {
    fn provider(&self) -> Provider;
    fn source(&self) -> Source;
    fn collect(&self) -> Result<ProviderUsage, ContractError>;
}

/// Runs every registered adapter independently and returns one result per adapter.
pub struct AdapterRegistry {
    adapters: Vec<Box<dyn ProviderAdapter>>,
}

impl AdapterRegistry {
    #[must_use]
    pub fn new(adapters: Vec<Box<dyn ProviderAdapter>>) -> Self {
        Self { adapters }
    }

    #[must_use]
    pub fn adapter(&self, provider: Provider, source: Source) -> Option<&dyn ProviderAdapter> {
        self.adapters
            .iter()
            .find(|adapter| adapter.provider() == provider && adapter.source() == source)
            .map(Box::as_ref)
    }

    #[must_use]
    pub fn collect_all(&self) -> Vec<ProviderUsage> {
        self.adapters
            .iter()
            .map(|adapter| match adapter.collect() {
                Ok(usage) => usage,
                Err(error) => failure_usage(adapter.provider(), adapter.source(), error),
            })
            .collect()
    }
}

impl Default for AdapterRegistry {
    fn default() -> Self {
        Self::new(vec![
            Box::new(CodexAdapter::default()),
            Box::new(ClaudeCliAdapter),
            Box::new(GeminiCliAdapter),
        ])
    }
}

/// Reads Codex rate limits through its local app-server stdio protocol.
pub struct CodexAdapter {
    executable: String,
}

impl CodexAdapter {
    #[must_use]
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
        }
    }
}

impl Default for CodexAdapter {
    fn default() -> Self {
        Self::new("codex")
    }
}

impl ProviderAdapter for CodexAdapter {
    fn provider(&self) -> Provider {
        Provider::Codex
    }

    fn source(&self) -> Source {
        Source::Cli
    }

    fn collect(&self) -> Result<ProviderUsage, ContractError> {
        let response = read_codex_rate_limits(&self.executable)?;
        let now = unix_now_seconds()?;
        normalize_codex_response(&response, &unix_seconds_to_rfc3339(now)?)
    }
}

/// Claude Code has no documented non-interactive usage contract in the T01 evidence.
/// Keep its result independent and unavailable until an authorized interface is verified.
pub struct ClaudeCliAdapter;

impl ProviderAdapter for ClaudeCliAdapter {
    fn provider(&self) -> Provider {
        Provider::Claude
    }

    fn source(&self) -> Source {
        Source::Cli
    }

    fn collect(&self) -> Result<ProviderUsage, ContractError> {
        Ok(unsupported_cli_usage(
            Provider::Claude,
            "Claude Code usage is not available through a verified non-interactive interface",
        ))
    }
}

/// Gemini CLI has no verified non-interactive usage contract in the T01 evidence.
/// Do not invoke or parse its interactive commands for background monitoring.
pub struct GeminiCliAdapter;

impl ProviderAdapter for GeminiCliAdapter {
    fn provider(&self) -> Provider {
        Provider::Gemini
    }

    fn source(&self) -> Source {
        Source::Cli
    }

    fn collect(&self) -> Result<ProviderUsage, ContractError> {
        Ok(unsupported_cli_usage(
            Provider::Gemini,
            "Gemini CLI usage is not available through a verified non-interactive interface",
        ))
    }
}

/// Normalize the JSON-RPC result or a direct app-server result from T01.
/// Only fields present in the provider response are retained; account identifiers are discarded.
pub fn normalize_codex_response(
    response: &Value,
    observed_at: &str,
) -> Result<ProviderUsage, ContractError> {
    validate_utc_timestamp(observed_at)?;
    let result = response.get("result").unwrap_or(response);
    let limits = result
        .get("rateLimits")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_provider_data())?;

    let plan = limits
        .get("planType")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let model = limits
        .get("normalModelSlug")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut windows = Vec::new();
    for slot in ["primary", "secondary"] {
        let Some(value) = limits.get(slot).filter(|value| !value.is_null()) else {
            continue;
        };
        let bucket = value.as_object().ok_or_else(invalid_provider_data)?;
        windows.push(normalize_codex_window(slot, bucket, model.as_deref())?);
    }

    let usage = ProviderUsage {
        provider: Provider::Codex,
        source: Source::Cli,
        status: ProviderStatus::Available,
        plan,
        account: None,
        windows,
        updated_at: Some(observed_at.to_owned()),
        error: None,
    };
    usage.validate()?;
    Ok(usage)
}

fn normalize_codex_window(
    slot: &str,
    bucket: &serde_json::Map<String, Value>,
    model: Option<&str>,
) -> Result<UsageWindow, ContractError> {
    let duration_seconds = match bucket.get("windowDurationMins") {
        Some(Value::Null) | None => None,
        Some(value) => Some(
            value
                .as_u64()
                .and_then(|minutes| minutes.checked_mul(60))
                .ok_or_else(invalid_provider_data)?,
        ),
    };
    let period = match duration_seconds {
        Some(18_000) => UsagePeriod::Session,
        Some(604_800) => UsagePeriod::Weekly,
        Some(86_400) => UsagePeriod::Daily,
        Some(2_592_000) => UsagePeriod::Monthly,
        _ => UsagePeriod::Custom,
    };
    let used_percent = match bucket.get("usedPercent") {
        Some(Value::Null) | None => None,
        Some(value) => {
            let percent = value.as_f64().ok_or_else(invalid_provider_data)?;
            if !percent.is_finite() || !(0.0..=100.0).contains(&percent) {
                return Err(invalid_provider_data());
            }
            Some(percent)
        }
    };
    let remaining_percent = used_percent.map(|used| 100.0 - used);
    let resets_at = match bucket.get("resetsAt") {
        Some(Value::Null) | None => None,
        Some(value) => {
            let seconds = value.as_i64().ok_or_else(invalid_provider_data)?;
            Some(unix_seconds_to_rfc3339(seconds)?)
        }
    };
    let id = bucket
        .get("limitId")
        .and_then(Value::as_str)
        .map_or_else(|| slot.to_owned(), |limit_id| format!("{slot}:{limit_id}"));

    Ok(UsageWindow {
        id,
        label: slot.to_owned(),
        period,
        duration_seconds,
        used_percent,
        remaining_percent,
        resets_at,
        model: model.map(str::to_owned),
        shared_quota_id: None,
    })
}

fn read_codex_rate_limits(executable: &str) -> Result<Value, ContractError> {
    let mut child = Command::new(executable)
        .args(["app-server", "--listen", "stdio://"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ContractError::new("unavailable", "Codex app-server could not start"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| ContractError::new("unavailable", "Codex app-server is unavailable"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ContractError::new("unavailable", "Codex app-server is unavailable"))?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            let mut bounded_reader = reader.by_ref().take((APP_SERVER_MAX_LINE_BYTES + 1) as u64);
            match bounded_reader.read_line(&mut line) {
                Ok(0) => {
                    let _ = sender.send(Err("closed"));
                    break;
                }
                Ok(bytes) if bytes <= APP_SERVER_MAX_LINE_BYTES => {
                    if sender.send(Ok(line)).is_err() {
                        break;
                    }
                }
                Ok(_) => {
                    let _ = sender.send(Err("invalid_response"));
                    break;
                }
                Err(_) => {
                    let _ = sender.send(Err("invalid_response"));
                    break;
                }
            }
        }
    });

    let exchange = (|| {
        write_json_line(
            &mut stdin,
            &json!({
                "id": 1,
                "method": "initialize",
                "params": {
                    "clientInfo": {"name": "quotabar", "title": "QuotaBar", "version": "0.1.0"},
                    "capabilities": {}
                }
            }),
        )?;
        let _ = read_response(&receiver, 1, APP_SERVER_TIMEOUT)?;
        write_json_line(&mut stdin, &json!({"method": "initialized", "params": {}}))?;
        write_json_line(
            &mut stdin,
            &json!({"id": 2, "method": "account/rateLimits/read", "params": {}}),
        )?;
        read_response(&receiver, 2, APP_SERVER_TIMEOUT)
    })();

    let _ = child.kill();
    let _ = child.wait();
    exchange
}

fn write_json_line(writer: &mut impl Write, value: &Value) -> Result<(), ContractError> {
    serde_json::to_writer(&mut *writer, value)
        .and_then(|()| writer.write_all(b"\n").map_err(serde_json::Error::io))
        .map_err(|_| ContractError::new("unavailable", "Codex app-server communication failed"))
}

fn read_response(
    receiver: &mpsc::Receiver<Result<String, &'static str>>,
    id: u64,
    timeout: Duration,
) -> Result<Value, ContractError> {
    loop {
        let line = receiver
            .recv_timeout(timeout)
            .map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => {
                    ContractError::new("timeout", "Codex app-server request timed out")
                }
                mpsc::RecvTimeoutError::Disconnected => {
                    ContractError::new("unavailable", "Codex app-server closed unexpectedly")
                }
            })?
            .map_err(|code| match code {
                "invalid_response" => {
                    ContractError::new("invalid_response", "Codex app-server returned invalid data")
                }
                _ => ContractError::new("unavailable", "Codex app-server closed unexpectedly"),
            })?;
        let message: Value = serde_json::from_str(&line).map_err(|_| {
            ContractError::new("invalid_response", "Codex app-server returned invalid data")
        })?;
        if message.get("id").and_then(Value::as_u64) != Some(id) {
            continue;
        }
        if let Some(error) = message.get("error") {
            let authentication_required = error.get("code").and_then(Value::as_i64) == Some(-32600)
                && error
                    .get("message")
                    .and_then(Value::as_str)
                    .is_some_and(|message| {
                        message
                            .to_ascii_lowercase()
                            .contains("authentication required to read rate limits")
                    });
            if authentication_required {
                return Err(ContractError::new(
                    "authentication_required",
                    "Codex authentication is required to read rate limits",
                ));
            }
            return Err(ContractError::new(
                "unavailable",
                "Codex app-server request failed",
            ));
        }
        return message.get("result").cloned().ok_or_else(|| {
            ContractError::new(
                "invalid_response",
                "Codex app-server response is incomplete",
            )
        });
    }
}

fn unsupported_cli_usage(provider: Provider, message: &str) -> ProviderUsage {
    ProviderUsage {
        provider,
        source: Source::Cli,
        status: ProviderStatus::Unavailable,
        plan: None,
        account: None,
        windows: Vec::new(),
        updated_at: None,
        error: Some(ContractError::new("unavailable", message)),
    }
}

fn failure_usage(provider: Provider, source: Source, error: ContractError) -> ProviderUsage {
    let code = match error.code.as_str() {
        "timeout" => "timeout",
        "invalid_response" => "invalid_response",
        "invalid_data" => "invalid_data",
        "authentication_required" => "authentication_required",
        _ => "unavailable",
    };
    ProviderUsage {
        provider,
        source,
        status: if code == "authentication_required" {
            ProviderStatus::AuthenticationRequired
        } else {
            ProviderStatus::Error
        },
        plan: None,
        account: None,
        windows: Vec::new(),
        updated_at: None,
        error: Some(ContractError::new(
            code,
            match code {
                "timeout" => "Provider request timed out",
                "invalid_response" | "invalid_data" => "Provider returned invalid data",
                _ => "Provider could not be queried",
            },
        )),
    }
}

fn invalid_provider_data() -> ContractError {
    ContractError::new("invalid_data", "Provider returned invalid data")
}

fn unix_now_seconds() -> Result<i64, ContractError> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ContractError::new("invalid_data", "System clock is invalid"))?
        .as_secs()
        .try_into()
        .map_err(|_| ContractError::new("invalid_data", "System clock is invalid"))
}

fn unix_seconds_to_rfc3339(seconds: i64) -> Result<String, ContractError> {
    if seconds < 0 {
        return Err(invalid_provider_data());
    }
    let days = seconds / 86_400;
    let day_seconds = seconds % 86_400;
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = month_part + if month_part < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    if !(0..=9999).contains(&year) {
        return Err(invalid_provider_data());
    }
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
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
    if shape_ok {
        Ok(())
    } else {
        Err(ContractError::new(
            "invalid_data",
            "Observation timestamp is invalid",
        ))
    }
}

#[cfg(test)]
mod failure_tests {
    use super::*;

    #[test]
    fn app_server_response_timeout_is_classified_and_sanitized() {
        let (_sender, receiver) = mpsc::channel();

        let error = read_response(&receiver, 2, Duration::from_millis(1)).unwrap_err();

        assert_eq!(error.code, "timeout");
        assert_eq!(error.message, "Codex app-server request timed out");
        let usage = failure_usage(Provider::Codex, Source::Cli, error);
        assert_eq!(usage.status, ProviderStatus::Error);
        assert_eq!(usage.error.unwrap().code, "timeout");
    }

    #[test]
    fn malformed_and_oversized_app_server_output_are_invalid_responses() {
        for event in [Ok("not-json\n".to_owned()), Err("invalid_response")] {
            let (sender, receiver) = mpsc::channel();
            sender.send(event).unwrap();

            let error = read_response(&receiver, 2, Duration::from_secs(1)).unwrap_err();

            assert_eq!(error.code, "invalid_response");
            assert!(!error.message.contains("not-json"));
            let usage = failure_usage(Provider::Codex, Source::Cli, error);
            assert_eq!(usage.status, ProviderStatus::Error);
            assert_eq!(usage.error.unwrap().code, "invalid_response");
        }
    }

    #[test]
    fn known_codex_authentication_error_is_reduced_to_a_sanitized_status() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(Ok(json!({
                "id": 2,
                "error": {
                    "code": -32600,
                    "message": "codex account authentication required to read rate limits",
                    "data": {"token": "private-token-value"}
                }
            })
            .to_string()))
            .unwrap();

        let error = read_response(&receiver, 2, Duration::from_secs(1)).unwrap_err();
        let usage = failure_usage(Provider::Codex, Source::Cli, error);

        assert_eq!(usage.status, ProviderStatus::AuthenticationRequired);
        let error = usage.error.unwrap();
        assert_eq!(error.code, "authentication_required");
        assert!(!error.message.contains("private-token-value"));
    }

    #[test]
    fn other_app_server_errors_do_not_expose_raw_details() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(Ok(json!({
                "id": 2,
                "error": {
                    "code": -32603,
                    "message": "request failed with private-token-value"
                }
            })
            .to_string()))
            .unwrap();

        let error = read_response(&receiver, 2, Duration::from_secs(1)).unwrap_err();

        assert_eq!(error.code, "unavailable");
        assert!(!error.message.contains("private-token-value"));
    }
}
