# kite-ext-color

Kite 的**色彩编码转换与查看器**扩展，同时是**创建新 Kite 扩展的模板仓库**：Rust + CPUI 纯 CPU 立即模式渲染（kite-sdk 0.3 / 插件 ABI v1），无 WebView、无 GPU。当前版本 **0.2.3**，面向 Kite v0.4.0。
点击页面右上方的 **Use this template** 即可基于它创建自己的扩展仓库，无需复制 Kite 主仓库。

![色彩工作台截图](docs/screenshot.png)

> 想让任意 AI Agent 帮你完成一个新扩展？把 [GUIDE.md](https://kite-official.github.io/GUIDE.md) 交给它即可从零创建、联调并上架扩展商店。

## 扩展功能（关键字 `color`）

在 Kite 搜索框输入 `color`（也可直接在后面带初始颜色：`color #ff8800`、`color rgb(255, 136, 0)`；进入插件时解析一次），按 **Enter** 或点击搜索结果进入色彩工作台；仅输入不会自动进入。进入后宿主只保留顶部的扩展标签头（名称、关键字、`×`、`Esc` 返回搜索、设置），**没有宿主搜索参数输入行**：按 `Esc` 或点击标签头的 `×` 返回搜索，按 `Ctrl+D` 由宿主分离为独立窗口（标题栏下直接是插件界面，没有搜索框）。ABI v1 的插件清单只有一个主关键字，旧版的多关键字别名（`colour`、`颜色`、`取色`、`ys` 等）不再注册为独立命令，请统一使用 `color`。

- 大块实时预览当前颜色，自动选择可读性更好的深色/浅色文字，并显示与白字/黑字的 WCAG 对比度；
- `HEX` / `RGB` / `HSL` / `HSV` / `CMYK` 五种编码同步换算，**点击任意一行即可复制**对应色值（宿主写入剪贴板并弹出提示，该行短暂高亮并显示「已复制」）；
- `R / G / B` 通道 `−8 / +8` 微调（与旧版一致的 22px「−」/「+」圆角小方钮），随时观察编码变化；
- 右上角无图标 **随机配色** 胶囊按钮生成协调的随机色；
- 16 色预设色板，点击色块快速切换（当前色带 1px 白色内描边高亮，悬浮时描边变亮；浅色主题改用墨色内描边）；
- **自定义 HEX** 输入框（在旧版基础上追加在色板下方，不改变原有色板与详情栏的排列）：输入 `#RRGGBB`、`#RGB`、`RRGGBB` 或 `rgb(r, g, b)` 后按回车或点「应用」；无法识别的输入会给出错误提示；
- **视觉对齐旧版 GPUI 扩展**：28px 标题行（10px 圆点 + 13.5px 半粗标题 + 暗色格式说明 + 「随机配色」胶囊）、228px 宽 / 18 圆角预览卡、5 行 44px 编码卡片（行距 8px，暗色标签 / 等宽值 / 暗色「复制」）、40px 高的 RGB 微调行与 1px 内描边色板；深色主题沿用旧 Kite 配色（`#7C9CFF`、`#22D3EE` 等），浅色主题自动改用主题色与更深的强调色。
- 深色 / 浅色主题自适应，适配主窗口预览与分离窗口。

## 与旧版的差异与已知限制

- ABI v1 下只注册一个关键字 `color`（旧版多关键字别名见上）；界面按旧版 GPUI 色彩工作台还原，底层改为 CPUI 纯 CPU 即时渲染。
- 在旧版基础上追加了「自定义 HEX」输入框；不提供屏幕取色器、透明度（Alpha）或历史记录。

## 兼容性与安装

- **宿主**：Kite **v0.4.0** 及以上（Windows x64 MSVC）；
- **依赖与 ABI**：`kite-sdk` 0.3（Kite 插件 ABI v1：`Plugin` trait + `export_plugin!`，DLL 导出 `kite_plugin_*` 六个必选符号 + 可选 `kite_plugin_metadata` 元数据导出，并在加载时校验 ABI = 1 与 CPUI `0.4.2` 精确匹配）、`cpui = "=0.4.2"`；
- **当前版本**：**0.2.3**。旧版 GPUI 协议（`kite_extension_entry_v1`）的 DLL 无法在 Kite v0.4.0 中运行，需要用本仓库重新构建的 DLL 替换。

从本仓库的 [Releases](https://github.com/kite-official/kite-ext-color/releases) 下载 **v0.2.3**（或更新的 0.2.x）的
`kite-ext-color-windows-x64.zip`，解压得到 `kite_ext_color.dll`：

- 放到 `%APPDATA%\Kite\extensions\`（推荐；也可以在「设置 → 扩展管理」中查看，或把 zip / DLL 拖到 Kite 窗口上安装）；
- 或放到 `kite.exe` 同级的 `extensions\` 目录（`kite_ext_*.dll` 也可直接放在 `kite.exe` 旁边）；
- 或设置环境变量 `KITE_PLUGIN_DIR` 指向 DLL 所在目录（设置后宿主只扫描该目录，适合本地开发与自动化测试）。

> `v0.2.1` 及更早的 Release 是旧版 GPUI 协议包，不能在 Kite v0.4.0 中加载；本版特意升到 **0.2.3** 以区分旧包，请认准 `v0.2.3` 或更新的 0.2.x。

重启/打开 Kite，在搜索框输入 `color` 后按 **Enter** 或点击结果打开「色彩转换」扩展。

## 用它创建新扩展（模板说明）

1. 点击 **Use this template** 创建新仓库（例如 `kite-ext-my-tool`），按 README 的「本地开发」把 Kite 主仓库检出为兄弟目录 `../kite`；
2. 修改 `Cargo.toml` 的 `[package] name`（决定输出 DLL 文件名，例如 `kite-ext-my-tool` → `kite_ext_my_tool.dll`）、`description` 与 `version`（模板自身当前为 `0.2.3`）；保留 `[lib] crate-type = ["cdylib"]`、`kite-sdk = { path = "../kite/crates/kite-sdk" }` 与 `cpui = "=0.4.2"`；
3. 重写 `src/lib.rs`，核心是 `Plugin` trait + `export_plugin!`：

```rust
use cpui::{IconName, Ui};
use kite_sdk::{HostApi, Plugin, PluginCtx, export_plugin};

struct MyPlugin {
    count: u32,
}

impl Plugin for MyPlugin {
    const ID: &'static str = "my-tool"; // 稳定唯一，小写
    const NAME: &'static str = "我的工具"; // 显示名称
    const KEYWORD: &'static str = "mytool"; // 唯一主关键字：小写 ASCII、无空格
    const DESCRIPTION: &'static str = "一句话描述，会出现在搜索结果与设置页";
    const VERSION: &'static str = "0.1.0";

    fn new(_host: &HostApi) -> Self {
        Self { count: 0 }
    }

    fn ui(&mut self, ui: &mut Ui<'_>, ctx: &mut PluginCtx<'_>) {
        ui.heading(format_args!("参数：{}", ctx.query()));
        if ui
            .button(format_args!("点了 {} 次", self.count))
            .primary()
            .clicked()
        {
            self.count += 1;
        }
        if ui.button("复制").icon(IconName::Copy).clicked() {
            ctx.copy_text("Hello from Kite");
        }
        if ui.button("关闭扩展").clicked() {
            ctx.close();
        }
    }
}

export_plugin!(MyPlugin);
```

4. 更新本 README、`docs/screenshot.png` 与 `.github/workflows/release.yml` 中的包名 / DLL 名；推送 `main` 会运行测试 / 构建并上传 artifact，推送 `v*` 标签（例如 `v0.1.0`）由 CI 打包并创建 Release。

### 新 SDK 的关键约定

- **即时模式**：`ui` 每帧调用一次，每次都重新声明完整界面；状态就是 `self` 上的普通字段，交互（`clicked()` / `changed()` / `submitted()`）直接读写字段。不要缓存控件或元素树。
- **宿主服务**（`PluginCtx`）：`query()` 返回关键字之后的文本（仅去掉前导空格）；`copy_text(text)` 复制文本并让宿主弹出提示；`notify(msg)` 弹 toast；`set_query(text)` 更新关键字后的查询文本（插件随后从 `ctx.query()` 读到新值）；`close()` 返回普通搜索；`hide()` 隐藏启动器。读剪贴板用 `ui.clipboard_text()`，打开链接用 `ctx.open_url(url)`。`ctx.host()` 可取原始 `HostApi`。
- **界面**：用 `ui.heading / ui.text / ui.button / ui.row / ui.column / ui.container(Style::…) / ui.text_input(&mut String) / ui.icon(IconName::…)` 等 CPUI 控件；自绘用 `ui.canvas(w, h).paint(|p| …)`（本仓库的色块、`kite-ext-focus` 的进度环都是例子）。`ui.theme()` 提供跟随启动器的颜色与尺寸。
- **定时 / 动画**：保存 `Instant` 截止时间，每帧用 `ui.request_repaint_after(Duration)` 预约下一次刷新（可参考 `kite-ext-focus` 的倒计时）；`ui.elapsed()` 也可用。
- **一个 DLL 一个插件、一个主关键字**：旧的 `commands` / `keywords` 多命令列表已取消。若想保留“别名”体验，只能在 `ui()` 里按 `ctx.query()` 自行分发；搜索框只会用 `KEYWORD` 唤起插件（带参数则写 `KEYWORD 参数`，按 Enter 或点击结果进入）。
- **导出**：`export_plugin!(MyPlugin);` 自动生成 `kite_plugin_abi_version` / `kite_plugin_cpui_version` / `kite_plugin_manifest` / `kite_plugin_create` / `kite_plugin_render` / `kite_plugin_destroy` 六个 C 符号；一个 DLL 只调用一次，不要手写这些 `#[unsafe(no_mangle)]` 函数。
- **Panic 隔离**：SDK 在 `create` / `render` 边界用 `catch_unwind` 捕获 panic；不要在 `[profile.release]` 里设置 `panic = "abort"`，也不要在 `Drop` 中 panic。
- **不再有 GPUI**：没有 `cx`、`cx.listener`、`cx.spawn`、`Extension` trait、`export_extension!` 或 `kite_extension_entry_v1`；输入、焦点、鼠标、IME 全部由 CPUI 控件与宿主处理。

## 为什么不再需要放进 Kite 工作区

旧版扩展基于 GPUI，必须与启动器在同一个 Cargo 工作区、用同一套 GPUI 对象模型 / 工具链 / profile 编译。新版插件是普通 `cdylib`：宿主只通过纯 C ABI 调用 `kite_plugin_*`，并校验 ABI = 1 与 `cpui` 版本精确等于 `0.4.2`；唯一跨边界的 Rust 类型 `cpui::Ui` 仅在 `render` 调用期间有效，SDK 负责还原引用与隔离 panic。因此扩展可以独立构建，只需：

- 使用与宿主兼容的 Rust 工具链与 Windows x64 MSVC 目标（CI 固定 `1.100.0-x86_64-pc-windows-msvc`）；
- 依赖 `cpui = "=0.4.2"`（不能用其他版本），并让 `kite-sdk` 0.3 来自同一份 Kite 源码（本仓库通过 `../kite/crates/kite-sdk` 路径依赖）；
- 产物是 `cdylib` 且调用一次 `export_plugin!`。

不需要 GPUI 工具链，也不需要把本仓库复制进 `kite/extensions/`。

## 本地开发

目录布局（`kite` 与扩展仓库是兄弟目录；`../kite/crates/kite-sdk` 由此解析）：

```text
kite-official/
├─ kite/               # Kite 主仓库，提供 crates/kite-sdk（0.3）与 cpui 0.4.2 版本约束
└─ kite-ext-color/     # 本仓库
```

```powershell
# 在 kite-ext-color 目录
cargo test --target-dir target
cargo build --release --target-dir target
# 产物：target\release\kite_ext_color.dll

# 本地预览（可选）：把 DLL 放到单独的插件目录，用 KITE_PLUGIN_DIR 指向它
$w = "$PWD\dev-preview"
New-Item -ItemType Directory -Force "$w\plugins", "$w\data" | Out-Null
Copy-Item target\release\kite_ext_color.dll "$w\plugins\"
$env:KITE_DATA_DIR = "$w\data"
$env:KITE_PLUGIN_DIR = "$w\plugins"
# 启动 kite.exe，在搜索框输入 color 后按 Enter / 点击结果
# 无窗口渲染：kite-preview.exe "$w\shot.bmp" --ext-keyword color --frames 4
# （kite-preview 可在 Kite 仓库用 cargo build --release -p kite-launcher --bin kite-preview 构建）
```

- 依赖固定 `cpui = "=0.4.2"`，必须与宿主使用的 CPUI 版本完全一致；建议使用与宿主兼容的 Rust 工具链（CI 固定 `1.100.0-x86_64-pc-windows-msvc`）与 Windows x64 MSVC 目标。
- 不要把 `target/` 提交进仓库（已在 `.gitignore` 中）；`Cargo.lock` 是本独立 crate 的依赖锁，建议随仓库提交。

## 目录结构

```text
Cargo.toml                      包名、cdylib 目标、kite-sdk 路径依赖（../kite/crates/kite-sdk）、cpui = "=0.4.2"
Cargo.lock                      独立 crate 的依赖锁
src/lib.rs                      颜色换算/解析 + CPUI 界面 + Plugin 实现 + export_plugin! + 单元测试
.github/workflows/release.yml   自包含的测试、构建、打包与发布工作流
docs/screenshot.png             界面预览（深色主题，CPUI 0.4.2 宿主）
README.md
```

## 测试

`cargo test --target-dir target`（11 个测试）覆盖纯逻辑：HEX/RGB 往返、HSL/HSV/CMYK 格式化、HSV 往返、WCAG 对比度、HEX / RGB / 查询参数解析、通道微调钳制、随机色范围、色板去重。预览渲染（`kite-preview`）用于确认界面与宿主 ABI 加载。

## CI 与发布

`.github/workflows/release.yml` 是自包含工作流：检出本仓库到 `extension/`，检出 `kite-official/kite`（`ref: main`，提供 `crates/kite-sdk` 0.3 / CPUI 0.4.2）到兄弟目录 `kite/`，用固定工具链 `1.100.0-x86_64-pc-windows-msvc` 运行 `cargo test --target-dir target` / `cargo build --release --target-dir target`，把 `kite_ext_color.dll` 打包为 `kite-ext-color-windows-x64.zip` 并上传 artifact。

- 推送 `main`、PR 或手动 `workflow_dispatch` 会运行测试 / 构建并上传 zip artifact；
- 推送 `v*` 标签时额外创建 / 更新 GitHub Release 并附带该 zip；
- Kite `v0.4.0` 打标签后可将工作流里的 `ref` 固定到该标签。

## 相关链接

- Kite 官网：<https://kite-official.github.io/>
- 扩展开发指南（GUIDE）：<https://kite-official.github.io/GUIDE.md>
- Kite 主仓库：<https://github.com/kite-official/kite>
- 本仓库 Releases：<https://github.com/kite-official/kite-ext-color/releases>

## 许可

MIT
