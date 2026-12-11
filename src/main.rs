mod browser;
mod browser_sessions;
mod config;
mod documents;
mod forms;
mod presets;
mod vision;
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};
enum Outcome {
    Recognized([String; 7]),
    Filled,
    Imported(Vec<PathBuf>, Vec<documents::Page>),
}
struct App {
    images: Vec<PathBuf>,
    previews: Vec<(usize, egui::TextureHandle)>,
    form: forms::FormKind,
    values: [String; 7],
    config: config::Config,
    status: String,
    pending: Option<Receiver<Result<Outcome, String>>>,
    pages: std::sync::Arc<Vec<documents::Page>>,
    presets: Option<presets::Presets>,
    browser_sessions: browser_sessions::Sessions,
}
impl Default for App {
    fn default() -> Self {
        let loaded = config::Config::load();
        let mut status = match &loaded {
            Ok(_) => "已读取 config.json，请选择图片。".into(),
            Err(e) => format!("配置加载失败：{e}；请修改后重新加载。"),
        };
        let saved_presets = match presets::Presets::load(&presets::path()) {
            Ok(p) => Some(p),
            Err(e) => {
                status = format!("{status}；预设读取失败：{e}");
                None
            }
        };
        Self {
            images: Vec::new(),
            previews: Vec::new(),
            form: Default::default(),
            values: Default::default(),
            config: loaded.unwrap_or_default(),
            status,
            pending: None,
            pages: Default::default(),
            presets: saved_presets,
            browser_sessions: Default::default(),
        }
    }
}
fn validate(form: forms::FormKind, values: &[String; 7]) -> Result<(), String> {
    for (i, v) in values.iter().enumerate() {
        if v.trim().is_empty() {
            return Err(format!("请补充：{}", form.labels()[i]));
        }
    }
    let amount = values[3]
        .parse::<f64>()
        .map_err(|_| "总金额须为数字，如 1234.50".to_string())?;
    if !amount.is_finite() || amount <= 0.0 {
        return Err("总金额须大于零".into());
    }
    if form == forms::FormKind::Paper && amount > 20000.0 {
        return Err("论文报销金额不能超过 20000 元".into());
    }
    if form == forms::FormKind::Paper && !values[0].bytes().all(|b| b.is_ascii_digit()) {
        return Err("科研处序号须为纯数字".into());
    }
    let phone = &values[form.phone_index()];
    if phone.len() != 11 || !phone.starts_with('1') || !phone.bytes().all(|b| b.is_ascii_digit()) {
        return Err("请填写 11 位手机号码".into());
    }
    Ok(())
}
impl App {
    fn preset_indices(&self, owner: bool) -> (usize, usize) {
        if owner {
            (0, 1)
        } else {
            (self.form.phone_index() - 1, self.form.phone_index())
        }
    }
    fn preset_selector(&mut self, ui: &mut egui::Ui, owner: bool) {
        let (name_index, detail_index) = self.preset_indices(owner);
        let Some(presets) = &self.presets else {
            ui.colored_label(egui::Color32::RED, "预设未能读取，请修复 JSON 后重新读取。");
            return;
        };
        let entries = presets.entries(owner);
        let current = entries.iter().find(|(name, detail)| {
            name == &self.values[name_index] && detail == &self.values[detail_index]
        });
        let selected = current
            .map(|(name, detail)| format!("{name} · {detail}"))
            .unwrap_or_else(|| "选择已保存的预设…".into());
        egui::ComboBox::from_id_salt(("person_preset", owner))
            .selected_text(selected)
            .show_ui(ui, |ui| {
                if entries.is_empty() {
                    ui.label("暂无预设，填写后点击保存即可添加。");
                }
                for (name, detail) in entries {
                    let chosen =
                        self.values[name_index] == name && self.values[detail_index] == detail;
                    if ui
                        .selectable_label(chosen, format!("{name} · {detail}"))
                        .clicked()
                    {
                        self.values[name_index] = name;
                        self.values[detail_index] = detail;
                    }
                }
            });
    }
    fn save_preset(&mut self, owner: bool) {
        let Some(mut presets) = self.presets.clone() else {
            return;
        };
        let (name, detail) = self.preset_indices(owner);
        match presets
            .upsert(owner, &self.values[name], &self.values[detail])
            .and_then(|_| presets.save(&presets::path()))
        {
            Ok(()) => {
                self.presets = Some(presets);
                self.status = "预设已保存，同名记录会更新。".into();
            }
            Err(e) => self.status = format!("保存预设失败：{e:#}"),
        }
    }
    fn import(&mut self, paths: Vec<PathBuf>, append: bool) {
        if self.pending.is_some() || paths.is_empty() {
            return;
        }
        let mut sources = if append {
            self.images.clone()
        } else {
            Vec::new()
        };
        for path in paths {
            if !sources.contains(&path) {
                sources.push(path);
            }
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.status = "正在导入并生成预览…".into();
        std::thread::spawn(move || {
            let result = documents::prepare(&sources)
                .map(|pages| Outcome::Imported(sources, pages))
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(result);
        });
    }
    fn start_fill(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.values
            .iter_mut()
            .for_each(|v| *v = v.trim().to_string());
        if let Err(error) = validate(self.form, &self.values) {
            self.status = format!("未打开 Chrome：{error}");
            return;
        }
        let values = self.values.clone();
        let sessions = self.browser_sessions.clone();
        let form = self.form;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.status = "正在打开 Chrome 并填写问卷…".into();
        std::thread::spawn(move || {
            let _ = tx.send(
                browser::fill(form, &values, &sessions)
                    .map(|_| Outcome::Filled)
                    .map_err(|e| format!("{e:#}")),
            );
        });
    }
    fn clear_documents(&mut self) {
        self.images.clear();
        self.pages = Default::default();
        self.previews.clear();
        self.values = Default::default();
    }
}
impl App {
    fn update_ui(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    match result {
                        Ok(Outcome::Recognized(v)) => {
                            self.values = v;
                            self.status = "识别完成，请逐项核对；空白项需要手动补充。".into();
                        }
                        Ok(Outcome::Imported(paths, pages)) => {
                            self.previews = pages
                                .iter()
                                .enumerate()
                                .filter(|(_, page)| page.preview)
                                .map(|(index, page)| {
                                    let img = image::load_from_memory(&page.bytes)
                                        .expect("import validated image")
                                        .thumbnail(1800, 2400)
                                        .to_rgba8();
                                    (
                                        index,
                                        ctx.load_texture(
                                            &page.label,
                                            egui::ColorImage::from_rgba_unmultiplied(
                                                [img.width() as usize, img.height() as usize],
                                                img.as_raw(),
                                            ),
                                            Default::default(),
                                        ),
                                    )
                                })
                                .collect();
                            self.images = paths;
                            self.pages = std::sync::Arc::new(pages);
                            self.values = Default::default();
                            self.status = format!(
                                "已导入 {} 个文件，共 {} 页，可以开始识别。",
                                self.images.len(),
                                self.pages.len()
                            );
                        }
                        Ok(Outcome::Filled) => self.status =
                            "已填写并校验字段，已勾选页面中的协议选项（如有）。请核对后手动提交。"
                                .into(),
                        Err(e) => self.status = format!("操作失败：{e}"),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.status = "后台任务意外结束，请重试".into();
                }
                _ => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
            }
        }
        // Native file-drop events contain paths, but do not reliably contain a
        // pointer position (notably on macOS). Accept drops anywhere in our window.
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            if self.pending.is_some() {
                self.status = "正在处理任务，请完成后再拖入文件。".into();
            } else {
                let paths: Vec<_> = dropped.iter().filter_map(|f| f.path.clone()).collect();
                if paths.len() != dropped.len() {
                    self.status = "请从文件管理器拖入本地图片或 PDF 文件。".into();
                } else {
                    self.import(paths, true);
                }
            }
        }
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let busy = self.pending.is_some();
        egui::TopBottomPanel::bottom("operation_status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if busy {
                    ui.spinner();
                }
                ui.label(&self.status);
            });
            ui.small("程序仅填写，不点击提交；验证码需人工完成。关闭助手时会一并关闭它启动的 Chrome 窗口。");
        });

        egui::CentralPanel::default().show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{
      ui.heading("报销单 → 问卷星");
      ui.add_enabled_ui(!busy, |ui| {
        let old = self.form;
        egui::ComboBox::from_label("报销门类").selected_text(self.form.name()).show_ui(ui, |ui| {
            for f in [forms::FormKind::Wuda, forms::FormKind::Paper] { ui.selectable_value(&mut self.form, f, f.name()); }
        });
        if old != self.form { self.clear_documents(); self.status = "已切换问卷，请重新选择图片。".into(); }
      });
      ui.hyperlink_to("查看目标问卷",self.form.url());ui.separator();
      ui.add_enabled_ui(!busy,|ui|{
       ui.collapsing("识别服务设置",|ui|{
        ui.label(format!("配置文件：{}",config::path().display()));
        ui.label("访问方式：deepseek_ocr 使用独立 OCR 接口；vision 使用视觉对话接口");
        egui::ComboBox::from_label("识别方式").selected_text(if self.config.mode == "deepseek_ocr" {"DeepSeek（OCR + 对话）"} else {"OpenAI 兼容视觉识别"}).show_ui(ui, |ui| {
            if ui.selectable_label(self.config.mode == "deepseek_ocr", "DeepSeek（OCR + 对话）").clicked() { self.config = config::Config { api_key: self.config.api_key.clone(), ..Default::default() }; }
            if ui.selectable_label(self.config.mode == "vision", "OpenAI 兼容视觉识别").clicked() { self.config.mode = "vision".into(); self.config.chat_base_url = "https://api.openai.com/v1".into(); self.config.model = "gpt-4o".into(); }
        });
        ui.label("API Key（保存后以明文写入本地配置文件）");ui.add(egui::TextEdit::singleline(&mut self.config.api_key).password(true));
        ui.label("独立 OCR 完整地址");ui.text_edit_singleline(&mut self.config.ocr_url);
        ui.label("OCR purpose");ui.text_edit_singleline(&mut self.config.purpose);
        ui.label("字段整理 / 视觉 API 基础地址（含 /v1）");ui.text_edit_singleline(&mut self.config.chat_base_url);
        ui.label("字段整理 / 视觉模型名称");ui.text_edit_singleline(&mut self.config.model);
        if ui.button("保存配置文件").clicked(){self.status=match self.config.save(){Ok(())=>"配置已保存".into(),Err(e)=>format!("保存失败：{e}")};}
        if ui.button("重新读取配置文件").clicked(){match config::Config::load(){Ok(c)=>{self.config=c;self.status="配置已重新读取".into();},Err(e)=>self.status=format!("读取失败：{e}")};}
       });
       ui.add_space(10.0);
       ui.label(format!("此问卷至少需要 {} 页资料，支持图片和 PDF", self.form.image_count()));
       if self.form == forms::FormKind::Paper { ui.label("请选择同一笔报销的科研处与财务系统资料，可分次拖入。"); }
       if ui.button("选择图片 / PDF…").clicked() {
          if let Some(paths) = rfd::FileDialog::new().add_filter("报销资料", &["png","jpg","jpeg","webp","heic","heif","pdf"]).pick_files() { self.import(paths, false); }
       }
       if ui.button("清空资料").clicked() { self.clear_documents(); self.status = "已清空，请选择或拖入资料。".into(); }
       for p in &self.images {ui.label(p.display().to_string());}
       if ui.button("识别图片").clicked(){
        if self.pages.len() < self.form.image_count(){self.status=format!("请先导入至少 {} 页资料",self.form.image_count());}
        else if let Err(e)=self.config.validate(){self.status=e.to_string();}
        else {let(p,c,f)=(self.pages.clone(),self.config.clone(),self.form);let(tx,rx)=mpsc::channel();self.pending=Some(rx);self.status="正在识别，请稍候…".into();std::thread::spawn(move||{let _=tx.send(vision::recognize(&p,f,&c).map(Outcome::Recognized).map_err(|e|e.to_string()));});}
       }
      });
      ui.separator();
      ui.columns(2, |columns| {
      let preview = &mut columns[0];
      let mut preview_frame = egui::Frame::group(preview.style());
      if hovering_files { preview_frame.stroke = egui::Stroke::new(2.0, preview.visuals().selection.stroke.color); }
      preview_frame.show(preview, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width().max(1.0), 360.0));
        ui.label("资料预览 · 可将图片或 PDF 拖入窗口导入");
        if hovering_files { ui.colored_label(ui.visuals().selection.stroke.color, if busy {"正在处理任务，请稍后再拖入"} else {"松开鼠标即可导入文件"}); }
        ui.small("支持分次拖入；点击识别后发送至配置的服务。PDF 仅预览首页，识别包含全部页面。");
        if self.previews.is_empty() { ui.label("暂无资料"); }
        for (index, texture) in &self.previews {
            let page = &self.pages[*index];
            ui.label(&page.label);
            ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(ui.available_width(), ui.available_width() * texture.size_vec2().y / texture.size_vec2().x)));
        }
      });
      let ui = &mut columns[1];
      ui.label("核对与修改");
      ui.add_enabled_ui(!busy,|ui|{
       ui.collapsing("本地预设文件", |ui| {
           ui.label(presets::path().display().to_string());
           if ui.button("重新读取预设").clicked() {
               match presets::Presets::load(&presets::path()) {
                   Ok(p) => {self.presets = Some(p); self.status = "预设已重新读取。".into();}
                   Err(e) => { self.presets = None; self.status = format!("读取预设失败：{e:#}"); }
               }
           }
       });
       for(i,label)in self.form.labels().iter().enumerate(){
           let owner = self.form == forms::FormKind::Wuda;
           if owner && i == 0 { self.preset_selector(ui, true); }
           if i == self.form.phone_index() - 1 { self.preset_selector(ui, false); }
           ui.label(*label);
           ui.add(egui::TextEdit::singleline(&mut self.values[i]).desired_width(f32::INFINITY));
           if owner && i == 1 && ui.add_enabled(self.presets.is_some(), egui::Button::new("保存为负责人预设（同名更新）")).clicked() { self.save_preset(true); }
           if i == self.form.phone_index() && ui.add_enabled(self.presets.is_some(), egui::Button::new("保存为经办人预设（同名更新）")).clicked() { self.save_preset(false); }
       }
       ui.add_space(12.0);
       if ui.button("确认以上信息，打开 Chrome 并自动填写").clicked(){
        self.start_fill();
       }
       if self.status.starts_with("未打开 Chrome：") || self.status.starts_with("操作失败：") { ui.colored_label(egui::Color32::RED, &self.status); }

      });
      });
    });});
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.browser_sessions.close_all();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.update_ui(ctx);
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "报销单助手",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1180.0, 860.0])
                .with_drag_and_drop(true)
                .with_icon(
                    eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png"))
                        .expect("valid app icon"),
                ),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut fonts = egui::FontDefinitions::default();
            for p in [
                "/System/Library/Fonts/PingFang.ttc",
                "/System/Library/Fonts/STHeiti Light.ttc",
                "C:\\Windows\\Fonts\\msyh.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ] {
                if let Ok(bytes) = std::fs::read(p) {
                    fonts
                        .font_data
                        .insert("cjk".into(), egui::FontData::from_owned(bytes).into());
                    fonts
                        .families
                        .get_mut(&egui::FontFamily::Proportional)
                        .unwrap()
                        .insert(0, "cjk".into());
                    break;
                }
            }
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(App::default()))
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_file_drops_work_without_current_pointer_coordinates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("receipt.png");
        image::RgbImage::from_pixel(8, 8, image::Rgb([255, 255, 255]))
            .save(&path)
            .unwrap();
        // A native drag may have no pointer event, PointerGone, or an old cursor
        // position outside the preview. None should prevent a real file drop.
        for events in [
            vec![],
            vec![egui::Event::PointerGone],
            vec![egui::Event::PointerMoved(egui::pos2(1170.0, 10.0))],
        ] {
            let ctx = egui::Context::default();
            let mut app = App {
                images: Vec::new(),
                previews: Vec::new(),
                form: Default::default(),
                values: Default::default(),
                config: Default::default(),
                status: String::new(),
                pending: None,
                pages: Default::default(),
                presets: Some(Default::default()),
                browser_sessions: Default::default(),
            };
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1180.0, 860.0),
                    )),
                    events,
                    dropped_files: vec![egui::DroppedFile {
                        path: Some(path.clone()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                |ctx| app.update_ui(ctx),
            );
            let outcome = app
                .pending
                .take()
                .expect("native drop should start import")
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
                .unwrap();
            match outcome {
                Outcome::Imported(paths, pages) => {
                    assert_eq!(paths, vec![path.clone()]);
                    assert_eq!(pages.len(), 1);
                }
                _ => panic!("expected import"),
            }
        }
    }
    #[test]
    fn incomplete_fields_explain_why_chrome_did_not_open() {
        let mut app = App {
            images: Vec::new(),
            previews: Vec::new(),
            form: Default::default(),
            values: [
                "负责人",
                "",
                "00123",
                "100",
                "试剂",
                "经办人",
                "13800138000",
            ]
            .map(String::from),
            config: Default::default(),
            status: String::new(),
            pending: None,
            pages: Default::default(),
            presets: Some(Default::default()),
            browser_sessions: Default::default(),
        };
        app.start_fill();
        assert!(app.pending.is_none());
        assert_eq!(app.status, "未打开 Chrome：请补充：负责人科室");
    }
    #[test]
    fn paper_validation() {
        let mut v = [
            "0012",
            "张三、李四",
            "王五",
            "20000",
            "赵六",
            "13800138000",
            "000987",
        ]
        .map(String::from);
        assert!(validate(forms::FormKind::Paper, &v).is_ok());
        v[3] = "20000.01".into();
        assert!(validate(forms::FormKind::Paper, &v).is_err());
        v[3] = "100".into();
        v[0] = "非数字".into();
        assert!(validate(forms::FormKind::Paper, &v).is_err());
        v[0] = "0012".into();
        v[5] = "123".into();
        assert!(validate(forms::FormKind::Paper, &v).is_err());
    }
    #[test]
    fn validation() {
        let mut v = [
            "张三",
            "医学部",
            "001234",
            "12.50",
            "试剂",
            "李四",
            "13800138000",
        ]
        .map(String::from);
        assert!(validate(forms::FormKind::Wuda, &v).is_ok());
        v[3] = "NaN".into();
        assert!(validate(forms::FormKind::Wuda, &v).is_err());
        v[3] = "12.5".into();
        v[6] = "1380013800x".into();
        assert!(validate(forms::FormKind::Wuda, &v).is_err());
        v[6] = "13800138000".into();
        v[0].clear();
        assert!(validate(forms::FormKind::Wuda, &v).is_err());
    }
}
