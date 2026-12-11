use anyhow::{bail, Context, Result};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub const MAX_PAGES: usize = 12;
const MAX_FILE_BYTES: u64 = 40 * 1024 * 1024;

pub struct Page {
    pub label: String,
    pub bytes: Vec<u8>,
    pub preview: bool,
}

/// Convert locally so both recognition providers receive the same page images.
pub fn prepare(paths: &[PathBuf]) -> Result<Vec<Page>> {
    let mut pages = Vec::new();
    for path in paths {
        if std::fs::metadata(path).context("无法读取文件")?.len() > MAX_FILE_BYTES {
            bail!("文件超过 40 MB，请压缩后重试");
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if ext == "pdf" {
            let remaining = MAX_PAGES - pages.len();
            pages.extend(render_pdf(path, &name, remaining)?);
        } else {
            if !["png", "jpg", "jpeg", "webp", "heic", "heif"].contains(&ext.as_str()) {
                bail!("不支持的文件格式：{name}，请选择图片或 PDF");
            }
            pages.push(Page {
                label: name.into_owned(),
                bytes: crate::vision::image_bytes(path)?,
                preview: true,
            });
        }
        if pages.len() > MAX_PAGES {
            bail!("一次最多导入 {MAX_PAGES} 页资料");
        }
    }
    for page in &pages {
        if page.bytes.len() > 20 * 1024 * 1024 {
            bail!("页面超过 20 MB，请压缩后重试");
        }
        image::load_from_memory(&page.bytes)
            .with_context(|| format!("无法解码图片：{}", page.label))?;
    }
    Ok(pages)
}

fn poppler_tool(name: &str) -> PathBuf {
    let executable = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    // Release packages can include the renderer alongside the application.
    if let Ok(app) = std::env::current_exe() {
        if let Some(root) = app.parent() {
            for relative in ["", "tools", "poppler/bin"] {
                let path = root.join(relative).join(&executable);
                if path.is_file() {
                    return path;
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    for root in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        let path = Path::new(root).join(&executable);
        if path.is_file() {
            return path;
        }
    }
    PathBuf::from(executable)
}

fn poppler_command(name: &str) -> Command {
    let command = Command::new(poppler_tool(name));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        // Avoid console windows flashing when a GUI app renders a PDF.
        command.creation_flags(0x08000000);
        command
    }
    #[cfg(not(target_os = "windows"))]
    command
}

fn render_pdf(path: &Path, name: &str, remaining: usize) -> Result<Vec<Page>> {
    let path = std::fs::canonicalize(path)?;
    let info = poppler_command("pdfinfo")
        .env("LC_ALL", "C")
        .arg(&path)
        .output()
        .context("未找到 PDF 工具：请安装 Poppler 并加入 PATH，或将工具随应用放入 tools 目录（详见 README）")?;
    if !info.status.success() {
        bail!("无法读取 PDF：{name}，请确认文件完整且未加密");
    }
    let info = String::from_utf8_lossy(&info.stdout);
    let count: usize = info
        .lines()
        .find_map(|line| line.strip_prefix("Pages:"))
        .context("无法获取 PDF 页数")?
        .trim()
        .parse()?;
    if count == 0 || count > remaining {
        bail!("一次最多导入 {MAX_PAGES} 页资料，PDF {name} 有 {count} 页");
    }
    let dir = tempfile::Builder::new()
        .prefix("auto-reimburse-pdf-")
        .tempdir()?;
    let output = poppler_command("pdftoppm")
        .args(["-png", "-r", "160", "-scale-to", "2600"])
        .arg(&path)
        .arg(dir.path().join("page"))
        .output()
        .context("无法启动 PDF 渲染，请安装 Poppler（pdftoppm）")?;
    if !output.status.success() {
        bail!("PDF 渲染失败：{name}，请确认文件完整且未加密");
    }
    let mut files = std::fs::read_dir(dir.path())?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.retain(|p| p.extension().is_some_and(|e| e == "png"));
    files.sort();
    if files.len() != count {
        bail!("PDF 页面渲染不完整：{name}");
    }
    files
        .iter()
        .enumerate()
        .map(|(i, p)| {
            Ok(Page {
                label: format!("{name} · 第 {} 页", i + 1),
                bytes: std::fs::read(p)?,
                preview: i == 0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "需要本机安装 Poppler，使用 cargo test pdf_import -- --ignored 运行"]
    fn pdf_import_preserves_pages_and_checks_limit() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/two-pages.pdf");
        let pages = prepare(&[path.clone()]).unwrap();
        assert_eq!(pages.len(), 2);
        assert!(pages[0].preview);
        assert!(!pages[1].preview);
        assert!(pages[0].label.ends_with("第 1 页"));
        assert!(pages[1].label.ends_with("第 2 页"));
        assert_ne!(pages[0].bytes, pages[1].bytes);
        for page in &pages {
            let img = image::load_from_memory(&page.bytes).unwrap().to_rgb8();
            assert!(img.pixels().any(|pixel| pixel.0.iter().any(|&v| v < 100)));
        }
        assert!(render_pdf(&path, "test.pdf", 1).is_err());
        let invalid = tempfile::Builder::new().suffix(".pdf").tempfile().unwrap();
        std::fs::write(invalid.path(), b"not a PDF").unwrap();
        assert!(prepare(&[invalid.path().to_path_buf()]).is_err());
    }
}
