#![cfg(unix)]

use std::{
    fs,
    io::{BufRead, Write},
    os::unix::fs::PermissionsExt,
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use quotabar_core::contract::{IPC_VERSION, IpcRequest};
use quotabar_daemon::{DaemonServer, DaemonState, ipc_request};
use quotabar_providers::{ProviderScheduler, SchedulerConfig};
use serde_json::json;

fn runtime_dir(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("quotabar-{label}-{}-{nonce}", std::process::id()));
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

fn make_state() -> Arc<DaemonState> {
    Arc::new(DaemonState::new_in_memory(Arc::new(
        ProviderScheduler::new(Vec::new(), SchedulerConfig::default()),
    )))
}

fn make_persistent_state(settings_path: PathBuf) -> Arc<DaemonState> {
    Arc::new(DaemonState::new_with_settings_path(
        Arc::new(ProviderScheduler::new(
            Vec::new(),
            SchedulerConfig::default(),
        )),
        settings_path,
    ))
}

fn request(id: &str, method: &str) -> IpcRequest {
    IpcRequest {
        version: IPC_VERSION,
        id: id.to_owned(),
        method: method.to_owned(),
        params: json!({}),
    }
}

#[test]
fn creates_private_runtime_directory_and_socket() {
    let runtime = runtime_dir("permissions");
    let state = make_state();
    let server = DaemonServer::start(&runtime, &state).unwrap_or_else(|error| panic!("{error:?}"));
    let app_dir = runtime.join("quotabar");

    assert_eq!(
        fs::metadata(&app_dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(server.socket_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    drop(server);
    assert!(!app_dir.join("daemon.sock").exists());
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn runtime_directory_must_exist_be_private_and_owned_by_current_user() {
    let missing = std::env::temp_dir().join("quotabar-runtime-must-not-exist");
    let state = make_state();
    assert!(DaemonServer::start(&missing, &state).is_err());

    let insecure = runtime_dir("insecure");
    fs::set_permissions(&insecure, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(DaemonServer::start(&insecure, &state).is_err());
    fs::remove_dir_all(insecure).unwrap();
}

#[test]
fn serves_snapshot_refresh_and_rejects_invalid_requests_without_raw_details() {
    let runtime = runtime_dir("requests");
    let state = make_state();
    let server = DaemonServer::start(&runtime, &state).unwrap();
    let snapshot =
        ipc_request(server.socket_path(), &request("snapshot-1", "get_snapshot")).unwrap();
    assert_eq!(snapshot.id, "snapshot-1");
    assert_eq!(snapshot.result.unwrap()["providers"], json!([]));

    let refresh = ipc_request(server.socket_path(), &request("refresh-1", "refresh")).unwrap();
    assert_eq!(refresh.result.unwrap()["accepted"], true);

    let settings =
        ipc_request(server.socket_path(), &request("settings-1", "get_settings")).unwrap();
    assert_eq!(settings.result.unwrap()["refreshIntervalSeconds"], 300);
    let patch = IpcRequest {
        version: IPC_VERSION,
        id: "settings-2".into(),
        method: "update_settings".into(),
        params: json!({"compact": true, "visibleProviders": ["codex", "codex"]}),
    };
    let updated = ipc_request(server.socket_path(), &patch).unwrap();
    assert_eq!(updated.result.unwrap()["compact"], true);
    let settings =
        ipc_request(server.socket_path(), &request("settings-3", "get_settings")).unwrap();
    assert_eq!(
        settings.result.unwrap()["visibleProviders"],
        json!(["codex"])
    );

    let invalid = IpcRequest {
        version: IPC_VERSION,
        id: "invalid-1".into(),
        method: "get_snapshot".into(),
        params: json!({"token": "must-not-appear"}),
    };
    let response = ipc_request(server.socket_path(), &invalid).unwrap();
    let error = response.error.unwrap();
    assert_eq!(error.code, "invalid_request");
    assert!(!error.message.contains("must-not-appear"));

    drop(server);
    assert!(
        ipc_request(
            &runtime.join("quotabar/daemon.sock"),
            &request("offline", "get_snapshot")
        )
        .is_err()
    );
    let restarted_state = make_state();
    let restarted = DaemonServer::start(&runtime, &restarted_state).unwrap();
    let reconnected =
        ipc_request(restarted.socket_path(), &request("online", "get_snapshot")).unwrap();
    assert_eq!(reconnected.id, "online");
    drop(restarted);
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn settings_are_validated_persisted_and_reloaded_after_daemon_restart() {
    let runtime = runtime_dir("settings-persistence");
    let settings_path = runtime.join("config/settings.json");
    let state = make_persistent_state(settings_path.clone());
    let server = DaemonServer::start(&runtime, &state).unwrap();

    let patch = IpcRequest {
        version: IPC_VERSION,
        id: "settings-write".into(),
        method: "update_settings".into(),
        params: json!({
            "providerOrder": ["gemini", "codex", "claude"],
            "visibleProviders": ["gemini", "codex"],
            "visibleWindows": [{"provider": "codex", "windowId": "weekly", "visible": false}],
            "selectedModels": [{"provider": "codex", "model": "gpt-5-codex"}],
            "compact": true,
            "showRemaining": true,
            "refreshIntervalSeconds": 900
        }),
    };
    let updated = ipc_request(server.socket_path(), &patch).unwrap();
    let expected = updated.result.unwrap();
    assert_eq!(
        expected["providerOrder"],
        json!(["gemini", "codex", "claude"])
    );
    assert_eq!(expected["visibleProviders"], json!(["gemini", "codex"]));
    assert_eq!(expected["visibleWindows"][0]["visible"], false);
    assert_eq!(expected["selectedModels"][0]["model"], "gpt-5-codex");
    assert_eq!(expected["refreshIntervalSeconds"], 900);
    assert_eq!(
        fs::metadata(&settings_path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    drop(server);

    let restarted_state = make_persistent_state(settings_path);
    let restarted = DaemonServer::start(&runtime, &restarted_state).unwrap();
    let loaded = ipc_request(
        restarted.socket_path(),
        &request("settings-reload", "get_settings"),
    )
    .unwrap()
    .result
    .unwrap();
    assert_eq!(loaded, expected);
    drop(restarted);
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn invalid_settings_patch_does_not_change_persisted_settings() {
    let runtime = runtime_dir("settings-invalid");
    let settings_path = runtime.join("config/settings.json");
    let state = make_persistent_state(settings_path.clone());
    let server = DaemonServer::start(&runtime, &state).unwrap();
    let invalid = IpcRequest {
        version: IPC_VERSION,
        id: "settings-invalid".into(),
        method: "update_settings".into(),
        params: json!({"providerOrder": ["codex", "codex", "gemini"]}),
    };
    let response = ipc_request(server.socket_path(), &invalid).unwrap();
    assert_eq!(response.error.unwrap().code, "invalid_request");
    assert!(!settings_path.exists());
    let settings = ipc_request(
        server.socket_path(),
        &request("settings-unchanged", "get_settings"),
    )
    .unwrap()
    .result
    .unwrap();
    assert_eq!(settings["refreshIntervalSeconds"], 300);
    drop(server);
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn settings_write_rejects_a_shared_directory_without_changing_its_permissions() {
    let runtime = runtime_dir("settings-insecure-directory");
    let config_dir = runtime.join("config");
    fs::create_dir(&config_dir).unwrap();
    fs::set_permissions(&config_dir, fs::Permissions::from_mode(0o755)).unwrap();
    let settings_path = config_dir.join("settings.json");
    let state = make_persistent_state(settings_path.clone());
    let server = DaemonServer::start(&runtime, &state).unwrap();
    let patch = IpcRequest {
        version: IPC_VERSION,
        id: "settings-insecure".into(),
        method: "update_settings".into(),
        params: json!({"compact": true}),
    };
    let response = ipc_request(server.socket_path(), &patch).unwrap();
    assert_eq!(response.error.unwrap().code, "internal");
    assert_eq!(
        fs::metadata(&config_dir).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert!(!settings_path.exists());
    drop(server);
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn only_one_daemon_can_own_a_runtime_directory() {
    let runtime = runtime_dir("singleton");
    let first_state = make_state();
    let second_state = make_state();
    let first = DaemonServer::start(&runtime, &first_state).unwrap();
    assert!(DaemonServer::start(&runtime, &second_state).is_err());
    drop(first);
    assert!(DaemonServer::start(&runtime, &second_state).is_ok());
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn reclaims_only_a_private_socket_left_by_a_stopped_daemon() {
    let runtime = runtime_dir("stale-socket");
    let app_dir = runtime.join("quotabar");
    fs::create_dir(&app_dir).unwrap();
    fs::set_permissions(&app_dir, fs::Permissions::from_mode(0o700)).unwrap();
    let socket = app_dir.join("daemon.sock");
    let stale_listener = UnixListener::bind(&socket).unwrap();
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    drop(stale_listener);

    let state = make_state();
    let server = DaemonServer::start(&runtime, &state).unwrap();
    assert!(socket.exists());

    drop(server);
    fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn connection_handles_multiple_requests_and_returns_sanitized_contract_errors() {
    let runtime = runtime_dir("multiple-requests");
    let state = make_state();
    let server = DaemonServer::start(&runtime, &state).unwrap();
    let mut stream = UnixStream::connect(server.socket_path()).unwrap();
    stream
        .write_all(
            b"{\"version\":1,\"id\":\"one\",\"method\":\"get_snapshot\",\"params\":{}}\n\
              {\"version\":99,\"id\":\"two\",\"method\":\"unknown\",\"params\":{}}\n",
        )
        .unwrap();
    let mut reader = std::io::BufReader::new(stream);
    let mut first = String::new();
    let mut second = String::new();
    reader.read_line(&mut first).unwrap();
    reader.read_line(&mut second).unwrap();
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    let second: serde_json::Value = serde_json::from_str(&second).unwrap();
    assert_eq!(first["id"], "one");
    assert_eq!(second["id"], "two");
    assert_eq!(second["error"]["code"], "unsupported_version");

    drop(reader);
    drop(server);
    fs::remove_dir_all(runtime).unwrap();
}
