use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::PathBuf;
#[derive(Clone)]
pub struct Config {
    pub mode: String,
    pub api_key: String,
    pub ocr_url: String,
    pub purpose: String,
    pub chat_base_url: String,
    pub model: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: "deepseek_ocr".into(),
            api_key: String::new(),
            ocr_url: "https://api.deepseek.com/v1/tools/ocr".into(),
            purpose: "text_recognition".into(),
            chat_base_url: "https://api.deepseek.com/v1".into(),
            model: "deepseek-chat".into(),
        }
    }
}
pub fn path() -> PathBuf {
    settings_dir().join("config.json")
}
fn settings_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Library/Application Support/auto_reimburse");
    }
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA")) {
        return PathBuf::from(root).join("auto_reimburse");
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(root) =
            std::env::var_os("XDG_CONFIG_HOME").filter(|p| PathBuf::from(p).is_absolute())
        {
            return PathBuf::from(root).join("auto_reimburse");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".config/auto_reimburse");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("settings")
}
pub fn legacy_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)
}
impl Config {
    pub fn load() -> Result<Self> {
        Self::load_from(&path(), &legacy_path("config.json"))
    }
    fn load_from(path: &std::path::Path, legacy: &std::path::Path) -> Result<Self> {
        if path.exists() {
            return Self::parse(&std::fs::read(path).context("无法读取 config.json")?);
        }
        let config = if legacy != path && legacy.exists() {
            Self::parse(&std::fs::read(legacy).context("无法读取旧配置")?)?
        } else {
            Self::default()
        };
        config.save_to(path)?;
        Ok(config)
    }
    fn parse(bytes: &[u8]) -> Result<Self> {
        let v: Value =
            serde_json::from_slice(bytes).context("config.json 格式错误，请检查 JSON 语法")?;
        let get = |key: &str| -> Result<String> {
            Ok(v[key]
                .as_str()
                .with_context(|| format!("配置缺少字符串字段 {key}"))?
                .to_owned())
        };
        Ok(Self {
            mode: get("mode")?,
            api_key: get("api_key")?,
            ocr_url: v["ocr_url"]
                .as_str()
                .unwrap_or("https://api.deepseek.com/v1/tools/ocr")
                .into(),
            purpose: v["purpose"].as_str().unwrap_or("text_recognition").into(),
            chat_base_url: get("chat_base_url")?,
            model: get("model")?,
        })
    }
    pub fn save(&self) -> Result<()> {
        self.save_to(&path())
    }
    fn save_to(&self, path: &std::path::Path) -> Result<()> {
        use std::io::Write;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context("无法创建用户配置目录")?;
        }
        let bytes = serde_json::to_vec_pretty(
            &json!({"mode":self.mode,"api_key":self.api_key,"ocr_url":self.ocr_url,"purpose":self.purpose,"chat_base_url":self.chat_base_url,"model":self.model}),
        )?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path).context("无法保存 config.json")?;
        file.write_all(&bytes)?;
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        if self.api_key.trim().is_empty() {
            bail!("请在 config.json 或界面填写 API Key");
        }
        if self.model.trim().is_empty() {
            bail!("请填写字段整理模型名称");
        }
        if !["deepseek_ocr", "vision"].contains(&self.mode.as_str()) {
            bail!("mode 仅支持 deepseek_ocr 或 vision");
        }
        validate_url(&self.chat_base_url)?;
        if self.mode == "deepseek_ocr" {
            validate_url(&self.ocr_url)?;
            if !["text_recognition", "rich_layout_recognition"].contains(&self.purpose.as_str()) {
                bail!("OCR purpose 不合法");
            }
        }
        Ok(())
    }
}
fn validate_url(s: &str) -> Result<()> {
    let url = reqwest::Url::parse(s).context("API 地址格式错误")?;
    if url.scheme() != "https"
        && !(url.scheme() == "http"
            && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
    {
        bail!("API 地址须为 HTTPS，本地服务允许 HTTP");
    }
    if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        bail!("API 地址不能含登录凭据");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_config_without_overwriting_user_settings() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old.json");
        let new = dir.path().join("user/settings/config.json");
        let mut c = Config::default();
        c.model = "original-model".into();
        c.save_to(&old).unwrap();
        assert_eq!(
            Config::load_from(&new, &old).unwrap().model,
            "original-model"
        );
        c.model = "updated-model".into();
        c.save_to(&old).unwrap();
        assert_eq!(
            Config::load_from(&new, &old).unwrap().model,
            "original-model"
        );
    }
    #[test]
    fn config_parse_and_validate() {
        let bytes = include_bytes!("../config.example.json");
        let mut c = Config::parse(bytes).unwrap();
        assert!(c.validate().is_err());
        c.api_key = "test-key".into();
        assert!(c.validate().is_ok());
        c.ocr_url = "http://example.com/ocr".into();
        assert!(c.validate().is_err());
        assert!(Config::parse(b"{}").is_err());
    }
}
