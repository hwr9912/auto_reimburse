use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Presets {
    pub owners: Vec<Owner>,
    pub handlers: Vec<Handler>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Owner {
    pub name: String,
    pub department: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Handler {
    pub name: String,
    pub phone: String,
}
pub fn path() -> PathBuf {
    crate::config::path().with_file_name("presets.json")
}
impl Presets {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).context("预设 JSON 格式错误，请修复后重新读取")
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let legacy = crate::config::legacy_path("presets.json");
                if path == self::path() && legacy != path && legacy.exists() {
                    let presets: Self = serde_json::from_slice(&std::fs::read(legacy)?)
                        .context("旧预设 JSON 格式错误")?;
                    presets.save(path)?;
                    Ok(presets)
                } else {
                    Ok(Self::default())
                }
            }
            Err(e) => Err(e).context("无法读取预设文件"),
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        use std::io::Write;
        let parent = path.parent().context("预设文件目录不存在")?;
        std::fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.as_file().sync_all()?;
        file.persist(path).context("无法保存预设文件")?;
        Ok(())
    }
    pub fn upsert(&mut self, owner: bool, name: &str, detail: &str) -> Result<()> {
        let (name, detail) = (name.trim(), detail.trim());
        if name.is_empty() || detail.is_empty() {
            bail!(
                "请先填写完整的姓名和{}",
                if owner { "科室" } else { "手机号" }
            );
        }
        if !owner
            && (detail.len() != 11
                || !detail.starts_with('1')
                || !detail.bytes().all(|b| b.is_ascii_digit()))
        {
            bail!("保存经办人预设需要 11 位手机号码");
        }
        if owner {
            if let Some(entry) = self.owners.iter_mut().find(|e| e.name == name) {
                entry.department = detail.into();
            } else {
                self.owners.push(Owner {
                    name: name.into(),
                    department: detail.into(),
                });
            }
        } else if let Some(entry) = self.handlers.iter_mut().find(|e| e.name == name) {
            entry.phone = detail.into();
        } else {
            self.handlers.push(Handler {
                name: name.into(),
                phone: detail.into(),
            });
        }
        Ok(())
    }
    pub fn entries(&self, owner: bool) -> Vec<(String, String)> {
        if owner {
            self.owners
                .iter()
                .map(|e| (e.name.clone(), e.department.clone()))
                .collect()
        } else {
            self.handlers
                .iter()
                .map(|e| (e.name.clone(), e.phone.clone()))
                .collect()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persist_update_and_reject_invalid_input() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("presets.json");
        let mut p = Presets::load(&path).unwrap();
        p.upsert(true, " 张三 ", "麻醉科").unwrap();
        p.upsert(false, "李四", "13800138000").unwrap();
        p.save(&path).unwrap();
        p.upsert(true, "张三", "外科").unwrap();
        p.save(&path).unwrap();
        let p = Presets::load(&path).unwrap();
        assert_eq!(p.owners.len(), 1);
        assert_eq!(p.owners[0].department, "外科");
        assert_eq!(p.handlers[0].phone, "13800138000");
        std::fs::write(&path, b"invalid json").unwrap();
        assert!(Presets::load(&path).is_err());
        let mut p = Presets::default();
        assert!(p.upsert(false, "李四", "invalid").is_err());
        assert!(p.upsert(true, "张三", "").is_err());
        assert!(p.handlers.is_empty());
    }
}
