//! Local Unix-socket daemon and IPC client for `QuotaBar`.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use quotabar_core::contract::{
    ContractError, IPC_VERSION, IpcRequest, IpcResponse, MAX_MESSAGE_BYTES, Provider,
    ProviderModelSetting, ProviderStatus, ProviderUsage, ProviderWindowSetting,
    REQUEST_TIMEOUT_MILLIS, RefreshResult, Settings, SnapshotResult, Source,
};
use quotabar_providers::{ProviderScheduler, SchedulerConfig};
use serde_json::Value;

const SOCKET_NAME: &str = "daemon.sock";
const REFRESH_TICK: Duration = Duration::from_mins(1);

/// Shared cache and settings used by IPC requests and background refreshes.
pub struct DaemonState {
    scheduler: Arc<ProviderScheduler>,
    settings: Mutex<Settings>,
    settings_path: Option<PathBuf>,
    refresh_started: Mutex<Option<Instant>>,
}

impl DaemonState {
    #[must_use]
    pub fn new(scheduler: Arc<ProviderScheduler>) -> Self {
        let settings_path = default_settings_path();
        Self::with_settings_path(scheduler, settings_path)
    }

    /// Creates a daemon state that persists settings at a caller supplied path.
    #[must_use]
    pub fn new_with_settings_path(scheduler: Arc<ProviderScheduler>, path: PathBuf) -> Self {
        Self::with_settings_path(scheduler, Some(path))
    }

    /// Creates an in-memory state, primarily for isolated tests.
    #[must_use]
    pub fn new_in_memory(scheduler: Arc<ProviderScheduler>) -> Self {
        Self::with_settings_path(scheduler, None)
    }

    fn with_settings_path(
        scheduler: Arc<ProviderScheduler>,
        settings_path: Option<PathBuf>,
    ) -> Self {
        let settings = settings_path
            .as_deref()
            .and_then(|path| load_settings(path).ok())
            .unwrap_or_default();
        scheduler.set_refresh_interval(Duration::from_secs(settings.refresh_interval_seconds));
        Self {
            scheduler,
            settings: Mutex::new(settings),
            settings_path,
            refresh_started: Mutex::new(None),
        }
    }

    fn request_refresh(self: &Arc<Self>, manual: bool) {
        let mut started = self
            .refresh_started
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if started.is_some_and(|last| last.elapsed() < Duration::from_secs(1)) {
            return;
        }
        *started = Some(Instant::now());
        let scheduler = Arc::clone(&self.scheduler);
        let _ = thread::Builder::new()
            .name("quotabar-refresh".into())
            .spawn(move || {
                if manual {
                    scheduler.refresh_now();
                } else {
                    scheduler.refresh_due(Instant::now());
                }
            });
    }

    fn snapshot(&self) -> SnapshotResult {
        let now = Instant::now();
        let providers = [
            quotabar_core::contract::Provider::Codex,
            quotabar_core::contract::Provider::Claude,
            quotabar_core::contract::Provider::Gemini,
        ]
        .into_iter()
        .filter_map(|provider| {
            self.scheduler
                .snapshot(provider, quotabar_core::contract::Source::Cli, now)
                .and_then(|snapshot| {
                    let stale = snapshot.stale;
                    match snapshot.last_success {
                        Some(mut usage) => {
                            if let Some(error) = snapshot.latest_error {
                                usage.status = ProviderStatus::Error;
                                usage.error = Some(error);
                            }
                            Some((usage, stale))
                        }
                        None => snapshot.latest_error.map(|error| {
                            (
                                ProviderUsage {
                                    provider,
                                    source: Source::Cli,
                                    status: ProviderStatus::Error,
                                    plan: None,
                                    account: None,
                                    windows: Vec::new(),
                                    updated_at: None,
                                    error: Some(error),
                                },
                                true,
                            )
                        }),
                    }
                })
        })
        .collect::<Vec<_>>();
        SnapshotResult {
            updated_at: providers
                .iter()
                .filter_map(|(usage, _)| usage.updated_at.as_deref())
                .max()
                .map(str::to_owned),
            stale: Some(providers.iter().any(|(_, stale)| *stale)),
            providers: providers.into_iter().map(|(usage, _)| usage).collect(),
        }
    }

    fn dispatch(self: &Arc<Self>, request: &IpcRequest) -> IpcResponse {
        let id = request.id.clone();
        if let Err(error) = request.validate() {
            return error_response(id, error);
        }
        let result = match request.method.as_str() {
            "get_snapshot" => serde_json::to_value(self.snapshot()),
            "refresh" => {
                self.request_refresh(true);
                serde_json::to_value(RefreshResult { accepted: true })
            }
            "get_settings" => serde_json::to_value(
                self.settings
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
            ),
            "update_settings" => {
                let mut settings = self
                    .settings
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match apply_settings_patch(
                    &settings,
                    &request.params,
                    self.settings_path.as_deref(),
                ) {
                    Ok(updated) => {
                        self.scheduler.set_refresh_interval(Duration::from_secs(
                            updated.refresh_interval_seconds,
                        ));
                        *settings = updated;
                        serde_json::to_value(settings.clone())
                    }
                    Err(error) => return error_response(id, error),
                }
            }
            _ => unreachable!("validated IPC method"),
        };
        match result {
            Ok(result) => IpcResponse {
                version: IPC_VERSION,
                id,
                result: Some(result),
                error: None,
            },
            Err(_) => error_response(
                id,
                ContractError::new("internal", "Daemon could not create a response"),
            ),
        }
    }
}

fn default_settings_path() -> Option<PathBuf> {
    if let Some(config_home) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(config_home).join("quotabar/settings.json"));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/quotabar/settings.json"))
}

fn load_settings(path: &Path) -> std::io::Result<Settings> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Settings::default());
        }
        Err(error) => return Err(error),
    };
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Settings path has no parent",
        )
    })?;
    let parent_metadata = fs::metadata(parent)?;
    let owner_metadata = parent
        .parent()
        .map(fs::metadata)
        .transpose()?
        .unwrap_or_else(|| parent_metadata.clone());
    if !metadata.file_type().is_file()
        || metadata.mode() & 0o077 != 0
        || parent_metadata.mode() & 0o077 != 0
        || metadata.uid() != parent_metadata.uid()
        || parent_metadata.uid() != owner_metadata.uid()
        || metadata.len() > 65_536
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Settings file permissions or size are invalid",
        ));
    }
    let bytes = fs::read(path)?;
    let settings: Settings = serde_json::from_slice(&bytes).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "Settings file is invalid")
    })?;
    settings.validate().map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "Settings file is invalid")
    })?;
    Ok(settings)
}

fn persist_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Settings path has no parent",
        )
    })?;
    match fs::symlink_metadata(parent) {
        Ok(_) => {
            let metadata = fs::symlink_metadata(parent)?;
            let owner_metadata = parent
                .parent()
                .map(fs::metadata)
                .transpose()?
                .unwrap_or_else(|| metadata.clone());
            if !metadata.file_type().is_dir()
                || metadata.mode() & 0o077 != 0
                || metadata.uid() != owner_metadata.uid()
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Settings directory is not private",
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(parent)?;
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
        }
        Err(error) => return Err(error),
    }
    let parent_metadata = fs::metadata(parent)?;
    if parent_metadata.mode() & 0o077 != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Settings directory is not private",
        ));
    }
    let temp_path = parent.join(format!("settings-{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(settings)
        .map_err(|_| std::io::Error::other("Settings could not be serialized"))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp_path)?;
    let write_result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&temp_path, path)?;
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}

fn apply_settings_patch(
    current: &Settings,
    patch: &Value,
    settings_path: Option<&Path>,
) -> Result<Settings, ContractError> {
    let mut updated = current.clone();
    if let Some(value) = patch.get("compact").and_then(Value::as_bool) {
        updated.compact = value;
    }
    if let Some(value) = patch.get("showRemaining").and_then(Value::as_bool) {
        updated.show_remaining = value;
    }
    if let Some(value) = patch.get("refreshIntervalSeconds").and_then(Value::as_u64) {
        updated.refresh_interval_seconds = value;
    }
    if let Some(value) = patch.get("providerOrder") {
        updated.provider_order = serde_json::from_value(value.clone()).map_err(|_| {
            ContractError::new(
                "invalid_request",
                "Settings patch contains an invalid value",
            )
        })?;
    }
    if let Some(value) = patch.get("visibleProviders") {
        let providers: Vec<Provider> = serde_json::from_value(value.clone()).map_err(|_| {
            ContractError::new(
                "invalid_request",
                "Settings patch contains an invalid value",
            )
        })?;
        updated.visible_providers =
            providers
                .into_iter()
                .fold(Vec::new(), |mut unique, provider| {
                    if !unique.contains(&provider) {
                        unique.push(provider);
                    }
                    unique
                });
    }
    if let Some(value) = patch.get("visibleWindows") {
        let changed =
            serde_json::from_value::<Vec<ProviderWindowSetting>>(value.clone()).map_err(|_| {
                ContractError::new(
                    "invalid_request",
                    "Settings patch contains an invalid value",
                )
            })?;
        for setting in changed {
            updated.visible_windows.retain(|existing| {
                existing.provider != setting.provider || existing.window_id != setting.window_id
            });
            updated.visible_windows.push(setting);
        }
    }
    if let Some(value) = patch.get("selectedModels") {
        updated.selected_models =
            serde_json::from_value::<Vec<ProviderModelSetting>>(value.clone()).map_err(|_| {
                ContractError::new(
                    "invalid_request",
                    "Settings patch contains an invalid value",
                )
            })?;
    }
    updated.validate()?;
    if let Some(path) = settings_path {
        persist_settings(path, &updated)
            .map_err(|_| ContractError::new("internal", "Settings could not be saved"))?;
    }
    Ok(updated)
}

/// Owns the private socket, singleton lock, and background server threads.
pub struct DaemonServer {
    socket_path: PathBuf,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl DaemonServer {
    /// Starts the local daemon and reserves its per-user socket.
    ///
    /// # Errors
    ///
    /// Returns an error when the runtime directory is invalid, another daemon
    /// owns the socket, or the socket/server threads cannot be created.
    pub fn start(runtime_dir: &Path, state: &Arc<DaemonState>) -> std::io::Result<Self> {
        validate_runtime_dir(runtime_dir)?;
        let app_dir = runtime_dir.join("quotabar");
        match fs::create_dir(&app_dir) {
            Ok(()) => fs::set_permissions(&app_dir, fs::Permissions::from_mode(0o700))?,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                validate_private_directory(&app_dir)?;
            }
            Err(error) => return Err(error),
        }
        validate_private_directory(&app_dir)?;

        let socket_path = app_dir.join(SOCKET_NAME);
        remove_abandoned_socket(&socket_path)?;
        let listener = UnixListener::bind(&socket_path)?;
        fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;

        let stop = Arc::new(AtomicBool::new(false));
        let server_stop = Arc::clone(&stop);
        let server_state = Arc::clone(state);
        let server_thread =
            thread::Builder::new()
                .name("quotabar-ipc".into())
                .spawn(move || {
                    while !server_stop.load(Ordering::Relaxed) {
                        match listener.accept() {
                            Ok((stream, _)) => {
                                let _ = stream.set_read_timeout(Some(Duration::from_millis(
                                    REQUEST_TIMEOUT_MILLIS,
                                )));
                                let _ = stream.set_write_timeout(Some(Duration::from_millis(
                                    REQUEST_TIMEOUT_MILLIS,
                                )));
                                handle_connection(stream, &server_state);
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(10));
                            }
                            Err(_) => thread::sleep(Duration::from_millis(50)),
                        }
                    }
                })?;
        let refresh_stop = Arc::clone(&stop);
        let refresh_state = Arc::clone(state);
        let refresh_thread = thread::Builder::new()
            .name("quotabar-scheduler".into())
            .spawn(move || {
                refresh_state.request_refresh(false);
                while !refresh_stop.load(Ordering::Relaxed) {
                    thread::park_timeout(REFRESH_TICK);
                    if !refresh_stop.load(Ordering::Relaxed) {
                        refresh_state.request_refresh(false);
                    }
                }
            })?;

        Ok(Self {
            socket_path,
            stop,
            threads: vec![server_thread, refresh_thread],
        })
    }

    #[must_use]
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }
}

impl Drop for DaemonServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = UnixStream::connect(&self.socket_path);
        for handle in &self.threads {
            handle.thread().unpark();
        }
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
        let _ = fs::remove_file(&self.socket_path);
    }
}

/// Sends one validated IPC request and returns its matching response.
///
/// # Errors
///
/// Returns an error on connection, I/O, framing, JSON, version, or response-id
/// validation failures.
pub fn ipc_request(socket_path: &Path, request: &IpcRequest) -> std::io::Result<IpcResponse> {
    let mut stream = UnixStream::connect(socket_path)?;
    stream.set_read_timeout(Some(Duration::from_millis(REQUEST_TIMEOUT_MILLIS)))?;
    stream.set_write_timeout(Some(Duration::from_millis(REQUEST_TIMEOUT_MILLIS)))?;
    serde_json::to_writer(&mut stream, &request).map_err(std::io::Error::other)?;
    stream.write_all(b"\n")?;
    let reader = BufReader::new(stream);
    let mut line = Vec::new();
    reader
        .take((MAX_MESSAGE_BYTES + 1) as u64)
        .read_until(b'\n', &mut line)?;
    if line.len() > MAX_MESSAGE_BYTES || line.last() != Some(&b'\n') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid IPC response frame",
        ));
    }
    let response: IpcResponse =
        serde_json::from_slice(&line[..line.len() - 1]).map_err(std::io::Error::other)?;
    response.validate().map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid IPC response")
    })?;
    if response.id != request.id {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "IPC response id did not match",
        ));
    }
    Ok(response)
}

fn handle_connection(stream: UnixStream, state: &Arc<DaemonState>) {
    let mut reader = BufReader::new(stream);
    loop {
        let mut frame = Vec::new();
        match reader
            .by_ref()
            .take((MAX_MESSAGE_BYTES + 2) as u64)
            .read_until(b'\n', &mut frame)
        {
            Ok(0) => return,
            Ok(size)
                if (2..=MAX_MESSAGE_BYTES + 1).contains(&size) && frame.last() == Some(&b'\n') => {}
            _ => return,
        }
        if frame.last() == Some(&b'\n') {
            frame.pop();
        }
        if frame.last() == Some(&b'\r') {
            frame.pop();
        }
        let request: IpcRequest = match serde_json::from_slice(&frame) {
            Ok(request) => request,
            Err(_) => return,
        };
        let response = state.dispatch(&request);
        let Ok(mut encoded) = serde_json::to_vec(&response) else {
            return;
        };
        encoded.push(b'\n');
        let stream = reader.get_mut();
        if stream.write_all(&encoded).is_err() {
            return;
        }
    }
}

fn validate_runtime_dir(path: &Path) -> std::io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    let current_uid = fs::metadata("/proc/self")?.uid();
    if !metadata.file_type().is_dir()
        || metadata.uid() != current_uid
        || metadata.mode() & 0o077 != 0
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Runtime directory is not private and owned by the current user",
        ));
    }
    Ok(())
}

fn remove_abandoned_socket(path: &Path) -> std::io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let current_uid = fs::metadata("/proc/self")?.uid();
    if !metadata.file_type().is_socket()
        || metadata.uid() != current_uid
        || metadata.mode() & 0o777 != 0o600
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Existing daemon socket is not a private QuotaBar socket",
        ));
    }
    match UnixStream::connect(path) {
        Ok(_) => Err(std::io::Error::new(
            std::io::ErrorKind::AddrInUse,
            "QuotaBar daemon is already running",
        )),
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
            fs::remove_file(path)
        }
        Err(error) => Err(error),
    }
}

fn validate_private_directory(path: &Path) -> std::io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    let current_uid = fs::metadata("/proc/self")?.uid();
    if !metadata.file_type().is_dir()
        || metadata.uid() != current_uid
        || metadata.mode() & 0o777 != 0o700
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "QuotaBar runtime directory must be owned by the current user with mode 0700",
        ));
    }
    Ok(())
}

fn error_response(id: String, error: ContractError) -> IpcResponse {
    IpcResponse {
        version: IPC_VERSION,
        id,
        result: None,
        error: Some(error),
    }
}

/// Default scheduler for the daemon's configured provider adapters.
#[must_use]
pub fn default_scheduler() -> Arc<ProviderScheduler> {
    Arc::new(
        quotabar_providers::AdapterRegistry::default().into_scheduler(SchedulerConfig::default()),
    )
}
