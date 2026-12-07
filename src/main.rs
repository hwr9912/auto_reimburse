mod browser;
mod config;
mod vision;
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};
const LABELS: [&str; 7] = [
    "项目负责人（主管人）姓名",
    "负责人科室",
    "预约单号 / 劳务费条码数字",
    "总金额（元）",
    "报销内容",
    "经办人姓名",
    "经办人手机号码",
];
enum Outcome {
    Recognized([String; 7]),
    Filled,
}
struct App {
    image: Option<PathBuf>,
    values: [String; 7],
    config: config::Config,
    status: String,
    pending: Option<Receiver<Result<Outcome, String>>>,
    consent: bool,
}
impl Default for App {
    fn default() -> Self {
        let loaded = config::Config::load();
        let status = match &loaded {
            Ok(_) => "已读取 config.json，请选择图片。".into(),
            Err(e) => format!("配置加载失败：{e}；请修改后重新加载。"),
        };
        Self {
            image: None,
            values: Default::default(),
            config: loaded.unwrap_or_default(),
            status,
            pending: None,
            consent: false,
        }
    }
}
fn validate(values: &[String; 7]) -> Result<(), String> {
    for (i, v) in values.iter().enumerate() {
        if v.trim().is_empty() {
            return Err(format!("请补充：{}", LABELS[i]));
        }
    }
    let amount = values[3]
        .parse::<f64>()
        .map_err(|_| "总金额须为数字，如 1234.50".to_string())?;
    if !amount.is_finite() || amount <= 0.0 {
        return Err("总金额须大于零".into());
    }
    if values[6].len() != 11
        || !values[6].starts_with('1')
        || !values[6].bytes().all(|b| b.is_ascii_digit())
    {
        return Err("请填写 11 位手机号码".into());
    }
    Ok(())
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    match result {
                        Ok(Outcome::Recognized(v)) => {
                            self.values = v;
                            self.status = "识别完成，请逐项核对；空白项需要手动补充。".into();
                        }
                        Ok(Outcome::Filled) => {
                            self.status =
                                "已填入 Chrome 并校验字段。请在浏览器核对，然后手动提交。".into()
                        }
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
        let busy = self.pending.is_some();
        egui::CentralPanel::default().show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{
      ui.heading("报销单 → 问卷星");
      ui.label("武大报销单登记 · 图片识别 / 人工校对 / 自动填写");
      ui.hyperlink_to("查看目标问卷",browser::URL);ui.separator();
      ui.add_enabled_ui(!busy,|ui|{
       ui.collapsing("识别服务设置",|ui|{
        ui.label(format!("配置文件：{}",config::path().display()));
        ui.label("访问方式：deepseek_ocr 使用独立 OCR 接口；vision 使用视觉对话接口");
        ui.text_edit_singleline(&mut self.config.mode);
        ui.label("API Key（保存后以明文写入本地配置文件）");ui.add(egui::TextEdit::singleline(&mut self.config.api_key).password(true));
        ui.label("独立 OCR 完整地址");ui.text_edit_singleline(&mut self.config.ocr_url);
        ui.label("OCR purpose");ui.text_edit_singleline(&mut self.config.purpose);
        ui.label("字段整理 / 视觉 API 基础地址（含 /v1）");ui.text_edit_singleline(&mut self.config.chat_base_url);
        ui.label("字段整理 / 视觉模型名称");ui.text_edit_singleline(&mut self.config.model);
        if ui.button("保存配置文件").clicked(){self.status=match self.config.save(){Ok(())=>"配置已保存".into(),Err(e)=>format!("保存失败：{e}")};}
        if ui.button("重新读取配置文件").clicked(){match config::Config::load(){Ok(c)=>{self.config=c;self.status="配置已重新读取".into();},Err(e)=>self.status=format!("读取失败：{e}")};}
       });
       ui.add_space(10.0);
       if ui.button("选择报销单图片…").clicked(){if let Some(p)=rfd::FileDialog::new().add_filter("图片",&["png","jpg","jpeg","webp","heic","heif"]).pick_file(){self.image=Some(p);self.status="图片已选择，可以开始识别。".into();}}
       if let Some(p)=&self.image {ui.label(p.display().to_string());}
       ui.checkbox(&mut self.consent,"允许将所选图片发送至上方配置的识别服务");
       if ui.button("识别图片").clicked(){
        if self.image.is_none(){self.status="请先选择图片".into();}
        else if !self.consent {self.status="识别需要勾选图片发送授权".into();}
        else if let Err(e)=self.config.validate(){self.status=e.to_string();}
        else {let(p,c)=(self.image.clone().unwrap(),self.config.clone());let(tx,rx)=mpsc::channel();self.pending=Some(rx);self.status="正在识别，请稍候…".into();std::thread::spawn(move||{let _=tx.send(vision::recognize(&p,&c).map(Outcome::Recognized).map_err(|e|e.to_string()));});}
       }
      });
      ui.separator();ui.label("核对与修改");
      ui.add_enabled_ui(!busy,|ui|{
       for(i,label)in LABELS.iter().enumerate(){ui.label(*label);ui.add(egui::TextEdit::singleline(&mut self.values[i]).desired_width(f32::INFINITY));}
       ui.add_space(12.0);
       if ui.button("确认以上信息，打开 Chrome 并自动填写").clicked(){
        self.values.iter_mut().for_each(|v|*v=v.trim().to_string());
        if let Err(e)=validate(&self.values){self.status=e;}else{let v=self.values.clone();let(tx,rx)=mpsc::channel();self.pending=Some(rx);self.status="正在打开 Chrome 并填写问卷…".into();std::thread::spawn(move||{let _=tx.send(browser::fill(&v).map(|_|Outcome::Filled).map_err(|e|e.to_string()));});}
       }
      });
      ui.add_space(10.0);if busy{ui.spinner();}ui.label(&self.status);
      ui.small("程序仅填写，不点击提交。每次使用独立 Chrome 窗口，请在提交后关闭。验证码需人工完成。");
    });});
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "武大报销单助手",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([720.0, 820.0]),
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
        assert!(validate(&v).is_ok());
        v[3] = "NaN".into();
        assert!(validate(&v).is_err());
        v[3] = "12.5".into();
        v[6] = "1380013800x".into();
        assert!(validate(&v).is_err());
        v[6] = "13800138000".into();
        v[0].clear();
        assert!(validate(&v).is_err());
    }
}
