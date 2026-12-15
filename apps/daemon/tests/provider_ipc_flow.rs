#![cfg(unix)]

use std::{
    collections::VecDeque,
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use quotabar_core::contract::{
    ContractError, IPC_VERSION, IpcRequest, Provider, ProviderStatus, ProviderUsage, Source,
    UsagePeriod, UsageWindow,
};
use quotabar_daemon::{DaemonServer, DaemonState, ipc_request};
use quotabar_providers::{CollectionFailure, ProviderAdapter, ProviderScheduler, SchedulerConfig};
use serde_json::{Value, json};

type CollectionGate = Arc<(Mutex<bool>, Condvar)>;

struct ScriptedAdapter {
    provider: Provider,
    responses: Mutex<VecDeque<Result<ProviderUsage, CollectionFailure>>>,
    calls: Arc<AtomicUsize>,
    gate: Option<CollectionGate>,
}

impl ScriptedAdapter {
    fn new(
        provider: Provider,
        responses: impl IntoIterator<Item = Result<ProviderUsage, CollectionFailure>>,
    ) -> (Self, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        (
            Self {
                provider,
                responses: Mutex::new(responses.into_iter().collect()),
                calls: Arc::clone(&calls),
                gate: None,
            },
            calls,
        )
    }

    fn blocking_first(
        provider: Provider,
        responses: impl IntoIterator<Item = Result<ProviderUsage, CollectionFailure>>,
    ) -> (Self, Arc<AtomicUsize>, CollectionGate) {
        let calls = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        (
            Self {
                provider,
                responses: Mutex::new(responses.into_iter().collect()),
                calls: Arc::clone(&calls),
                gate: Some(Arc::clone(&gate)),
            },
            calls,
            gate,
        )
    }
}

impl ProviderAdapter for ScriptedAdapter {
    fn provider(&self) -> Provider {
        self.provider
    }

    fn source(&self) -> Source {
        Source::Cli
    }

    fn collect(&self) -> Result<ProviderUsage, ContractError> {
        unreachable!("the scheduler invokes collect_with_metadata")
    }

    fn collect_with_metadata(&self) -> Result<ProviderUsage, CollectionFailure> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        if call == 0
            && let Some(gate) = &self.gate
        {
            let (released, changed) = &**gate;
            let mut released = released.lock().unwrap();
            while !*released {
                released = changed.wait(released).unwrap();
            }
        }
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(failure()))
    }
}

fn usage(provider: Provider, windows: Vec<UsageWindow>) -> ProviderUsage {
    ProviderUsage {
        provider,
        source: Source::Cli,
        status: ProviderStatus::Available,
        plan: None,
        account: None,
        windows,
        updated_at: Some("2026-12-08T12:00:00Z".to_owned()),
        error: None,
    }
}

fn session_window(used_percent: Option<f64>, resets_at: Option<&str>) -> UsageWindow {
    UsageWindow {
        id: "primary".to_owned(),
        label: "Primary".to_owned(),
        period: UsagePeriod::Session,
        duration_seconds: Some(18_000),
        used_percent,
        remaining_percent: used_percent.map(|used| 100.0 - used),
        resets_at: resets_at.map(str::to_owned),
        model: None,
        shared_quota_id: None,
    }
}

fn failure() -> CollectionFailure {
    CollectionFailure {
        error: ContractError::new("unavailable", "sanitized fixture failure"),
        retry_after: Some(Duration::from_secs(30)),
    }
}

fn runtime_dir() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "quotabar-provider-flow-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

fn request(id: &str, method: &str) -> IpcRequest {
    IpcRequest {
        version: IPC_VERSION,
        id: id.to_owned(),
        method: method.to_owned(),
        params: json!({}),
    }
}

fn snapshot(socket_path: &std::path::Path, id: &str) -> Value {
    ipc_request(socket_path, &request(id, "get_snapshot"))
        .unwrap()
        .result
        .unwrap()
}

fn provider<'a>(snapshot: &'a Value, name: &str) -> &'a Value {
    snapshot["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["provider"] == name)
        .unwrap_or_else(|| panic!("provider {name} missing from IPC snapshot"))
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while !condition() {
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for daemon collection"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn provider_fixtures_flow_through_scheduler_cache_daemon_and_ipc_without_duplicate_collection() {
    let initial = session_window(Some(30.0), Some("2099-01-01T00:00:00Z"));
    let updated = session_window(Some(45.0), Some("2099-01-01T00:00:00Z"));
    let missing_usage = session_window(None, None);
    let (codex, codex_calls, codex_gate) = ScriptedAdapter::blocking_first(
        Provider::Codex,
        [
            Ok(usage(Provider::Codex, vec![initial])),
            Ok(usage(Provider::Codex, vec![updated])),
            Err(failure()),
        ],
    );
    let (claude, claude_calls) =
        ScriptedAdapter::new(Provider::Claude, [Err(failure()), Err(failure())]);
    let (gemini, gemini_calls) = ScriptedAdapter::new(
        Provider::Gemini,
        [
            Ok(usage(Provider::Gemini, vec![missing_usage.clone()])),
            Ok(usage(Provider::Gemini, vec![missing_usage])),
        ],
    );
    let scheduler = ProviderScheduler::new(
        vec![Arc::new(codex), Arc::new(claude), Arc::new(gemini)],
        SchedulerConfig {
            jitter_fraction: 0.0,
            ..SchedulerConfig::default()
        },
    );
    let state = Arc::new(DaemonState::new_in_memory(Arc::new(scheduler)));
    let runtime = runtime_dir();
    let server = DaemonServer::start(&runtime, &state).unwrap();
    let socket_path = server.socket_path().to_path_buf();

    wait_until(|| {
        codex_calls.load(Ordering::SeqCst) == 1
            && claude_calls.load(Ordering::SeqCst) == 1
            && gemini_calls.load(Ordering::SeqCst) == 1
    });

    // Let the daemon's one-second request throttle elapse while the initial
    // collection remains blocked. The accepted manual refresh then reaches the
    // scheduler's in-flight guard and must not invoke any adapter again.
    thread::sleep(Duration::from_secs(1));
    for index in 0..4 {
        let response = ipc_request(
            &socket_path,
            &request(&format!("refresh-in-flight-{index}"), "refresh"),
        )
        .unwrap();
        assert_eq!(response.result.unwrap()["accepted"], true);
    }
    thread::sleep(Duration::from_millis(50));
    assert_eq!(codex_calls.load(Ordering::SeqCst), 1);
    assert_eq!(claude_calls.load(Ordering::SeqCst), 1);
    assert_eq!(gemini_calls.load(Ordering::SeqCst), 1);

    let (released, changed) = &*codex_gate;
    *released.lock().unwrap() = true;
    changed.notify_all();

    wait_until(|| {
        let data = snapshot(&socket_path, "initial-snapshot");
        data["providers"].as_array().is_some_and(|providers| {
            providers.len() == 3
                && providers
                    .iter()
                    .any(|entry| entry["provider"] == "codex" && entry["status"] == "available")
        })
    });

    let first = snapshot(&socket_path, "snapshot-initial");
    assert_eq!(provider(&first, "codex")["windows"][0]["usedPercent"], 30.0);
    assert_eq!(
        provider(&first, "codex")["windows"][0]["resetsAt"],
        "2099-01-01T00:00:00Z"
    );
    assert_eq!(provider(&first, "claude")["status"], "error");
    assert_eq!(
        provider(&first, "gemini")["windows"][0]["usedPercent"],
        Value::Null
    );
    assert_eq!(
        provider(&first, "gemini")["windows"][0]["remainingPercent"],
        Value::Null
    );

    assert_update_then_failure(&socket_path, &codex_calls, &claude_calls, &gemini_calls);

    drop(server);
    fs::remove_dir_all(runtime).unwrap();
}

fn assert_update_then_failure(
    socket_path: &std::path::Path,
    codex_calls: &AtomicUsize,
    claude_calls: &AtomicUsize,
    gemini_calls: &AtomicUsize,
) {
    // The daemon's cache and collection run independently of any UI client.
    // Wait for the daemon's per-second refresh request throttle before asking
    // for the next collection.
    thread::sleep(Duration::from_secs(1));
    let refresh = ipc_request(socket_path, &request("refresh-after-cache", "refresh")).unwrap();
    assert_eq!(refresh.result.unwrap()["accepted"], true);
    wait_until(|| {
        let data = snapshot(socket_path, "snapshot-after-update");
        provider(&data, "codex")["windows"][0]["usedPercent"] == 45.0
    });
    let updated_snapshot = snapshot(socket_path, "snapshot-updated");
    assert_eq!(provider(&updated_snapshot, "codex")["status"], "available");

    thread::sleep(Duration::from_secs(1));
    let refresh = ipc_request(socket_path, &request("refresh-after-update", "refresh")).unwrap();
    assert_eq!(refresh.result.unwrap()["accepted"], true);
    wait_until(|| {
        let data = snapshot(socket_path, "snapshot-after-failure");
        provider(&data, "codex")["status"] == "error"
    });
    let failed_snapshot = snapshot(socket_path, "snapshot-after-failure");
    assert_eq!(provider(&failed_snapshot, "codex")["status"], "error");
    assert_eq!(
        provider(&failed_snapshot, "codex")["windows"][0]["usedPercent"],
        45.0
    );
    assert_eq!(failed_snapshot["stale"], true);
    assert_eq!(provider(&failed_snapshot, "claude")["status"], "error");
    assert_eq!(
        provider(&failed_snapshot, "gemini")["windows"][0]["usedPercent"],
        Value::Null
    );
    assert_eq!(codex_calls.load(Ordering::SeqCst), 3);
    assert_eq!(claude_calls.load(Ordering::SeqCst), 1);
    assert_eq!(gemini_calls.load(Ordering::SeqCst), 3);
}
