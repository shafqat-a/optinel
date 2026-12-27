//! 字体选项：界面与终端共用的等宽字体清单与字号范围。

use gpui::{FontWeight, Pixels, Styled, relative};

/// The preference is the visible label size. GPUI controls use text_sm (7/8 rem).
pub const DEFAULT_LABEL_PX: f32 = 14.;
const LABEL_REMS: f32 = 0.875;
pub const DEFAULT_REM_PX: f32 = DEFAULT_LABEL_PX / LABEL_REMS;

pub fn interface_rem(label_size: Pixels) -> Pixels {
    label_size / LABEL_REMS
}

/// At the default size, text_xs is 12px for details and text_sm is 14px for
/// controls and body text. Reserve the two larger steps for headings.
pub trait InterfaceText: Styled {
    fn section_title(self) -> Self {
        self.text_base()
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.375))
    }

    fn page_title(self) -> Self {
        self.text_xl()
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.3))
    }
}

impl<T: Styled> InterfaceText for T {}

/// 最小字号。
pub const MIN_FONT_SIZE: f32 = 8.0;
/// 最大字号。
pub const MAX_FONT_SIZE: f32 = 32.0;

/// 获取可用的等宽字体列表（按操作系统优化排序）。
pub fn available_monospace_fonts() -> Vec<&'static str> {
    if cfg!(target_os = "macos") {
        vec![
            "Menlo",
            "Monaco",
            "SF Mono",
            "Courier New",
            "Fira Code",
            "JetBrains Mono",
            "Source Code Pro",
            "Cascadia Code",
            "Hack",
            "IBM Plex Mono",
        ]
    } else if cfg!(target_os = "windows") {
        vec![
            "Consolas",
            "Cascadia Mono",
            "Cascadia Code",
            "Courier New",
            "Lucida Console",
            "Fira Code",
            "JetBrains Mono",
            "Source Code Pro",
            "Hack",
            "IBM Plex Mono",
        ]
    } else {
        vec![
            "DejaVu Sans Mono",
            "Ubuntu Mono",
            "Liberation Mono",
            "Courier New",
            "Fira Code",
            "JetBrains Mono",
            "Source Code Pro",
            "Cascadia Code",
            "Hack",
            "IBM Plex Mono",
        ]
    }
}
