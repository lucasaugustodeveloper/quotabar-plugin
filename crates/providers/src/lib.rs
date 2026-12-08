//! Provider adapters and conservative normalization of provider data.

use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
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

    /// Collects and normalizes one provider/source usage snapshot.
    ///
    /// # Errors
    ///
    /// Returns a sanitized provider error when collection or normalization fails.
    fn collect(&self) -> Result<ProviderUsage, ContractError>;

    /// Collects usage and optional retry timing supplied by the source.
    ///
    /// # Errors
    ///
    /// Returns a collection failure, including an optional minimum retry delay.
    fn collect_with_metadata(&self) -> Result<ProviderUsage, CollectionFailure> {
        self.collect().map_err(|error| CollectionFailure {
            error,
            retry_after: None,
        })
    }
}

/// A collection failure with an optional provider supplied minimum retry delay.
#[derive(Clone, Debug)]
pub struct CollectionFailure {
    pub error: ContractError,
    pub retry_after: Option<Duration>,
}

/// Scheduler timing policy. Jitter is symmetric around each exponential backoff.
#[derive(Clone, Copy, Debug)]
pub struct SchedulerConfig {
    pub refresh_interval: Duration,
    pub stale_after: Duration,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
    /// Fraction between zero and one; 0.25 means ±25%.
    pub jitter_fraction: f64,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            refresh_interval: Duration::from_mins(5),
            stale_after: Duration::from_mins(15),
            initial_backoff: Duration::from_secs(10),
            max_backoff: Duration::from_mins(15),
            jitter_fraction: 0.2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CachedProviderSnapshot {
    /// Last validated success. Failures never replace this value.
    pub last_success: Option<ProviderUsage>,
    /// Sanitized error from the most recent failed attempt, if any.
    pub latest_error: Option<ContractError>,
    pub last_success_at: Option<Instant>,
    pub stale: bool,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct AdapterKey {
    provider: Provider,
    source: Source,
}

#[derive(Default)]
struct CacheEntry {
    last_success: Option<ProviderUsage>,
    latest_error: Option<ContractError>,
    last_success_at: Option<Instant>,
    next_attempt_at: Option<Instant>,
    consecutive_failures: u32,
    in_flight: bool,
}

/// Due-driven scheduler and last-success cache. Call `refresh_due` on the
/// configured interval from the daemon's event loop; `now` is explicit so
/// callers and tests can drive time without sleeping.
pub struct ProviderScheduler {
    adapters: Vec<Arc<dyn ProviderAdapter>>,
    config: SchedulerConfig,
    refresh_interval_seconds: AtomicU64,
    entries: Mutex<HashMap<AdapterKey, CacheEntry>>,
    jitter_state: AtomicU64,
}

impl ProviderScheduler {
    #[must_use]
    pub fn new(adapters: Vec<Arc<dyn ProviderAdapter>>, mut config: SchedulerConfig) -> Self {
        if config.refresh_interval.is_zero() {
            config.refresh_interval = Duration::from_mins(5);
        }
        if config.stale_after.is_zero() {
            config.stale_after = config.refresh_interval;
        }
        if config.initial_backoff.is_zero() {
            config.initial_backoff = Duration::from_secs(1);
        }
        if config.max_backoff < config.initial_backoff {
            config.max_backoff = config.initial_backoff;
        }
        if !config.jitter_fraction.is_finite() {
            config.jitter_fraction = 0.0;
        }
        config.jitter_fraction = config.jitter_fraction.clamp(0.0, 1.0);
        let entries = adapters
            .iter()
            .map(|adapter| {
                (
                    AdapterKey {
                        provider: adapter.provider(),
                        source: adapter.source(),
                    },
                    CacheEntry::default(),
                )
            })
            .collect();
        let jitter_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| {
                u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
            });
        Self {
            adapters,
            config,
            refresh_interval_seconds: AtomicU64::new(config.refresh_interval.as_secs().max(1)),
            entries: Mutex::new(entries),
            jitter_state: AtomicU64::new(jitter_seed),
        }
    }

    /// Changes the periodic due interval without rebuilding adapters or cache.
    pub fn set_refresh_interval(&self, refresh_interval: Duration) {
        self.refresh_interval_seconds
            .store(refresh_interval.as_secs().max(1), Ordering::Relaxed);
    }

    /// Collects due adapters concurrently. A source remains marked in flight
    /// until its collection finishes, so overlapping ticks cannot duplicate it.
    pub fn refresh_due(&self, now: Instant) {
        let wall_now = system_utc_timestamp();
        self.refresh_due_at(now, &wall_now);
    }

    /// Immediately refreshes adapters whose retry/backoff period has elapsed.
    pub fn refresh_now(&self) {
        let wall_now = system_utc_timestamp();
        self.refresh_now_at(Instant::now(), &wall_now);
    }

    /// Testable form of `refresh_due` with an explicit wall clock for reset
    /// expiry checks; timestamps must be UTC RFC 3339 in the contract format.
    pub fn refresh_due_at(&self, now: Instant, wall_now: &str) {
        self.refresh_at(now, wall_now, false);
    }

    /// Manual refresh that bypasses the regular interval but preserves retry
    /// delays and the in-flight guard.
    pub fn refresh_now_at(&self, now: Instant, wall_now: &str) {
        self.refresh_at(now, wall_now, true);
    }

    fn refresh_at(&self, now: Instant, wall_now: &str, force: bool) {
        if validate_utc_timestamp(wall_now).is_err() {
            return;
        }
        let due = {
            let mut entries = self
                .entries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.adapters
                .iter()
                .filter_map(|adapter| {
                    let key = AdapterKey {
                        provider: adapter.provider(),
                        source: adapter.source(),
                    };
                    let entry = entries.get_mut(&key)?;
                    let reset_expired = entry.last_success.as_ref().is_some_and(|usage| {
                        usage.windows.iter().any(|window| {
                            window
                                .resets_at
                                .as_deref()
                                .is_some_and(|reset| reset <= wall_now)
                        })
                    });
                    let due = if let Some(retry_at) = entry.next_attempt_at {
                        now >= retry_at
                    } else {
                        force
                            || reset_expired
                            || entry.last_success_at.is_none_or(|last| {
                                now >= last
                                    + Duration::from_secs(
                                        self.refresh_interval_seconds.load(Ordering::Relaxed),
                                    )
                            })
                    };
                    if entry.in_flight || !due {
                        return None;
                    }
                    entry.in_flight = true;
                    Some((key, Arc::clone(adapter)))
                })
                .collect::<Vec<_>>()
        };

        thread::scope(|scope| {
            let jobs = due
                .into_iter()
                .map(|(key, adapter)| (key, scope.spawn(move || adapter.collect_with_metadata())))
                .collect::<Vec<_>>();
            for (key, job) in jobs {
                let result = job.join().unwrap_or_else(|_| {
                    Err(CollectionFailure {
                        error: ContractError::new("unavailable", "Provider collection failed"),
                        retry_after: None,
                    })
                });
                self.finish_attempt(key, now, result);
            }
        });
    }

    #[must_use]
    pub fn snapshot(
        &self,
        provider: Provider,
        source: Source,
        now: Instant,
    ) -> Option<CachedProviderSnapshot> {
        self.snapshot_at(provider, source, now, &system_utc_timestamp())
    }

    #[must_use]
    pub fn snapshot_at(
        &self,
        provider: Provider,
        source: Source,
        now: Instant,
        wall_now: &str,
    ) -> Option<CachedProviderSnapshot> {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = entries.get(&AdapterKey { provider, source })?;
        let reset_expired = entry.last_success.as_ref().is_some_and(|usage| {
            usage.windows.iter().any(|window| {
                window
                    .resets_at
                    .as_deref()
                    .is_some_and(|reset| reset <= wall_now)
            })
        });
        Some(CachedProviderSnapshot {
            last_success: entry.last_success.clone(),
            latest_error: entry.latest_error.clone(),
            last_success_at: entry.last_success_at,
            stale: entry.latest_error.is_some()
                || reset_expired
                || entry.last_success_at.is_some_and(|last| {
                    now.saturating_duration_since(last) >= self.config.stale_after
                }),
        })
    }

    #[must_use]
    pub fn next_attempt_at(&self, provider: Provider, source: Source) -> Option<Instant> {
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&AdapterKey { provider, source })
            .and_then(|entry| entry.next_attempt_at)
    }

    fn finish_attempt(
        &self,
        key: AdapterKey,
        now: Instant,
        result: Result<ProviderUsage, CollectionFailure>,
    ) {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(entry) = entries.get_mut(&key) else {
            return;
        };
        entry.in_flight = false;
        match result {
            Ok(usage)
                if usage.validate().is_ok()
                    && usage.provider == key.provider
                    && usage.source == key.source =>
            {
                entry.last_success = Some(usage);
                entry.last_success_at = Some(now);
                entry.latest_error = None;
                entry.consecutive_failures = 0;
                entry.next_attempt_at = None;
            }
            Ok(_) => {
                self.record_failure(
                    key,
                    entry,
                    now,
                    &CollectionFailure {
                        error: ContractError::new("invalid_data", "Provider returned invalid data"),
                        retry_after: None,
                    },
                );
            }
            Err(failure) => self.record_failure(key, entry, now, &failure),
        }
    }

    fn record_failure(
        &self,
        key: AdapterKey,
        entry: &mut CacheEntry,
        now: Instant,
        failure: &CollectionFailure,
    ) {
        entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
        entry.latest_error = Some(sanitize_collection_error(&failure.error));
        let exponent = entry.consecutive_failures.saturating_sub(1).min(31);
        let multiplier = 1_u32 << exponent;
        let base = self
            .config
            .initial_backoff
            .saturating_mul(multiplier)
            .min(self.config.max_backoff);
        let jittered = self.apply_jitter(base, entry.consecutive_failures, key);
        let delay = failure
            .retry_after
            .map_or(jittered, |hint| hint.max(jittered));
        entry.next_attempt_at = Some(now + delay);
    }

    fn apply_jitter(&self, base: Duration, attempt: u32, key: AdapterKey) -> Duration {
        if self.config.jitter_fraction == 0.0 || base.is_zero() {
            return base;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        let mut value = self
            .jitter_state
            .fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed)
            ^ hasher.finish()
            ^ u64::from(attempt).wrapping_mul(0xD1B5_4A32_D192_ED03);
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        let mantissa = value.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        let high = u32::try_from(mantissa >> 21).expect("the high 32 bits fit in u32");
        let low =
            u32::try_from(mantissa & ((1_u64 << 21) - 1)).expect("the low 21 bits fit in u32");
        let unit = f64::from(high) / 4_294_967_296.0 + f64::from(low) / 9_007_199_254_740_992.0;
        let delta = (unit * 2.0 - 1.0) * self.config.jitter_fraction;
        let seconds = base.as_secs_f64() * (1.0 + delta).max(0.0);
        Duration::from_secs_f64(seconds)
    }
}

fn system_utc_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .and_then(|seconds| unix_seconds_to_rfc3339(seconds).ok())
        .unwrap_or_else(|| "0000-01-01T00:00:00Z".to_owned())
}

fn sanitize_collection_error(error: &ContractError) -> ContractError {
    let (code, message) = match error.code.as_str() {
        "timeout" => ("timeout", "Provider request timed out"),
        "invalid_response" | "invalid_data" => ("invalid_data", "Provider returned invalid data"),
        "authentication_required" => (
            "authentication_required",
            "Provider authentication is required",
        ),
        "rate_limited" => ("rate_limited", "Provider rate limit reached"),
        _ => ("unavailable", "Provider could not be queried"),
    };
    ContractError::new(code, message)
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
                Err(error) => failure_usage(adapter.provider(), adapter.source(), &error),
            })
            .collect()
    }

    /// Moves the registered adapters into the shared scheduler used by the daemon.
    #[must_use]
    pub fn into_scheduler(self, config: SchedulerConfig) -> ProviderScheduler {
        let adapters = self.adapters.into_iter().map(Arc::from).collect();
        ProviderScheduler::new(adapters, config)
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
///
/// # Errors
///
/// Returns a sanitized contract error when the timestamp or provider response is invalid.
pub fn normalize_codex_response(
    response: &Value,
    observed_at: &str,
) -> Result<ProviderUsage, ContractError> {
    validate_utc_timestamp(observed_at)?;
    let result = response.get("result").unwrap_or(response);
    let limits = result
        .get("rateLimits")
        .and_then(Value::as_object)
        .ok_or_else(invalid_provider_data)?;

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
                Ok(_) | Err(_) => {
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

fn failure_usage(provider: Provider, source: Source, error: &ContractError) -> ProviderUsage {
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
        let usage = failure_usage(Provider::Codex, Source::Cli, &error);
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
            let usage = failure_usage(Provider::Codex, Source::Cli, &error);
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
        let usage = failure_usage(Provider::Codex, Source::Cli, &error);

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
