use std::{fmt::Write as _, path::PathBuf, process::ExitCode};

use quotabar_core::contract::{IPC_VERSION, IpcRequest, IpcResponse};
use quotabar_daemon::ipc_request;
use serde_json::json;

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    if !matches!(command.as_str(), "status" | "refresh") {
        eprintln!("Usage: quotabar [status|refresh]");
        return ExitCode::from(2);
    }
    let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
        eprintln!("QuotaBar daemon is unavailable (XDG_RUNTIME_DIR is unset)");
        return ExitCode::from(1);
    };
    let socket = PathBuf::from(runtime_dir).join("quotabar/daemon.sock");
    let method = if command == "refresh" {
        "refresh"
    } else {
        "get_snapshot"
    };
    let request = IpcRequest {
        version: IPC_VERSION,
        id: "quotabar-cli".into(),
        method: method.into(),
        params: json!({}),
    };
    match ipc_request(&socket, &request) {
        Ok(response) if response.error.is_some() => {
            let error = response.error.unwrap();
            eprintln!("QuotaBar request failed: {}", error.message);
            ExitCode::from(1)
        }
        Ok(_response) if command == "refresh" => {
            println!("Refresh requested.");
            ExitCode::SUCCESS
        }
        Ok(response) => {
            println!("{}", render_snapshot(&response));
            ExitCode::SUCCESS
        }
        Err(_) => {
            eprintln!("QuotaBar daemon is unavailable; start quotabar-daemon first.");
            ExitCode::from(1)
        }
    }
}

fn render_snapshot(response: &IpcResponse) -> String {
    let mut output = String::from("QuotaBar status");
    if let Some(result) = response.result.as_ref() {
        if result.get("stale").and_then(serde_json::Value::as_bool) == Some(true) {
            output.push_str("\nSnapshot: stale");
        }
        if let Some(updated_at) = result.get("updatedAt").and_then(serde_json::Value::as_str) {
            let _ = write!(output, "\nLast updated: {updated_at}");
        }
    }
    let Some(providers) = response
        .result
        .as_ref()
        .and_then(|result| result.get("providers"))
        .and_then(serde_json::Value::as_array)
    else {
        output.push_str("\nNo snapshot available.");
        return output;
    };
    if providers.is_empty() {
        output.push_str("\nNo provider data available.");
        return output;
    }
    for provider in providers {
        let name = provider
            .get("provider")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let source = provider
            .get("source")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let status = provider
            .get("status")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let _ = write!(output, "\n{name} ({source}): {status}");
        if let Some(windows) = provider
            .get("windows")
            .and_then(serde_json::Value::as_array)
        {
            for window in windows {
                let label = window
                    .get("label")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("window");
                let period = window
                    .get("period")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown");
                let usage = window
                    .get("usedPercent")
                    .and_then(serde_json::Value::as_f64)
                    .map_or_else(|| "N/D".to_owned(), |percent| format!("{percent:.0}% used"));
                let _ = write!(output, "\n  {label} ({period}): {usage}");
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_output_shows_source_status_and_usage_without_account_data() {
        let response: IpcResponse = serde_json::from_value(json!({
            "version": 1,
            "id": "test",
            "result": {"updatedAt": "2026-12-08T12:00:00Z", "stale": true, "providers": [{
                "provider": "codex", "source": "cli", "status": "available",
                "plan": null, "account": "private-account", "updatedAt": null, "error": null,
                "windows": [{"id": "primary", "label": "Primary", "period": "session",
                    "durationSeconds": null, "usedPercent": 42.0, "remainingPercent": 58.0,
                    "resetsAt": null, "model": null, "sharedQuotaId": null}]
            }]}
        }))
        .unwrap();

        let output = render_snapshot(&response);
        assert!(output.contains("codex (cli): available"));
        assert!(output.contains("Primary (session): 42% used"));
        assert!(output.contains("Snapshot: stale"));
        assert!(output.contains("Last updated: 2026-12-08T12:00:00Z"));
        assert!(!output.contains("private-account"));
    }
}
