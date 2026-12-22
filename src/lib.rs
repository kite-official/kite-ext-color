//! Kite 扩展：色彩编码转换与查看器（kite-sdk 0.2 / CPUI 插件 ABI v1，也是新扩展模板）。
//!
//! 功能：
//! * 实时预览当前颜色，并给出与白字/黑字的 WCAG 对比度；
//! * HEX / RGB / HSL / HSV / CMYK 五种编码同步换算，点击任意一行复制；
//! * 自定义 HEX / rgb(...) 输入、R/G/B 通道 ±8 微调、随机配色、16 色预设色板；
//! * 支持从 `ctx.query()` 解析初始颜色（如 `color #ff8800`、`color rgb(255, 136, 0)`）。
//!
//! 这个仓库同时是「新扩展模板」：新扩展只需
//! 1. 改写 `Cargo.toml` 的包名与 `src/lib.rs` 的常量 / 界面；
//! 2. 实现 `kite_sdk::Plugin`（`ID` / `NAME` / `KEYWORD` / `DESCRIPTION` / `VERSION`、`new`、`ui`）；
//! 3. 用 `kite_sdk::export_plugin!(YourPlugin);` 导出 `kite_plugin_*` ABI v1 符号。
//!
//! 迁移自旧版 GPUI 扩展：状态全部是 `ColorPlugin` 上的普通字段，每帧用 CPUI 即时模式
//! 重新声明界面；不再需要 GPUI 实体、`cx`、监听器或异步任务。

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpui::{Color, CursorIcon, Rect, Sizing, Style, Theme, Ui};
use kite_sdk::{HostApi, Plugin, PluginCtx, export_plugin};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

const PALETTE: [u32; 16] = [
    0x7C9CFF, 0x22D3EE, 0x34D399, 0xFBBF24, 0xFB7185, 0xF472B6, 0xA78BFA, 0x60A5FA, 0x2DD4BF,
    0xF97316, 0xEF4444, 0x84CC16, 0x0EA5E9, 0x8B5CF6, 0xE2E8F0, 0x1E293B,
];

const START_COLOR: u32 = 0x7C9CFF;

/// 「已复制」高亮保留时长。
const COPY_NOTICE: Duration = Duration::from_millis(1600);

/// 预览与详情栏之间的间距。
const COLUMN_GAP: f32 = 14.0;
/// 预览色块宽度。
const PREVIEW_WIDTH: f32 = 228.0;

/// 旧版 `theme::white(alpha)`：深色主题叠白、浅色主题叠墨，保底可读。
fn overlay(theme: &Theme, alpha: u8) -> Color {
    if theme.is_dark() {
        Color::hex(0xFFFFFF).alpha(alpha as f32 / 255.0)
    } else {
        Color::hex(0x1B2440).alpha((alpha as f32 / 255.0) * 0.9)
    }
}

/// 旧版 `text_dim()`：标签、提示与「复制」等暗色说明文字。
fn dim(theme: &Theme) -> Color {
    if theme.is_dark() {
        Color::hex(0x5F6880)
    } else {
        Color::hex(0x8A93AA)
    }
}

/// 旧版 `text_muted()`：深色主题沿用旧 Kite 的 #8D96AD，浅色主题用主题次级文字色。
fn text_muted(theme: &Theme) -> Color {
    if theme.is_dark() {
        Color::hex(0x8D96AD)
    } else {
        theme.muted_foreground
    }
}

/// 旧版复制成功高亮色（青）；浅色主题换成更深的青色以保证对比度。
fn copy_highlight(theme: &Theme) -> Color {
    if theme.is_dark() {
        Color::hex(0x22D3EE)
    } else {
        Color::hex(0x0E7490)
    }
}

// ---------------------------------------------------------------------------
// Color model and conversions (pure logic, covered by `cargo test`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
        }
    }

    fn as_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }

    /// CPUI colour used for painting the preview and swatches.
    fn as_color(self) -> Color {
        Color::hex(self.as_u32())
    }

    fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    fn rgb_css(self) -> String {
        format!("rgb({}, {}, {})", self.r, self.g, self.b)
    }

    /// Returns `(hue 0..360, saturation 0..1, lightness 0..1)`.
    fn hsl(self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let l = (max + min) / 2.0;
        if delta <= 1e-6 {
            return (0.0, 0.0, l);
        }
        let s = delta / (1.0 - (2.0 * l - 1.0).abs());
        let h_raw = if (max - r).abs() < 1e-6 {
            ((g - b) / delta) % 6.0
        } else if (max - g).abs() < 1e-6 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        let h = (h_raw * 60.0 + 360.0) % 360.0;
        (h, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
    }

    fn hsl_css(self) -> String {
        let (h, s, l) = self.hsl();
        format!(
            "hsl({:.0}, {:.0}%, {:.0}%)",
            h.round() % 360.0,
            pct(s),
            pct(l)
        )
    }

    /// Returns `(hue 0..360, saturation 0..1, value 0..1)`.
    fn hsv(self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let v = max;
        if delta <= 1e-6 {
            return (0.0, 0.0, v);
        }
        let s = if max <= 1e-6 { 0.0 } else { delta / max };
        let h_raw = if (max - r).abs() < 1e-6 {
            ((g - b) / delta) % 6.0
        } else if (max - g).abs() < 1e-6 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        let h = (h_raw * 60.0 + 360.0) % 360.0;
        (h, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
    }

    fn hsv_css(self) -> String {
        let (h, s, v) = self.hsv();
        format!(
            "hsv({:.0}, {:.0}%, {:.0}%)",
            h.round() % 360.0,
            pct(s),
            pct(v)
        )
    }

    fn cmyk_css(self) -> String {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let k = 1.0 - max;
        let (c, m, y) = if k >= 1.0 - 1e-6 {
            (0.0, 0.0, 0.0)
        } else {
            (
                (1.0 - r - k) / (1.0 - k),
                (1.0 - g - k) / (1.0 - k),
                (1.0 - b - k) / (1.0 - k),
            )
        };
        format!(
            "cmyk({}%, {}%, {}%, {}%)",
            pct(c.clamp(0.0, 1.0)),
            pct(m.clamp(0.0, 1.0)),
            pct(y.clamp(0.0, 1.0)),
            pct(k.clamp(0.0, 1.0))
        )
    }

    /// Convert `(hue 0..360, saturation 0..1, value 0..1)` back into RGB.
    fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = ((h % 360.0) + 360.0) % 360.0;
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r1, g1, b1) = match (h / 60.0).floor() as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Self {
            r: ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            g: ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            b: ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }

    /// WCAG relative luminance in `0..1`.
    fn luminance(self) -> f32 {
        fn linear(channel: u8) -> f32 {
            let c = channel as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// WCAG contrast ratio against another colour (`1.0..21.0`).
    fn contrast(self, other: Rgb) -> f32 {
        let a = self.luminance();
        let b = other.luminance();
        let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

fn pct(value: f32) -> i32 {
    (value * 100.0).round() as i32
}

/// 解析用户输入 / `ctx.query()` 里的色值：`#RRGGBB`、`#RGB`、`0xRRGGBB`、
/// `RRGGBB`、`RRGGBB` 或 `rgb(r, g, b)`（逗号或空白分隔，通道 0..=255）。
fn parse_color(text: &str) -> Option<Rgb> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex(hex);
    }
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return parse_hex(hex);
    }
    let lower = text.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("rgb") {
        let inner = rest.trim_start().strip_prefix('(')?.strip_suffix(')')?;
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() != 3 {
            return None;
        }
        let mut channels = [0u8; 3];
        for (slot, part) in channels.iter_mut().zip(parts) {
            let value: u16 = part.parse().ok()?;
            if value > 255 {
                return None;
            }
            *slot = value as u8;
        }
        return Some(Rgb::new(channels[0], channels[1], channels[2]));
    }
    parse_hex(text)
}

fn parse_hex(hex: &str) -> Option<Rgb> {
    match hex.len() {
        3 => {
            let mut channels = [0u8; 3];
            for (slot, ch) in channels.iter_mut().zip(hex.chars()) {
                *slot = ch.to_digit(16)? as u8 * 17;
            }
            Some(Rgb::new(channels[0], channels[1], channels[2]))
        }
        6 => u32::from_str_radix(hex, 16).ok().map(Rgb::from_hex),
        _ => None,
    }
}

/// 从 `ctx.query()` 解析初始颜色：先整体匹配，再尝试第一个词（如 `color #ff8800`）。
fn parse_query_color(query: &str) -> Option<Rgb> {
    let query = query.trim();
    parse_color(query).or_else(|| query.split_whitespace().next().and_then(parse_color))
}

// ---------------------------------------------------------------------------
// Plugin state
// ---------------------------------------------------------------------------

struct ColorPlugin {
    color: Rgb,
    /// 最近复制的格式行（键 + 复制时刻），短暂高亮。
    copied: Option<(&'static str, Instant)>,
    /// SplitMix64 随机种子。
    seed: u64,
    /// 是否已在首帧解析 `ctx.query()` 里的初始颜色。
    query_parsed: bool,
    /// 「自定义 HEX」输入框内容。
    hex_input: String,
    /// 输入框里的色值是否无效（仅在点击「应用」/回车后置位）。
    hex_error: bool,
}

impl ColorPlugin {
    fn new() -> Self {
        let color = Rgb::from_hex(START_COLOR);
        Self {
            color,
            copied: None,
            seed: Self::reseed(),
            query_parsed: false,
            hex_input: color.hex(),
            hex_error: false,
        }
    }

    fn reseed() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
    }

    /// 用新颜色替换当前颜色，并同步输入框、清除复制/错误状态。
    fn set_color(&mut self, color: Rgb) {
        self.color = color;
        self.hex_input = color.hex();
        self.copied = None;
        self.hex_error = false;
    }

    /// SplitMix64：足够均匀的随机色，避免引入额外依赖。
    fn random_color(&mut self) -> Rgb {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let h = (((z & 0xFFFF) as f32) / 65535.0) * 360.0;
        let s = 0.42 + ((((z >> 16) & 0xFFF) as f32) / 4095.0) * 0.45;
        let v = 0.60 + ((((z >> 28) & 0xFFF) as f32) / 4095.0) * 0.38;
        Rgb::from_hsv(h, s, v)
    }

    /// R/G/B 通道微调（`delta = ±8`），结果钳在 0..=255。
    fn adjust_channel(&mut self, channel: u8, delta: i32) {
        let apply = |value: u8| (value as i32 + delta).clamp(0, 255) as u8;
        let color = match channel {
            0 => Rgb::new(apply(self.color.r), self.color.g, self.color.b),
            1 => Rgb::new(self.color.r, apply(self.color.g), self.color.b),
            _ => Rgb::new(self.color.r, self.color.g, apply(self.color.b)),
        };
        self.set_color(color);
    }

    /// 五种编码行：(键, 当前文本)。
    fn format_rows(&self) -> [(&'static str, String); 5] {
        [
            ("HEX", self.color.hex()),
            ("RGB", self.color.rgb_css()),
            ("HSL", self.color.hsl_css()),
            ("HSV", self.color.hsv_css()),
            ("CMYK", self.color.cmyk_css()),
        ]
    }
}

// ---------------------------------------------------------------------------
// Plugin implementation
// ---------------------------------------------------------------------------

impl Plugin for ColorPlugin {
    const ID: &'static str = "kite.color";
    const NAME: &'static str = "色彩转换";
    const KEYWORD: &'static str = "color";
    const DESCRIPTION: &'static str = "色彩编码转换与查看器：HEX / RGB / HSL / HSV / CMYK 实时互转，支持色板、随机配色与对比度预览";
    const VERSION: &'static str = "0.2.3";

    const AUTHOR: &'static str = "Kite";
    const ICON: &'static str = "Palette";
    const ACCENT: u32 = 0xF472B6;
    const HOMEPAGE: &'static str = "https://github.com/kite-official/kite-ext-color";
    fn new(_host: &HostApi) -> Self {
        Self::new()
    }

    fn ui(&mut self, ui: &mut Ui<'_>, ctx: &mut PluginCtx<'_>) {
        let now = Instant::now();

        // 首帧：尝试把 `color #ff8800` / `color rgb(255, 136, 0)` 里的参数当初始颜色。
        if !self.query_parsed {
            self.query_parsed = true;
            if let Some(color) = parse_query_color(ctx.query()) {
                self.set_color(color);
            }
        }

        // 「已复制」高亮到期后清除，并安排一次重绘把高亮撤掉。
        if let Some((_, at)) = self.copied {
            if now.saturating_duration_since(at) >= COPY_NOTICE {
                self.copied = None;
            } else {
                let wait = (at + COPY_NOTICE).saturating_duration_since(now);
                if !wait.is_zero() {
                    ui.request_repaint_after(wait);
                }
            }
        }

        let theme = ui.theme();
        let color = self.color;
        let copied_key = self.copied.map(|(key, _)| key);
        let contrast_white = color.contrast(Rgb::new(255, 255, 255));
        let contrast_black = color.contrast(Rgb::new(0, 0, 0));
        // 预览文字：在白字与黑字里选对比度更高的一个，保证可读性。
        let dark_text = contrast_black >= contrast_white;
        let fg = if dark_text {
            Color::hex(0x0B1020)
        } else {
            Color::hex(0xFFFFFF)
        };
        // 旧版 fg_chip：深色字 0x0B1020 @ 0x24，浅色字 0xFFFFFF @ 0x26。
        let fg_chip = fg.alpha(if dark_text {
            0x24 as f32 / 255.0
        } else {
            0x26 as f32 / 255.0
        });
        let hex_error = self.hex_error;
        let formats = self.format_rows();
        // 把输入框移出 `self`，避免在闭包里同时借用 `self` 的多个字段。
        let mut hex_input = std::mem::take(&mut self.hex_input);

        // 本帧交互结果（在声明完界面后统一应用）。
        let mut copy_click: Option<(&'static str, String)> = None;
        let mut random_click = false;
        let mut swatch_click: Option<Rgb> = None;
        let mut channel_change: Option<(u8, i32)> = None;
        let mut hex_apply = false;
        let mut hex_changed = false;

        ui.column().w_fill().h_fill().gap(10).children(|ui| {
            // ---- Header -------------------------------------------------
            // 旧版 28px 高标题行：10px 彩色圆点 + 13.5px 半粗标题 + 10.5px 暗色格式说明，
            // 右侧为 28px 高、12px 横向内边距的无图标「随机配色」胶囊。
            ui.row()
                .w_fill()
                .h(28)
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.row().items_center().gap(9).children(|ui| {
                        ui.canvas(10, 10).paint(|p| {
                            p.rounded(Rect::new(0.0, 0.0, 10.0, 10.0), 5.0, color.as_color());
                        });
                        ui.text("色彩工作台")
                            .text_size(13.5)
                            .font_semibold()
                            .text_color(theme.foreground);
                        ui.text("HEX · RGB · HSL · HSV · CMYK")
                            .text_size(10.5)
                            .font_medium()
                            .text_color(dim(&theme));
                    });
                    let (_, resp) = ui
                        .container(
                            Style::row()
                                .h(28)
                                .px(12)
                                .items_center()
                                .justify_center()
                                .rounded(999.0)
                                .bg(overlay(&theme, 0x0A))
                                .border(1, overlay(&theme, 0x16)),
                        )
                        .hover(move |s| s.bg(overlay(&theme, 0x16)))
                        .active(|s| s.opacity(0.85))
                        .children_with_response(|ui| {
                            ui.text("随机配色")
                                .text_size(11.5)
                                .font_medium()
                                .text_color(text_muted(&theme));
                        });
                    ui.tooltip(&resp, "生成一个协调的随机颜色");
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if resp.clicked() {
                        random_click = true;
                    }
                });

            // ---- Main: preview swatch + encoded formats -----------------
            ui.row()
                .w_fill()
                .h_fill()
                .items_stretch()
                .gap(COLUMN_GAP)
                .children(|ui| {
                    // Preview: the selected colour itself is the background.
                    ui.container(
                        Style::column()
                            .w(PREVIEW_WIDTH)
                            .h_fill()
                            .p(14)
                            .rounded(18)
                            .bg(color.as_color())
                            .border(1, overlay(&theme, 0x1E))
                            .justify_between()
                            .overflow_hidden(),
                    )
                    .children(|ui| {
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.container(
                                    Style::row()
                                        .h(22)
                                        .px(8)
                                        .items_center()
                                        .rounded(11)
                                        .bg(fg_chip),
                                )
                                .children(|ui| {
                                    ui.text("实时预览")
                                        .text_size(10.0)
                                        .font_medium()
                                        .text_color(fg);
                                });
                                ui.text(format!(
                                    "白 {:.1} · 黑 {:.1}",
                                    contrast_white, contrast_black
                                ))
                                .mono()
                                .text_size(10.5)
                                .text_color(fg);
                            });

                        ui.column().gap(5).children(|ui| {
                            ui.text(color.hex())
                                .mono()
                                .font_bold()
                                .text_size(23.0)
                                .text_color(fg);
                            ui.text(color.rgb_css())
                                .mono()
                                .text_size(11.5)
                                .text_color(fg);
                            ui.text(format!(
                                "对比度  白字 {:.1}:1  黑字 {:.1}:1",
                                contrast_white, contrast_black
                            ))
                            .text_size(10.0)
                            .text_color(fg);
                        });
                    });

                    // Details column. `min_w(0)` lets the row shrink it to the
                    // remaining width instead of its (wider) min-content width.
                    ui.column()
                        .w_fill()
                        .min_w(0.0)
                        .h_fill()
                        .gap(10)
                        .children(|ui| {
                            // Encoded formats: click a row to copy。旧版是独立的一组 5 行：
                            // 每行 44px 高、圆角 11、行距 8px（与下方 RGB/色板的大间距 10px 区分）。
                            ui.column().w_fill().gap(8).children(|ui| {
                                for (key, value) in &formats {
                                    let key = *key;
                                    let copied = copied_key == Some(key);
                                    let highlight = copy_highlight(&theme);
                                    let row_bg = if copied {
                                        highlight.alpha(0x1C as f32 / 255.0)
                                    } else {
                                        overlay(&theme, 0x06)
                                    };
                                    let row_border = if copied {
                                        highlight.alpha(0x55 as f32 / 255.0)
                                    } else {
                                        overlay(&theme, 0x0C)
                                    };
                                    let (_, row) = ui
                                        .container(
                                            Style::row()
                                                .w_fill()
                                                .h(44)
                                                .px(12)
                                                .items_center()
                                                .gap(10)
                                                .rounded(11)
                                                .bg(row_bg)
                                                .border(1, row_border),
                                        )
                                        .hover(move |s| {
                                            if copied {
                                                s
                                            } else {
                                                s.bg(overlay(&theme, 0x10))
                                                    .border(1, overlay(&theme, 0x1E))
                                            }
                                        })
                                        .active(move |s| s.opacity(0.85))
                                        .children_with_response(|ui| {
                                            ui.text(key)
                                                .w(42)
                                                .text_size(10.0)
                                                .font_semibold()
                                                .text_color(if copied {
                                                    highlight
                                                } else {
                                                    dim(&theme)
                                                });
                                            ui.text(value)
                                                .mono()
                                                .font_semibold()
                                                .text_size(13.0)
                                                .text_color(theme.foreground)
                                                .w_fill()
                                                .truncate();
                                            ui.text(if copied { "已复制" } else { "复制" })
                                                .text_size(10.5)
                                                .font_medium()
                                                .text_color(if copied {
                                                    highlight
                                                } else {
                                                    dim(&theme)
                                                });
                                        });
                                    if row.hovered() {
                                        ui.set_cursor(CursorIcon::Pointer);
                                    }
                                    if row.clicked() {
                                        copy_click = Some((key, value.clone()));
                                    }
                                }
                            });

                            // ---- R/G/B fine tuning --------------------------
                            // 旧版 40px 高行；三组通道框 34px 高、6px 横向内边距、10px 圆角，
                            // 内含彩色字母、22px 的「−」/「+」小方钮与居中数值。
                            ui.row().w_fill().h(40).items_center().gap(8).children(|ui| {
                                ui.text("RGB 微调")
                                    .text_size(10.5)
                                    .font_semibold()
                                    .text_color(dim(&theme));
                                for (index, label, band, value) in [
                                    (0u8, "R", theme.danger, color.r),
                                    (1u8, "G", theme.success, color.g),
                                    (2u8, "B", theme.accent, color.b),
                                ] {
                                    ui.container(
                                        Style::row()
                                            .w(Sizing::FILL)
                                            .h(34)
                                            .px(6)
                                            .items_center()
                                            .justify_between()
                                            .gap(4)
                                            .rounded(10)
                                            .bg(overlay(&theme, 0x05))
                                            .border(1, overlay(&theme, 0x0C)),
                                    )
                                    .children(|ui| {
                                        ui.text(label)
                                            .w(12)
                                            .text_size(11.0)
                                            .font_bold()
                                            .text_color(band);
                                        let (_, dec) = ui
                                            .container(
                                                Style::row()
                                                    .w(22)
                                                    .h(22)
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(6)
                                                    .bg(overlay(&theme, 0x0C))
                                                    .border(1, overlay(&theme, 0x10)),
                                            )
                                            .hover(move |s| s.bg(overlay(&theme, 0x1A)))
                                            .active(|s| s.opacity(0.85))
                                            .children_with_response(|ui| {
                                                ui.text("−")
                                                    .text_size(13.0)
                                                    .font_semibold()
                                                    .text_color(text_muted(&theme));
                                            });
                                        ui.tooltip(&dec, format!("{label} 通道减 8"));
                                        if dec.hovered() {
                                            ui.set_cursor(CursorIcon::Pointer);
                                        }
                                        if dec.clicked() {
                                            channel_change = Some((index, -8));
                                        }
                                        ui.container(
                                            Style::row()
                                                .w(26)
                                                .items_center()
                                                .justify_center(),
                                        )
                                        .children(|ui| {
                                            ui.text(value.to_string())
                                                .mono()
                                                .font_semibold()
                                                .text_size(11.5)
                                                .text_color(theme.foreground);
                                        });
                                        let (_, inc) = ui
                                            .container(
                                                Style::row()
                                                    .w(22)
                                                    .h(22)
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(6)
                                                    .bg(overlay(&theme, 0x0C))
                                                    .border(1, overlay(&theme, 0x10)),
                                            )
                                            .hover(move |s| s.bg(overlay(&theme, 0x1A)))
                                            .active(|s| s.opacity(0.85))
                                            .children_with_response(|ui| {
                                                ui.text("+")
                                                    .text_size(13.0)
                                                    .font_semibold()
                                                    .text_color(text_muted(&theme));
                                            });
                                        ui.tooltip(&inc, format!("{label} 通道加 8"));
                                        if inc.hovered() {
                                            ui.set_cursor(CursorIcon::Pointer);
                                        }
                                        if inc.clicked() {
                                            channel_change = Some((index, 8));
                                        }
                                    });
                                }
                            });

                            // ---- Preset palette ----------------------------
                            ui.column().w_fill().gap(6).children(|ui| {
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .justify_between()
                                    .children(|ui| {
                                        ui.text("预设色板")
                                            .text_size(10.5)
                                            .font_semibold()
                                            .text_color(dim(&theme));
                                        ui.text("点击色块切换颜色")
                                            .text_size(10.0)
                                            .text_color(dim(&theme));
                                    });
                                for row_start in [0usize, 8] {
                                    ui.row().w_fill().gap(6).children(|ui| {
                                        for hex in &PALETTE[row_start..row_start + 8] {
                                            let swatch = Rgb::from_hex(*hex);
                                            let swatch_color = swatch.as_color();
                                            let selected = swatch == color;
                                            let resp =
                                                ui.canvas(Sizing::FILL, 28).rounded(8).paint(|p| {
                                                    let (w, h) = p.size();
                                                    let hovered = p.response().hovered();
                                                    // 旧版是 1px 内描边叠在色块自身颜色上：
                                                    // 选中 white 0xEB、悬浮 white 0x66、其余 white 0x14；
                                                    // 浅色主题改为墨色内描边，保持同样的层次与可读性。
                                                    let ink = if theme.is_dark() {
                                                        Color::hex(0xFFFFFF)
                                                    } else {
                                                        Color::hex(0x1B2440)
                                                    };
                                                    let alpha = if selected {
                                                        0xEB
                                                    } else if hovered {
                                                        0x66
                                                    } else {
                                                        0x14
                                                    };
                                                    let mut strength = alpha as f32 / 255.0;
                                                    if !theme.is_dark() {
                                                        strength *= 0.9;
                                                    }
                                                    let edge = swatch_color.mix(ink, strength);
                                                    p.rounded(Rect::new(0.0, 0.0, w, h), 8.0, edge);
                                                    p.rounded(
                                                        Rect::new(1.0, 1.0, w - 2.0, h - 2.0),
                                                        7.0,
                                                        swatch_color,
                                                    );
                                                });
                                            if resp.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if resp.clicked() {
                                                swatch_click = Some(swatch);
                                            }
                                        }
                                    });
                                }
                            });

                            // ---- Custom HEX / rgb(...) input ---------------
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.text("自定义 HEX")
                                    .text_size(10.5)
                                    .font_semibold()
                                    .text_color(dim(&theme));
                                let input = ui
                                    .text_input(&mut hex_input)
                                    .placeholder("#7C9CFF 或 rgb(124, 156, 255)")
                                    .mono()
                                    .small()
                                    .w_fill()
                                    .clearable()
                                    .response();
                                if input.changed() {
                                    hex_changed = true;
                                }
                                if input.submitted() {
                                    hex_apply = true;
                                }
                                // 与「随机配色」同款的次级胶囊按钮，保持旧版的按钮语言。
                                let (_, apply) = ui
                                    .container(
                                        Style::row()
                                            .h(28)
                                            .px(12)
                                            .items_center()
                                            .justify_center()
                                            .rounded(999.0)
                                            .bg(overlay(&theme, 0x0A))
                                            .border(1, overlay(&theme, 0x16)),
                                    )
                                    .hover(move |s| s.bg(overlay(&theme, 0x16)))
                                    .active(|s| s.opacity(0.85))
                                    .children_with_response(|ui| {
                                        ui.text("应用")
                                            .text_size(11.5)
                                            .font_medium()
                                            .text_color(text_muted(&theme));
                                    });
                                ui.tooltip(&apply, "应用输入的色值（也可以按回车）");
                                if apply.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if apply.clicked() {
                                    hex_apply = true;
                                }
                            });
                            if hex_error {
                                ui.text(
                                    "无法识别该色值：请输入 #RRGGBB、#RGB 或 rgb(r, g, b)（0–255）",
                                )
                                .text_size(10.0)
                                .text_color(theme.danger);
                            }
                        });
                });
        });

        // ---- Apply interactions after the tree is declared ------------------
        self.hex_input = hex_input;
        if hex_changed {
            self.hex_error = false;
        }
        if hex_apply {
            match parse_color(&self.hex_input) {
                Some(color) => self.set_color(color),
                None => self.hex_error = true,
            }
        }
        if random_click {
            let color = self.random_color();
            self.set_color(color);
        }
        if let Some(swatch) = swatch_click {
            self.set_color(swatch);
        }
        if let Some((channel, delta)) = channel_change {
            self.adjust_channel(channel, delta);
        }
        if let Some((key, value)) = copy_click {
            ctx.copy_text(&value);
            self.copied = Some((key, now));
        }
    }
}

export_plugin!(ColorPlugin);

// ---------------------------------------------------------------------------
// Tests (`cargo test`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_rgb_roundtrip() {
        let color = Rgb::from_hex(0x7C9CFF);
        assert_eq!(color, Rgb::new(124, 156, 255));
        assert_eq!(color.hex(), "#7C9CFF");
        assert_eq!(color.rgb_css(), "rgb(124, 156, 255)");
        assert_eq!(color.as_u32(), 0x7C9CFF);
    }

    #[test]
    fn hsl_hsv_cmyk_formats() {
        let color = Rgb::from_hex(0x7C9CFF);
        assert_eq!(color.hsl_css(), "hsl(225, 100%, 74%)");
        assert_eq!(color.hsv_css(), "hsv(225, 51%, 100%)");
        assert_eq!(color.cmyk_css(), "cmyk(51%, 39%, 0%, 0%)");

        let red = Rgb::new(255, 0, 0);
        assert_eq!(red.hsl_css(), "hsl(0, 100%, 50%)");
        assert_eq!(red.hsv_css(), "hsv(0, 100%, 100%)");
        assert_eq!(red.cmyk_css(), "cmyk(0%, 100%, 100%, 0%)");

        let black = Rgb::new(0, 0, 0);
        assert_eq!(black.hsl_css(), "hsl(0, 0%, 0%)");
        assert_eq!(black.cmyk_css(), "cmyk(0%, 0%, 0%, 100%)");
    }

    #[test]
    fn hsv_roundtrip() {
        let color = Rgb::new(52, 168, 235);
        let (h, s, v) = color.hsv();
        let back = Rgb::from_hsv(h, s, v);
        assert_eq!(back, color);
    }

    #[test]
    fn contrast_ratios() {
        let white = Rgb::new(255, 255, 255);
        let black = Rgb::new(0, 0, 0);
        assert!((white.contrast(black) - 21.0).abs() < 0.01);
        assert!((white.contrast(white) - 1.0).abs() < 0.001);
    }

    #[test]
    fn parses_hex_inputs() {
        assert_eq!(parse_color("#7C9CFF"), Some(Rgb::new(124, 156, 255)));
        assert_eq!(parse_color("7c9cff"), Some(Rgb::new(124, 156, 255)));
        assert_eq!(parse_color("0x7C9CFF"), Some(Rgb::new(124, 156, 255)));
        assert_eq!(parse_color("#fff"), Some(Rgb::new(255, 255, 255)));
        assert_eq!(parse_color("  #0a0b0c  "), Some(Rgb::new(10, 11, 12)));
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("#GGGGGG"), None);
        assert_eq!(parse_color(""), None);
        assert_eq!(parse_color("tomato"), None);
    }

    #[test]
    fn parses_rgb_inputs() {
        assert_eq!(
            parse_color("rgb(124, 156, 255)"),
            Some(Rgb::new(124, 156, 255))
        );
        assert_eq!(
            parse_color("RGB(124 156 255)"),
            Some(Rgb::new(124, 156, 255))
        );
        assert_eq!(parse_color("rgb(0,0,0)"), Some(Rgb::new(0, 0, 0)));
        assert_eq!(parse_color("rgb(256, 0, 0)"), None);
        assert_eq!(parse_color("rgb(1, 2)"), None);
        assert_eq!(parse_color("rgb(a, b, c)"), None);
    }

    #[test]
    fn initial_colour_can_come_from_the_query() {
        assert_eq!(parse_query_color("#ff8800"), Some(Rgb::new(255, 136, 0)));
        assert_eq!(
            parse_query_color("rgb(255, 136, 0)"),
            Some(Rgb::new(255, 136, 0))
        );
        assert_eq!(
            parse_query_color("#ff8800 extra"),
            Some(Rgb::new(255, 136, 0))
        );
        assert_eq!(parse_query_color("not a colour"), None);
        assert_eq!(parse_query_color(""), None);
    }

    #[test]
    fn channel_adjustment_clamps_to_the_rgb_gamut() {
        let mut plugin = ColorPlugin::new();
        plugin.set_color(Rgb::new(250, 4, 128));
        plugin.adjust_channel(0, 8);
        assert_eq!(plugin.color.r, 255);
        assert_eq!(plugin.hex_input, "#FF0480");
        plugin.adjust_channel(1, -8);
        assert_eq!(plugin.color.g, 0);
        plugin.adjust_channel(2, 8);
        assert_eq!(plugin.color.b, 136);
        assert_eq!(plugin.color, Rgb::new(255, 0, 136));
        // An out-of-range channel index falls back to B.
        plugin.adjust_channel(9, -8);
        assert_eq!(plugin.color.b, 128);
    }

    #[test]
    fn setting_a_colour_syncs_the_hex_input() {
        let mut plugin = ColorPlugin::new();
        plugin.copied = Some(("HEX", Instant::now()));
        plugin.hex_error = true;
        plugin.set_color(Rgb::new(0x12, 0x34, 0x56));
        assert_eq!(plugin.hex_input, "#123456");
        assert_eq!(plugin.color, Rgb::new(0x12, 0x34, 0x56));
        assert!(plugin.copied.is_none());
        assert!(!plugin.hex_error);
    }

    #[test]
    fn random_colours_stay_inside_the_gamut_and_change() {
        let mut plugin = ColorPlugin::new();
        let first = plugin.random_color();
        let second = plugin.random_color();
        assert_ne!(first, second);
        // 饱和度 42%..87%、明度 60%..98%：不会太灰也不会太暗。
        let (_, s, v) = first.hsv();
        assert!((0.41..=0.88).contains(&s));
        assert!((0.59..=0.99).contains(&v));
    }

    #[test]
    fn palette_has_sixteen_distinct_swatches() {
        let mut seen = PALETTE.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 16);
        assert!(PALETTE.contains(&START_COLOR));
    }
}
