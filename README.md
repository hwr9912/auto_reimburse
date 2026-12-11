# 报销单填写助手

Rust 桌面应用：导入报销资料图片或 PDF，识别并整理问卷字段，在左侧图片预览、右侧填写框中人工核对，最后通过 Chrome 自动填写问卷星。

程序只填写，不自动提交；也支持跳过识别，直接手动录入。

## 支持的报销门类

| 报销门类 | 问卷 | 每笔报销所需资料 | 支持状态 |
| --- | --- | --- | --- |
| 武大报销单登记 | [打开问卷](https://v.wjx.cn/vm/PpEfY67.aspx) | 至少 1 页 | 已支持 |
| 论文报销登记 | [打开问卷](https://v.wjx.cn/vm/YmuukWE.aspx) | 至少 2 页 | 已支持 |
| 人民医院报销单登记 | [打开问卷](https://www.wjx.top/vm/hjAOVJF.aspx) | 1 张 | 暂不接入 |

两类已支持的问卷各有 7 个字段：

| 字段顺序 | 武大报销单登记 | 论文报销登记 |
| --- | --- | --- |
| 1 | 项目负责人（主管人）姓名 | 科研处报销信息序号 |
| 2 | 负责人科室 | 所有第一作者姓名 |
| 3 | 预约单号 / 劳务费条码数字 | 所有通讯作者姓名 |
| 4 | 总金额（元） | 实际报销金额（元，上限 20000） |
| 5 | 经费报销内容 | 经办人姓名 |
| 6 | 经办人姓名 | 经办人联系电话 |
| 7 | 经办人手机号码 | 财务系统版面费报销单单据号 |

论文报销需选择**同一笔报销**的科研处资料和财务系统资料，上传顺序不限。可以导入两张图片，也可以导入包含这些资料的多页 PDF，或混合导入图片与 PDF。

## 快速开始

安装 Rust 和 Google Chrome，在项目根目录运行：

```sh
cargo run --release
```

首次编译需要下载和构建图形界面依赖。进入应用后：

1. 选择报销门类。在「识别服务设置」中选择识别方式，填写 API Key、服务地址和模型。
2. 点击「选择图片 / PDF…」，或将本地文件拖入应用窗口（包括左侧资料预览框）。拖入时预览框会高亮并提示松开鼠标。拖放支持分次追加，文件选择按钮会替换当前资料；可点击「清空资料」重新开始。
3. 确认导入的资料页数和预览后，点击「识别图片」，将资料发送到配置的服务。
4. 对照左侧图片，在右侧核对、修改并补齐 7 个字段。
5. 点击确认并自动填写。程序会同时勾选页面中的「我已阅读并同意《填答者协议》和《隐私条款》」选项（如有）；在独立 Chrome 窗口中再次核对，然后手动提交。

切换问卷会清空已选图片和填写内容。程序不处理验证码，遇到验证码需在浏览器中手动完成。

支持 PNG、JPEG、WebP、HEIC / HEIF 和 PDF。每次最多导入 12 页，每个原始文件最多 40 MB，每页识别图片最多 20 MB。PDF 在本地逐页转换；加密或损坏的 PDF 会提示导入失败，原有资料保留。

PDF 在 Windows、Linux、macOS 上统一使用 **Poppler**（`pdfinfo` 和 `pdftoppm`）转换。每个 PDF **仅显示首页图片预览**，识别仍包含全部页面，避免遗漏后续页的信息。

开发运行时可安装 Poppler 并加入 PATH：macOS 使用 `brew install poppler`，Linux 使用系统包管理器安装 `poppler-utils`，Windows 安装 Poppler 后将工具目录加入 PATH。

分发应用时，可将对应平台的 Poppler 工具及其依赖库随包提供，程序依次查找：可执行文件所在目录、其下的 `tools/`、`poppler/bin/`，最后使用 PATH。macOS 还会检查 Homebrew 常用目录。Windows 自动使用 `.exe` 后缀，并在转换时隐藏控制台窗口。只复制两个可执行文件可能缺少运行依赖，打包时需包含依赖库并遵守所用发行包的许可证。

当前仅在 macOS 环境执行了编译和测试，Windows / Linux 的安装包及真实拖放行为仍需在对应系统验证。

HEIC / HEIF 自动转换仅支持 macOS，转换产生的临时 PNG 在读取后删除；其他系统请先自行转换图片格式。

### macOS 双击启动（不弹终端）

直接双击裸可执行文件 `target/release/auto_reimburse` 时，Finder 会通过终端启动它。要像普通桌面应用一样打开，先在项目目录打包：

```sh
./scripts/package-macos.sh
```

然后在 Finder 中双击 `target/release/报销单助手.app`，即可直接进入界面。代码更新后重新运行打包脚本即可。脚本使用本机临时签名，供本地使用，尚未完成面向其他电脑分发所需的签名和公证；PDF 工具仍需按下方说明安装。


## 发布到 GitHub Release

macOS 的 `.app` 是目录包，不能直接作为单个 Release 附件上传。运行 `./scripts/package-macos.sh` 会同时生成带图标的应用和 ZIP 压缩包：

```text
target/release/报销单助手.app
target/releases/auto-reimburse-v0.1.0-macos-arm64.zip
target/releases/auto-reimburse-v0.1.0-macos-arm64.zip.sha256
```

文件名会使用当前构建机器的架构；`arm64` 适用于 Apple Silicon，`x86_64` 适用于 Intel Mac，当前脚本不生成通用二进制。收件人不需要安装 Rust，但需安装 Google Chrome；PDF 功能还需 Poppler。

1. 打开仓库的 **Releases → Draft a new release**，选择与构建代码对应的标签并填写版本说明。
2. 在 **Attach binaries…** 附件区域上传生成的 `.zip` 和 `.sha256`，不要拖入 `.app` 目录，也不要把安装包上传到说明文字编辑框。
3. 检查附件后发布。用户下载 ZIP、解压并把 `.app` 移入「应用程序」即可。

当前安装包使用本机临时签名，未做 Developer ID 签名与 Apple 公证。在其他 Mac 上可能需要通过系统「隐私与安全性」确认打开；面向公众稳定分发前应完成正式签名和公证。Windows / Linux 需要在对应平台另外构建、打包，不能将 macOS 包用于其他系统。

图标源文件在 [assets/app-icon.png](assets/app-icon.png)，macOS 图标由 `scripts/build-macos-icon.sh` 生成；窗口图标也使用同一资源。

## 常用人员预设

右侧填写区支持两组下拉预设，并保留手动编辑：

- **负责人**：姓名与科室成对保存、选择，仅用于武大问卷。
- **经办人**：姓名与手机号成对保存、选择，武大和论文问卷共用。

先填写两个字段，再点击对应的「保存为…预设」按钮；之后从下拉框选择即可同时填入这两个字段。同名记录再次保存会更新原记录，识别结果不会自动写入预设文件。建议先识别，再选择需要使用的预设。

预设保存在与 `config.json` 同目录的 `presets.json`，已加入 `.gitignore`。首次保存时创建文件，重启后自动读取；也可以手动编辑 JSON，再展开「本地预设文件」点击「重新读取预设」。文件格式错误时会提示修复，不会用空数据覆盖原文件。[presets.example.json](presets.example.json) 提供了格式示例：

```json
{
  "owners": [
    { "name": "示例负责人", "department": "示例科室" }
  ],
  "handlers": [
    { "name": "示例经办人", "phone": "13800138000" }
  ]
}
```

要删除某条预设，可在 JSON 对应数组中移除该记录，再重新读取。

## 识别服务配置

配置保存在当前用户的配置目录，首次启动缺少 `config.json` 时自动生成 DeepSeek 默认配置。[config.example.json](config.example.json) 是不含密钥的模板。

可以在界面编辑后点击「保存配置文件」，也可以直接修改文件，再点击「重新读取配置文件」或重启应用。界面会显示完整路径；程序不读取旧的 `OCR_*` / `OPENAI_*` 环境变量。

配置目录：

| 系统 | 默认位置 |
| --- | --- |
| macOS | `~/Library/Application Support/auto_reimburse/` |
| Windows | `%LOCALAPPDATA%/auto_reimburse/`（缺失时使用 `%APPDATA%`） |
| Linux | `$XDG_CONFIG_HOME/auto_reimburse/`，未设置时为 `~/.config/auto_reimburse/` |

`presets.json` 也保存在此目录。新目录中尚无配置时，会尝试迁移仍存在的旧项目根目录配置，已有用户配置不会被覆盖。Release 安装包不包含任何个人密钥、人员预设或票据样本。

### DeepSeek：独立 OCR + 字段整理（默认）

逐页调用独立 OCR 接口，再通过兼容 OpenAI 的对话接口联合整理字段。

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

### OpenAI 兼容视觉识别

直接向支持图片输入的 OpenAI 兼容对话接口发送图片。论文资料的所有页面一起发送；视觉模式无需配置 `ocr_url` 和 `purpose`。

```json
{
  "mode": "vision",
  "api_key": "你的 API Key",
  "chat_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o"
}
```

使用其他兼容服务时，修改 `chat_base_url` 和 `model`，并确认所选模型支持图片输入。

### 配置字段

| 字段 | 说明 |
| --- | --- |
| `mode` | `deepseek_ocr` 或 `vision` |
| `api_key` | Bearer 认证密钥；DeepSeek 模式的两个接口共用此密钥 |
| `chat_base_url` | 对话接口基础地址，程序会拼接 `/chat/completions` |
| `model` | 字段整理或视觉识别模型名称，与独立 OCR 接口无关 |
| `ocr_url` | 独立 OCR 完整地址，直接使用，不再拼接路径；仅 DeepSeek 模式使用 |
| `purpose` | `text_recognition` 或 `rich_layout_recognition`；仅 DeepSeek 模式使用 |

独立 OCR 请求通过 multipart/form-data 发送 `file` 和 `purpose`，不发送 `model`；程序检查响应后，将 `pages[].text` 交给对话模型。OCR 与对话模型调用分别计费。

`config.json` 已加入 `.gitignore`，密钥以明文保存在本机，请勿分享该文件。macOS 新建配置文件的权限为仅当前用户读写。

## 示例图片

示例目录以 [examples/AGENTS.md](examples/AGENTS.md) 为准：

| 目录 | 用途 |
| --- | --- |
| [examples/whu/](examples/whu/) | 武大报销单格式样本 |
| [examples/paper/](examples/paper/) | 论文报销单格式样本 |

**这些示例不属于同一个报销项目**，仅用于核对单据格式和字段位置，不得互相补全姓名、电话、金额或编号。应用不会自动读取或上传目录中的图片，需要通过文件选择器导入。

- `whu/IMG_2913.JPG` 同框包含两张单据，建议先裁切成单张再导入，避免混用预约单号。
- `paper/IMG_3025.HEIC` 展示科研处 SCI 版面费表格式。
- `paper/IMG_3024.HEIC` 展示财务系统表格式，左上角单据号跨行时需拼接完整。

含个人信息的图片请脱敏后再提交到版本库。

## 人工核对与使用限制

识别后重点核对以下内容：

- **姓名与电话**：武大单据优先读取主管人、经办人的手写签名及经办人旁的电话，避免使用顶部操作人信息。印刷姓名与手写签名不一致时，不应跨姓名套用电话。
- **科室**：单位名称（如“临床一院”）不等于具体科室；图片中缺失的科室需要手动补充。
- **编号**：预约单号保留前导零。论文的科研处序号、报销单号和财务系统单据号不能混用。
- **金额**：去除千分位逗号和货币符号，避免误用不含税金额；论文实际报销金额不得超过 20000 元。

手写字、图片遮挡及 OCR 丢失的位置关系都可能造成识别错误，自动填写前必须人工核对。问卷题目与预期不符时，程序会在填写前报错。

每次自动填写都会使用独立的 Chrome 配置目录。关闭助手时，会一并关闭本次运行中由助手启动的所有 Chrome 会话，不影响你自己打开的 Chrome。需要清理浏览器缓存时，可删除系统临时目录中的 `auto-reimburse-*` 文件夹。

关闭助手窗口会先关闭它启动的独立 Chrome 会话，再退出助手。只跟踪助手创建的进程与独立调试端口，不按进程名称批量结束 Chrome；即使正在启动或填写，也会纳入退出清理。通过终端运行时，重新出现命令提示符表示助手已经退出；Chrome 更新器可能短暂继续后台运行。程序启动 Chrome 时已隔离标准输入和日志输出，避免后台日志继续刷入原终端。

Windows / Linux 若使用非常见的 Chrome 安装路径，需要修改 [src/browser.rs](src/browser.rs) 中的路径。

## 点击自动填写后没有打开 Chrome

先查看窗口底部固定显示的状态提示，以及填写按钮旁的错误信息：

- `未打开 Chrome：请补充：…`：有必填字段为空，补齐后再点击。图片中未出现的科室不会自动推断，需要手动填写。
- 金额、电话或科研处序号校验错误：按提示修正后再点击。
- `无法启动 Chrome`：检查提示中的安装路径与执行权限。
- Chrome 已打开但等待问卷超时：检查网络、问卷页面和验证码。程序连接本地调试端口时不经过 HTTP 代理。

## 开发与检查

```sh
cargo fmt --check
cargo test --locked
cargo check --locked
```

安装 Poppler 后可另外运行 PDF 导入测试（默认测试会跳过此项）：

```sh
cargo test --locked pdf_import -- --ignored
```

若出现 `Blocking waiting for file lock on package cache`，表示另一个 Cargo 进程正在使用缓存。等待其完成，或在重复任务的终端按 Ctrl+C，保留一个 Cargo 任务即可，不要删除锁文件。
