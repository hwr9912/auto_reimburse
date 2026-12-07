use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    net::TcpListener,
    process::Command,
    time::{Duration, Instant},
};
pub const URL: &str = "https://v.wjx.cn/vm/PpEfY67.aspx";
pub fn fill(values: &[String; 7]) -> Result<()> {
    let executable = if cfg!(target_os = "macos") {
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    } else if cfg!(target_os = "windows") {
        "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"
    } else {
        "google-chrome"
    };
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let profile =
        std::env::temp_dir().join(format!("auto-reimburse-{}-{}", std::process::id(), port));
    Command::new(executable)
        .args([
            format!("--remote-debugging-port={port}"),
            "--remote-debugging-address=127.0.0.1".into(),
            format!("--user-data-dir={}", profile.display()),
            "--no-first-run".into(),
            URL.into(),
        ])
        .spawn()
        .context("无法启动 Chrome，请先安装 Google Chrome")?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()?;
    let start = Instant::now();
    let ws = loop {
        if let Ok(r) = client
            .get(format!("http://127.0.0.1:{port}/json/list"))
            .send()
        {
            if let Ok(v) = r.json::<Value>() {
                if let Some(t) = v.as_array().and_then(|a| {
                    a.iter()
                        .find(|t| t["url"].as_str().unwrap_or("").starts_with(URL))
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
          const labels = ['项目负责人','科室','预约单号','总金额','报销内容','经办人姓名','联系方式'];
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
          return 'filled';
        }})()"#,
            serde_json::to_string(values)?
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
