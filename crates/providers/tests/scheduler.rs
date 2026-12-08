use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use quotabar_core::contract::{
    ContractError, Provider, ProviderStatus, ProviderUsage, Source, UsagePeriod, UsageWindow,
};
use quotabar_providers::{CollectionFailure, ProviderAdapter, ProviderScheduler, SchedulerConfig};

struct FakeAdapter {
    responses: Mutex<VecDeque<Result<ProviderUsage, CollectionFailure>>>,
    calls: Arc<AtomicUsize>,
    on_collect: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl FakeAdapter {
    fn new(responses: impl IntoIterator<Item = Result<ProviderUsage, CollectionFailure>>) -> Self {
        Self {
            responses: Mutex::new(responses.into_iter().collect()),
            calls: Arc::new(AtomicUsize::new(0)),
            on_collect: None,
        }
    }

    fn blocking(
        responses: impl IntoIterator<Item = Result<ProviderUsage, CollectionFailure>>,
        on_collect: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            responses: Mutex::new(responses.into_iter().collect()),
            calls: Arc::new(AtomicUsize::new(0)),
            on_collect: Some(Arc::new(on_collect)),
        }
    }
}

impl ProviderAdapter for FakeAdapter {
    fn provider(&self) -> Provider {
        Provider::Codex
    }

    fn source(&self) -> Source {
        Source::Cli
    }

    fn collect(&self) -> Result<ProviderUsage, ContractError> {
        unreachable!("scheduler should collect with retry metadata")
    }

    fn collect_with_metadata(&self) -> Result<ProviderUsage, CollectionFailure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(on_collect) = &self.on_collect {
            on_collect();
        }
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .expect("test response")
    }
}

fn usage(used: f64) -> ProviderUsage {
    ProviderUsage {
        provider: Provider::Codex,
        source: Source::Cli,
        status: ProviderStatus::Available,
        plan: None,
        account: None,
        windows: vec![UsageWindow {
            id: "primary".to_owned(),
            label: "primary".to_owned(),
            period: UsagePeriod::Session,
            duration_seconds: Some(18_000),
            used_percent: Some(used),
            remaining_percent: Some(100.0 - used),
            resets_at: None,
            model: None,
            shared_quota_id: None,
        }],
        updated_at: Some("2026-12-08T12:00:00Z".to_owned()),
        error: None,
    }
}

fn failure(code: &str, retry_after: Option<Duration>) -> CollectionFailure {
    CollectionFailure {
        error: ContractError::new(code, "sanitized provider failure"),
        retry_after,
    }
}

fn test_config() -> SchedulerConfig {
    SchedulerConfig {
        refresh_interval: Duration::from_mins(5),
        stale_after: Duration::from_mins(10),
        initial_backoff: Duration::from_secs(10),
        max_backoff: Duration::from_secs(80),
        jitter_fraction: 0.0,
    }
}

#[test]
fn defaults_to_five_minutes_and_keeps_last_success_separate_from_latest_failure() {
    let now = Instant::now();
    let adapter = Arc::new(FakeAdapter::new([
        Ok(usage(32.0)),
        Err(failure("unavailable", None)),
        Ok(usage(34.0)),
    ]));
    let calls = adapter.calls.clone();
    let scheduler = ProviderScheduler::new(
        vec![adapter.clone()],
        SchedulerConfig {
            jitter_fraction: 0.0,
            ..SchedulerConfig::default()
        },
    );

    assert_eq!(
        SchedulerConfig::default().refresh_interval,
        Duration::from_mins(5)
    );
    scheduler.refresh_due(now);
    scheduler.refresh_due(now + Duration::from_mins(5));

    let cached = scheduler.snapshot(Provider::Codex, Source::Cli, now + Duration::from_mins(5));
    let cached = cached.expect("cache entry");
    assert_eq!(
        cached.last_success.unwrap().windows[0].used_percent,
        Some(32.0)
    );
    assert_eq!(cached.latest_error.unwrap().code, "unavailable");
    assert!(cached.stale);
    scheduler.refresh_due(now + Duration::from_secs(310));
    let recovered = scheduler
        .snapshot(Provider::Codex, Source::Cli, now + Duration::from_secs(310))
        .unwrap();
    assert_eq!(
        recovered.last_success.unwrap().windows[0].used_percent,
        Some(34.0)
    );
    assert_eq!(recovered.latest_error, None);
    assert!(!recovered.stale);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

#[test]
fn updated_refresh_interval_changes_when_periodic_collection_becomes_due() {
    let now = Instant::now();
    let adapter = Arc::new(FakeAdapter::new([Ok(usage(32.0)), Ok(usage(35.0))]));
    let calls = adapter.calls.clone();
    let scheduler = ProviderScheduler::new(vec![adapter], test_config());

    scheduler.refresh_due(now);
    scheduler.set_refresh_interval(Duration::from_mins(1));
    scheduler.refresh_due(now + Duration::from_secs(59));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    scheduler.refresh_due(now + Duration::from_mins(1));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn manual_refresh_bypasses_interval_but_respects_a_scheduled_retry() {
    let now = Instant::now();
    let adapter = Arc::new(FakeAdapter::new([
        Ok(usage(32.0)),
        Ok(usage(33.0)),
        Err(failure("rate_limited", Some(Duration::from_secs(45)))),
        Ok(usage(34.0)),
    ]));
    let calls = adapter.calls.clone();
    let scheduler = ProviderScheduler::new(vec![adapter], test_config());

    scheduler.refresh_due_at(now, "2026-12-08T12:00:00Z");
    scheduler.refresh_now_at(now + Duration::from_secs(1), "2026-12-08T12:00:01Z");
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    scheduler.refresh_now_at(now + Duration::from_secs(2), "2026-12-08T12:00:02Z");
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    scheduler.refresh_now_at(now + Duration::from_secs(3), "2026-12-08T12:00:03Z");
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    scheduler.refresh_now_at(now + Duration::from_secs(47), "2026-12-08T12:00:47Z");
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    let snapshot = scheduler
        .snapshot_at(
            Provider::Codex,
            Source::Cli,
            now + Duration::from_secs(47),
            "2026-12-08T12:00:47Z",
        )
        .unwrap();
    assert_eq!(
        snapshot.last_success.unwrap().windows[0].used_percent,
        Some(34.0)
    );
}

#[test]
fn failures_back_off_with_jitter_and_rate_limit_hint_sets_a_minimum_retry_delay() {
    let now = Instant::now();
    let adapter = Arc::new(FakeAdapter::new([
        Err(failure("rate_limited", Some(Duration::from_secs(45)))),
        Err(failure("unavailable", None)),
    ]));
    let calls = adapter.calls.clone();
    let mut config = test_config();
    config.initial_backoff = Duration::from_secs(10);
    config.jitter_fraction = 0.25;
    let scheduler = ProviderScheduler::new(vec![adapter.clone()], config);

    scheduler.refresh_due(now);
    scheduler.refresh_due(now + Duration::from_secs(44));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    scheduler.refresh_due(now + Duration::from_secs(45));
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    let next = scheduler
        .next_attempt_at(Provider::Codex, Source::Cli)
        .unwrap();
    assert!(next >= now + Duration::from_mins(1));
    assert!(next <= now + Duration::from_secs(70));
}

#[test]
fn stale_data_is_marked_and_expired_reset_does_not_mutate_cached_quota() {
    let now = Instant::now();
    let mut old = usage(80.0);
    old.windows[0].resets_at = Some("2026-12-08T12:05:00Z".to_owned());
    let adapter = Arc::new(FakeAdapter::new([
        Ok(old),
        Err(failure("unavailable", None)),
    ]));
    let calls = adapter.calls.clone();
    let mut config = test_config();
    config.refresh_interval = Duration::from_mins(30);
    let scheduler = ProviderScheduler::new(vec![adapter.clone()], config);

    scheduler.refresh_due_at(now, "2026-12-08T12:00:00Z");
    scheduler.refresh_due_at(now + Duration::from_mins(5), "2026-12-08T12:06:00Z");
    let stale = scheduler.snapshot_at(
        Provider::Codex,
        Source::Cli,
        now + Duration::from_mins(5),
        "2026-12-08T12:06:00Z",
    );
    let stale = stale.expect("stale cache entry");

    assert!(stale.stale);
    let cached = stale.last_success.unwrap();
    assert_eq!(cached.windows[0].used_percent, Some(80.0));
    assert_eq!(
        cached.windows[0].resets_at.as_deref(),
        Some("2026-12-08T12:05:00Z")
    );
    assert_eq!(stale.latest_error.unwrap().code, "unavailable");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn concurrent_ticks_never_overlap_a_source_collection() {
    let now = Instant::now();
    let (started_tx, started_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let finish_rx = Arc::new(Mutex::new(finish_rx));
    let adapter = Arc::new(FakeAdapter::blocking([Ok(usage(20.0))], move || {
        started_tx.send(()).unwrap();
        finish_rx.lock().unwrap().recv().unwrap();
    }));
    let calls = adapter.calls.clone();
    let scheduler = Arc::new(ProviderScheduler::new(vec![adapter.clone()], test_config()));
    let worker_scheduler = scheduler.clone();
    let worker = thread::spawn(move || worker_scheduler.refresh_due(now));

    started_rx.recv().unwrap();
    scheduler.refresh_due(now + Duration::from_secs(1));
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    finish_tx.send(()).unwrap();
    worker.join().unwrap();
}
