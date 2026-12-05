//! 窗口玻璃材质适配（BigFish v0.3.0）
//!
//! 目标：在支持的平台上让窗口背景变成系统的「真玻璃」——面板半透明，
//! 背后直接是桌面/其它窗口被系统模糊后的样子；老系统或 Linux 上退回 CSS 兜底。
//!
//! 平台策略：
//! - macOS 26+      ：原生 Liquid Glass（NSGlassEffectView）
//! - macOS 10.14–25 ：NSVisualEffectView 毛玻璃（HUD 深色风格）
//! - Windows 11     ：Mica 云母
//! - Windows 10 1809+ ：Acrylic 亚克力
//! - 其它（Linux / 旧系统 / 调用失败）：返回 None，由前端 CSS 画磨砂渐变
//!
//! 各平台 API 不可用时返回 Err 而不是 panic，所以可以直接按顺序尝试降级。

use std::sync::OnceLock;

use tauri::WebviewWindow;

/// 启动时实际生效的玻璃类型（进程内只设置一次）。
static GLASS: OnceLock<GlassKind> = OnceLock::new();

/// 窗口玻璃类型（前端据此决定窗口透明还是 CSS 兜底）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassKind {
    /// macOS 26+ 原生液态玻璃
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    LiquidGlass,
    /// macOS 10.14+ NSVisualEffectView 毛玻璃
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Vibrancy,
    /// Windows 11 Mica 云母
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    Mica,
    /// Windows 10 Acrylic 亚克力
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    Acrylic,
    /// 无原生效果（Linux、旧系统或调用失败），由前端 CSS 兜底
    None,
}

impl GlassKind {
    /// 前端 `dataset.glass` 使用的标识。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LiquidGlass => "liquid-glass",
            Self::Vibrancy => "vibrancy",
            Self::Mica => "mica",
            Self::Acrylic => "acrylic",
            Self::None => "none",
        }
    }

    /// 是否有系统级模糊（有则窗口透明、CSS 只用半透明色；否则 CSS 自己画背景）。
    pub fn is_native(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// 给主窗口应用平台玻璃效果，返回实际生效的类型。
pub fn apply_glass(window: &WebviewWindow) -> GlassKind {
    let kind = platform_apply(window);
    let _ = GLASS.set(kind);
    eprintln!(
        "[BigFish] 窗口玻璃效果: {}（{}）",
        kind.as_str(),
        if kind.is_native() {
            "系统原生"
        } else {
            "CSS 兜底"
        }
    );
    kind
}

/// 当前生效的玻璃类型（未初始化时为 None）。
pub fn current() -> GlassKind {
    GLASS.get().copied().unwrap_or(GlassKind::None)
}

#[cfg(target_os = "macos")]
fn platform_apply(window: &WebviewWindow) -> GlassKind {
    use window_vibrancy::{
        apply_liquid_glass, apply_vibrancy, LiquidGlassOptions, NSGlassEffectViewStyle,
        NSVisualEffectMaterial, NSVisualEffectState,
    };

    // 1) macOS 26+：液态玻璃。crate 内部自带版本检测，旧系统返回 UnsupportedPlatformVersion。
    //    深色 tint 让亮色桌面下 UI 依然可读。
    let options = LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular)
        .radius(16.0)
        .tint_color((16, 22, 29, 120))
        .interactive(true);
    if apply_liquid_glass(window, options).is_ok() {
        return GlassKind::LiquidGlass;
    }

    // 2) macOS 10.14+：毛玻璃。HudWindow 固定深色，与深色 UI 一致。
    if apply_vibrancy(
        window,
        NSVisualEffectMaterial::Sidebar,
        Some(NSVisualEffectState::Active),
        Some(16.0),
    )
    .is_ok()
    {
        return GlassKind::Vibrancy;
    }

    GlassKind::None
}

#[cfg(target_os = "windows")]
fn platform_apply(window: &WebviewWindow) -> GlassKind {
    use window_vibrancy::{apply_acrylic, apply_blur, apply_mica};

    // 1) Windows 11：Mica 云母
    if apply_mica(window, Some(true)).is_ok() {
        return GlassKind::Mica;
    }

    // 2) Windows 10 1809+：Acrylic 亚克力
    if apply_acrylic(window, Some((14, 19, 25, 180))).is_ok() {
        return GlassKind::Acrylic;
    }

    // 3) Windows 7 / 旧版 Windows 10：Blur
    if apply_blur(window, Some((14, 19, 25, 180))).is_ok() {
        return GlassKind::Acrylic;
    }

    GlassKind::None
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn platform_apply(_window: &WebviewWindow) -> GlassKind {
    // Linux：Tauri/window-vibrancy 不提供原生玻璃（由桌面合成器决定），交给前端 CSS。
    GlassKind::None
}
