# 武大报销单助手

Rust 桌面应用：图片导入 → OCR → 整理 7 个报销字段 → 人工核对 → Chrome 自动填写。目标为 https://v.wjx.cn/vm/PpEfY67.aspx，提交由用户手动完成。

## 配置文件

编辑项目根目录的 `config.json`，填写 `api_key`。这个文件已加入 `.gitignore`；`config.example.json` 是不含密钥的模板。首次启动缺少配置时自动生成默认文件。配置路径固定为编译时项目根目录，界面会显示完整路径。

```json
{
  "mode": "deepseek_ocr",
  "api_key": "你的 DeepSeek API Key",
  "ocr_url": "https://api.deepseek.com/v1/tools/ocr",
  "purpose": "text_recognition",
  "chat_base_url": "https://api.deepseek.com/v1",
  "model": "deepseek-chat"
}
```

- `mode`：`deepseek_ocr` 先调用独立 OCR 接口，再调用文本模型整理字段；`vision` 直接使用支持图片输入的 OpenAI 兼容对话接口。
- `ocr_url`：独立 OCR 的完整地址，直接使用，不拼接路径。
- `purpose`：`text_recognition` 或 `rich_layout_recognition`。
- `chat_base_url`：字段整理接口的基础地址，程序拼接 `/chat/completions`。
- `model`：字段整理模型名称，与 OCR 接口无关。
- `api_key`：以 Bearer 认证用于上述两个接口。保存在本机明文配置中，不要分享该文件。macOS 新建文件权限为仅当前用户读写。

DeepSeek OCR 以 multipart/form-data 发送 `file`（含文件名）与 `purpose`，不发送 `model`。检查 HTTP 错误、响应中的 `error` 和逐页 `finish_reason` 后，将 `pages[].text` 发给对话模型提取问卷字段。OCR 和文本模型分别计费。

修改文件后重启应用，或在「识别服务设置」点击「重新读取配置文件」。界面修改也可点击「保存配置文件」。不再读取旧的 OCR_* / OPENAI_* 环境变量。

## 运行

安装 Rust 和 Google Chrome，在项目目录执行：

```sh
cargo run --release
```

1. 配置密钥，选择 PNG、JPEG、WebP 或 HEIC 图片。
2. 勾选允许发送图片，点击识别。macOS HEIC 自动转为临时 PNG，读取后删除转换副本。
3. 核对并补齐 7 个字段，也可以跳过识别直接手动录入。
4. 自动填写后，在独立 Chrome 窗口核对并手动提交。

识别优先读取主管人、经办人签字及经办人旁的电话，避免混用顶部操作人；单位不自动当作科室。预约单号保留前导零，金额去除千分位逗号。手写字和 OCR 丢失的位置关系可能导致错误，必须人工核对。

程序不处理验证码、不自动提交。题目变化会在填写前报错。每次填表启动独立 Chrome 配置目录，提交后关闭浏览器；敏感缓存可清理系统临时目录中的 `auto-reimburse-*` 文件夹。Windows / Linux 的非常见 Chrome 安装路径需修改 `src/browser.rs`。HEIC 转换仅支持 macOS。

## 编译与测试

```sh
cargo fmt --check
cargo test --locked
cargo check --locked
```

`Blocking waiting for file lock on package cache` 表示另一个 Cargo 进程正在使用缓存。等待其完成，或在重复任务的终端按 Ctrl+C，保留一个 Cargo 任务即可，不要删除锁文件。首次编译需要下载和构建图形界面依赖。
