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

#[cfg(windows)]
mod windows_appbar {
    use std::mem::size_of;

    use tauri::{Manager, PhysicalPosition, PhysicalSize};
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
                SHAppBarMessage,
            },
            WindowsAndMessaging::{
                GetSystemMetrics, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
                SWP_SHOWWINDOW, SetWindowPos,
            },
        },
    };

    const APPBAR_HEIGHT: i32 = 96;

    struct AppBar {
        hwnd: usize,
    }

    impl AppBar {
        fn register(hwnd: usize) -> Result<(Self, APPBARDATA), &'static str> {
            let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
            let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
            if width <= 0 || height <= APPBAR_HEIGHT {
                return Err("Windows não informou dimensões válidas para o monitor principal");
            }

            let mut data = APPBARDATA {
                cbSize: size_of::<APPBARDATA>() as u32,
                hWnd: hwnd as HWND,
                uCallbackMessage: 0x8000 + 0x51,
                uEdge: ABE_BOTTOM as u32,
                rc: windows_sys::Win32::Foundation::RECT {
                    left: 0,
                    top: height - APPBAR_HEIGHT,
                    right: width,
                    bottom: height,
                },
                lParam: 0,
            };

            if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
                return Err("Windows não registrou a appbar QuotaBar");
            }

            if unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut data) } == 0 {
                unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
                return Err("Windows não reservou espaço para a appbar QuotaBar");
            }
            data.rc.top = data.rc.bottom - APPBAR_HEIGHT;

            if unsafe { SHAppBarMessage(ABM_SETPOS, &mut data) } == 0 {
                unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
                return Err("Windows não posicionou a appbar QuotaBar");
            }

            let placed = unsafe {
                SetWindowPos(
                    hwnd as HWND,
                    HWND_TOPMOST,
                    data.rc.left,
                    data.rc.top,
                    data.rc.right - data.rc.left,
                    data.rc.bottom - data.rc.top,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            };
            if placed == 0 {
                unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
                return Err("Windows não mostrou a appbar QuotaBar");
            }

            Ok((Self { hwnd }, data))
        }
    }

    impl Drop for AppBar {
        fn drop(&mut self) {
            let mut data = APPBARDATA {
                cbSize: size_of::<APPBARDATA>() as u32,
                hWnd: self.hwnd as HWND,
                uCallbackMessage: 0,
                uEdge: ABE_BOTTOM as u32,
                rc: windows_sys::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                lParam: 0,
            };
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
        }
    }

    pub fn setup(app: &mut tauri::App) {
        if std::env::var_os("QUOTABAR_WINDOWS_APPBAR").as_deref() != Some(std::ffi::OsStr::new("1"))
        {
            return;
        }

        let Some(window) = app.get_webview_window("main") else {
            eprintln!("QuotaBar appbar: janela principal ausente");
            return;
        };
        let hwnd = match window.hwnd() {
            Ok(hwnd) => hwnd.0 as usize,
            Err(_) => {
                eprintln!("QuotaBar appbar: não foi possível obter a janela nativa");
                return;
            }
        };

        match AppBar::register(hwnd) {
            Ok((appbar, data)) => {
                let _ = window.set_decorations(false);
                let _ = window.set_always_on_top(true);
                let _ = window.set_position(PhysicalPosition::new(data.rc.left, data.rc.top));
                let _ = window.set_size(PhysicalSize::new(
                    (data.rc.right - data.rc.left) as u32,
                    (data.rc.bottom - data.rc.top) as u32,
                ));
                app.manage(appbar);
            }
            Err(message) => eprintln!("QuotaBar appbar: {message}"),
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(windows)]
            windows_appbar::setup(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![local_ipc::ipc_request])
        .run(tauri::generate_context!())
        .expect("failed to run the QuotaBar desktop shell");
}
