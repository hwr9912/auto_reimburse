use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    net::{SocketAddr, TcpStream},
    process::{Child, Command},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct Sessions(Arc<Mutex<State>>);
#[derive(Default)]
struct State {
    closing: bool,
    sessions: Vec<Session>,
}
struct Session {
    child: Child,
    port: Option<u16>,
}
impl Sessions {
    pub fn spawn(&self, command: &mut Command, port: Option<u16>) -> Result<u32> {
        // Registration and shutdown share a lock: exiting during startup cannot
        // leave an unregistered browser behind or start one after shutdown.
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.closing {
            bail!("助手正在退出，已取消打开 Chrome");
        }
        state
            .sessions
            .retain_mut(|s| !matches!(s.child.try_wait(), Ok(Some(_))));
        let child = command.spawn().context("启动 Chrome 失败")?;
        let id = child.id();
        state.sessions.push(Session { child, port });
        Ok(id)
    }
    pub fn is_running(&self, id: u32) -> Result<bool> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.closing {
            return Ok(false);
        }
        match state.sessions.iter_mut().find(|s| s.child.id() == id) {
            Some(session) => Ok(session.child.try_wait()?.is_none()),
            None => Ok(false),
        }
    }
    pub fn close_all(&self) {
        let sessions = {
            let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            std::mem::take(&mut state.sessions)
        };
        let mut pending = Vec::new();
        for mut session in sessions {
            // A manually closed browser may have already released its port.
            // Never contact that port if the original child has exited.
            if matches!(session.child.try_wait(), Ok(Some(_))) {
                continue;
            }
            if let Some(port) = session.port {
                let _ = close_browser(port);
            }
            pending.push(session);
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            pending.retain_mut(|s| !matches!(s.child.try_wait(), Ok(Some(_))));
            if pending.is_empty() || Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        for mut session in pending {
            if matches!(session.child.try_wait(), Ok(None)) {
                // Kill only the exact child handle we created; never match all
                // Chrome processes by name or touch the user's normal profile.
                let _ = session.child.kill();
                let _ = session.child.wait();
            }
        }
    }
}

fn close_browser(port: u16) -> Result<()> {
    let data: Value = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(400))
        .build()?
        .get(format!("http://127.0.0.1:{port}/json/version"))
        .send()?
        .error_for_status()?
        .json()?;
    let url = data["webSocketDebuggerUrl"]
        .as_str()
        .context("缺少浏览器会话地址")?;
    let parsed = reqwest::Url::parse(url)?;
    if parsed.scheme() != "ws"
        || parsed.port() != Some(port)
        || !matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
    {
        bail!("浏览器会话地址不属于本地独立会话");
    }
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&address, Duration::from_millis(400))?;
    stream.set_read_timeout(Some(Duration::from_millis(400)))?;
    stream.set_write_timeout(Some(Duration::from_millis(400)))?;
    let (mut socket, _) = tungstenite::client(url, stream)?;
    socket.send(tungstenite::Message::Text(
        json!({"id":1,"method":"Browser.close"}).to_string().into(),
    ))?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "启动临时无头 Chrome 验证独立会话关闭"]
    fn chrome_session_closes_on_shutdown() {
        use std::process::Stdio;
        let profile = tempfile::tempdir().unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let sessions = Sessions::default();
        let mut command =
            Command::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
        command
            .args([
                "--headless=new",
                "--no-first-run",
                "--no-default-browser-check",
                "about:blank",
            ])
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .arg(format!("--remote-debugging-port={port}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let id = sessions.spawn(&mut command, Some(port)).unwrap();
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap();
        let start = Instant::now();
        let mut ready = false;
        while start.elapsed() < Duration::from_secs(10) {
            if !sessions.is_running(id).unwrap() {
                break;
            }
            if client
                .get(format!("http://127.0.0.1:{port}/json/version"))
                .send()
                .is_ok()
            {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        sessions.close_all();
        assert!(ready, "temporary Chrome failed to start");
        assert!(
            TcpStream::connect(("127.0.0.1", port)).is_err(),
            "owned Chrome must stop listening after shutdown"
        );
    }
    #[test]
    fn shutdown_only_closes_owned_processes_and_blocks_late_startup() {
        let manager = Sessions::default();
        let mut personal = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let first = manager
            .spawn(Command::new("/bin/sleep").arg("30"), None)
            .unwrap();
        let second = manager
            .spawn(Command::new("/bin/sleep").arg("30"), None)
            .unwrap();
        assert!(manager.is_running(first).unwrap());
        assert!(manager.is_running(second).unwrap());
        let worker = manager.clone();
        manager.close_all();
        let unrelated_alive = personal.try_wait().unwrap().is_none();
        let _ = personal.kill();
        let _ = personal.wait();
        assert!(unrelated_alive, "unmanaged process must survive shutdown");
        assert!(!worker.is_running(first).unwrap());
        assert!(worker
            .spawn(Command::new("/bin/sleep").arg("30"), None)
            .is_err());
        manager.close_all();
    }
}
