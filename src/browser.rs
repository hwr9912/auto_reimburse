use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    net::TcpListener,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub fn fill(
    form: crate::forms::FormKind,
    values: &[String; 7],
    sessions: &crate::browser_sessions::Sessions,
) -> Result<()> {
    let url = form.url();
    let executable = if cfg!(target_os = "macos") {
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    } else if cfg!(target_os = "windows") {
        "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"
    } else {
        "google-chrome"
    };
    let port = TcpListener::bind("127.0.0.1:0")
        .context("无法创建 Chrome 本地调试端口")?
        .local_addr()?
        .port();
    let profile =
        std::env::temp_dir().join(format!("auto-reimburse-{}-{}", std::process::id(), port));
    let mut command = Command::new(executable);
    command
        // Chrome and its updater may outlive this app. Do not let those
        // processes inherit the terminal used to launch the reimbursement app.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args([
            format!("--remote-debugging-port={port}"),
            "--remote-debugging-address=127.0.0.1".into(),
            format!("--user-data-dir={}", profile.display()),
            "--no-first-run".into(),
            url.into(),
        ]);
    let child_id = sessions
        .spawn(&mut command, Some(port))
        .with_context(|| format!("无法启动 Chrome（{executable}），请检查安装路径和执行权限"))?;
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()?;
    let start = Instant::now();
    let ws = loop {
        if !sessions
            .is_running(child_id)
            .context("无法检查 Chrome 进程状态")?
        {
            bail!("Chrome 已退出或助手正在关闭，已停止自动填写");
        }
        if let Ok(r) = client
            .get(format!("http://127.0.0.1:{port}/json/list"))
            .send()
        {
            if let Ok(v) = r.json::<Value>() {
                if let Some(t) = v.as_array().and_then(|a| {
                    a.iter()
                        .find(|t| t["url"].as_str().unwrap_or("").starts_with(url))
                }) {
                    if let Some(s) = t["webSocketDebuggerUrl"].as_str() {
                        break s.to_owned();
                    }
                }
            }
        }
        if start.elapsed() > Duration::from_secs(35) {
            bail!("等待问卷超时，请检查网络后重试");
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    let (mut socket, _) = tungstenite::connect(ws.as_str())?;
    if let tungstenite::stream::MaybeTlsStream::Plain(s) = socket.get_mut() {
        s.set_read_timeout(Some(Duration::from_secs(15)))?;
    }
    let mut id = 0;
    loop {
        id += 1;
        let script = format!(
            r#"(() => {{
          const values = {};
          const labels = {};
          if (!document.querySelector('#q7')) return 'loading';
          const inputs = values.map((_,i) => document.querySelector('#q'+(i+1)));
          for(let i=0;i<7;i++) {{
            const title=document.querySelector('#div'+(i+1)+' .topichtml');
            if(!inputs[i] || !title || !title.textContent.includes(labels[i])) throw Error('问卷题目发生变化，请人工核对');
          }}
          inputs.forEach((el,i) => {{
            Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,values[i]);
            el.dispatchEvent(new Event('input',{{bubbles:true}}));
            el.dispatchEvent(new Event('change',{{bubbles:true}}));
          }});
          if(inputs.some((el,i)=>el.value!==values[i])) throw Error('填写结果校验失败');
          {};
          return 'filled';
        }})()"#,
            serde_json::to_string(values)?,
            serde_json::to_string(&form.checks())?,
            include_str!("agreement.js")
        );
        socket.send(tungstenite::Message::Text(json!({"id":id,"method":"Runtime.evaluate","params":{"expression":script,"returnByValue":true}}).to_string().into()))?;
        let response = loop {
            let m = socket.read()?;
            if let Ok(s) = m.to_text() {
                let v: Value = serde_json::from_str(s)?;
                if v["id"] == id {
                    break v;
                }
            }
        };
        if response.get("error").is_some() || response["result"].get("exceptionDetails").is_some() {
            bail!("页面填写失败：{}", response);
        }
        if response["result"]["result"]["value"] == "filled" {
            break;
        }
        if start.elapsed() > Duration::from_secs(60) {
            bail!("问卷未就绪，可能需要在 Chrome 中完成验证，再重试");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}
