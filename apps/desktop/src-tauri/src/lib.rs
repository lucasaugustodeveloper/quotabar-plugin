#[cfg(unix)]
mod local_ipc {
    use std::{
        fs,
        io::{BufRead, BufReader, Read, Write},
        os::unix::{
            fs::{FileTypeExt, MetadataExt},
            net::UnixStream,
        },
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::Duration,
    };

    use quotabar_core::contract::{
        IpcRequest, IpcResponse, MAX_MESSAGE_BYTES, REQUEST_TIMEOUT_MILLIS, Settings,
        SnapshotResult,
    };
    use serde_json::Value;

    static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

    #[tauri::command]
    pub fn ipc_request(method: String, params: Value) -> Result<Value, String> {
        let id = REQUEST_ID.fetch_add(1, Ordering::Relaxed).to_string();
        let request = IpcRequest {
            version: 1,
            id: id.clone(),
            method: method.clone(),
            params,
        };
        request.validate().map_err(|error| error.message)?;
        let response = exchange(&request)?;
        if let Some(error) = response.error {
            return Err(error.message);
        }
        let result = response
            .result
            .ok_or_else(|| "Resposta IPC inválida".to_owned())?;
        match method.as_str() {
            "get_snapshot" => {
                let snapshot: SnapshotResult = serde_json::from_value(result.clone())
                    .map_err(|_| "Snapshot inválido".to_owned())?;
                snapshot.validate().map_err(|error| error.message)?;
            }
            "get_settings" | "update_settings" => {
                let settings: Settings = serde_json::from_value(result.clone())
                    .map_err(|_| "Configurações inválidas".to_owned())?;
                settings.validate().map_err(|error| error.message)?;
            }
            "refresh" => {
                serde_json::from_value::<quotabar_core::contract::RefreshResult>(result.clone())
                    .map_err(|_| "Resposta de atualização inválida".to_owned())?;
            }
            _ => return Err("Método IPC inválido".to_owned()),
        }
        Ok(result)
    }

    fn exchange(request: &IpcRequest) -> Result<IpcResponse, String> {
        let socket_path = socket_path()?;
        let socket_parent = socket_path
            .parent()
            .ok_or_else(|| "Socket local inválido".to_owned())?;
        let parent_metadata =
            fs::symlink_metadata(socket_parent).map_err(|_| "Daemon indisponível".to_owned())?;
        let metadata =
            fs::symlink_metadata(&socket_path).map_err(|_| "Daemon indisponível".to_owned())?;
        let uid = fs::metadata("/proc/self")
            .map_err(|_| "Daemon indisponível".to_owned())?
            .uid();
        if !parent_metadata.is_dir()
            || parent_metadata.uid() != uid
            || parent_metadata.mode() & 0o077 != 0
            || !metadata.file_type().is_socket()
            || metadata.uid() != uid
            || metadata.mode() & 0o077 != 0
        {
            return Err("Socket local não é privado".to_owned());
        }

        let mut stream =
            UnixStream::connect(socket_path).map_err(|_| "Daemon indisponível".to_owned())?;
        let timeout = Some(Duration::from_millis(REQUEST_TIMEOUT_MILLIS));
        stream
            .set_read_timeout(timeout)
            .map_err(|_| "Falha de comunicação IPC".to_owned())?;
        stream
            .set_write_timeout(timeout)
            .map_err(|_| "Falha de comunicação IPC".to_owned())?;
        serde_json::to_writer(&mut stream, request)
            .map_err(|_| "Falha de comunicação IPC".to_owned())?;
        stream
            .write_all(b"\n")
            .map_err(|_| "Falha de comunicação IPC".to_owned())?;

        let mut line = Vec::new();
        BufReader::new(stream)
            .take((MAX_MESSAGE_BYTES + 2) as u64)
            .read_until(b'\n', &mut line)
            .map_err(|_| "Falha de comunicação IPC".to_owned())?;
        if line.last() != Some(&b'\n') {
            return Err("Resposta IPC inválida".to_owned());
        }
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if line.len() > MAX_MESSAGE_BYTES {
            return Err("Resposta IPC inválida".to_owned());
        }
        let response: IpcResponse =
            serde_json::from_slice(&line).map_err(|_| "Resposta IPC inválida".to_owned())?;
        response
            .validate()
            .map_err(|_| "Resposta IPC inválida".to_owned())?;
        if response.id != request.id {
            return Err("Resposta IPC inválida".to_owned());
        }
        Ok(response)
    }

    fn socket_path() -> Result<PathBuf, String> {
        let runtime =
            std::env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| "Daemon indisponível".to_owned())?;
        let runtime = PathBuf::from(runtime);
        let metadata =
            fs::symlink_metadata(&runtime).map_err(|_| "Daemon indisponível".to_owned())?;
        let uid = fs::metadata("/proc/self")
            .map_err(|_| "Daemon indisponível".to_owned())?
            .uid();
        if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
            return Err("Diretório de runtime não é privado".to_owned());
        }
        Ok(runtime.join("quotabar").join("daemon.sock"))
    }
}

#[cfg(not(unix))]
mod local_ipc {
    use serde_json::Value;

    #[tauri::command]
    pub fn ipc_request(_method: String, _params: Value) -> Result<Value, String> {
        Err("IPC local ainda não está disponível nesta plataforma".to_owned())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![local_ipc::ipc_request])
        .run(tauri::generate_context!())
        .expect("failed to run the QuotaBar desktop shell");
}
