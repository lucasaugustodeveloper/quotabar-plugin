use std::{path::Path, sync::Arc, thread, time::Duration};

use quotabar_daemon::{DaemonServer, DaemonState, default_scheduler};

fn main() {
    let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
        eprintln!("QuotaBar daemon requires XDG_RUNTIME_DIR");
        std::process::exit(2);
    };
    let state = Arc::new(DaemonState::new(default_scheduler()));
    let Ok(_server) = DaemonServer::start(Path::new(&runtime_dir), &state) else {
        eprintln!("QuotaBar daemon could not initialize its private runtime socket");
        std::process::exit(1);
    };
    loop {
        thread::sleep(Duration::from_hours(1));
    }
}
