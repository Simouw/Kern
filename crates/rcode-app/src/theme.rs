#![allow(dead_code)] // Tokens are shared vocabulary; not every step is used by every screen yet.

//! R-Code design tokens, expressed as GPUI values.
//!
//! Values come from `docs/design/05-design-system.md` (carbon / warm-white /
//! one mustard signal). Components read them from here rather than hard-coding
//! colours, so the identity stays consistent across every surface.

use gpui::{px, Hsla, Pixels};

pub struct Theme;

impl Theme {
    // Surfaces
    pub const BG: Hsla = Hsla {
        h: 0.5833,
        s: 0.0667,
        l: 0.0588,
        a: 1.0,
    };
    pub const SIDE: Hsla = Hsla {
        h: 0.5833,
        s: 0.0526,
        l: 0.0745,
        a: 1.0,
    };
    pub const SURFACE: Hsla = Hsla {
        h: 0.6111,
        s: 0.0588,
        l: 0.1000,
        a: 1.0,
    };
    pub const SURFACE_2: Hsla = Hsla {
        h: 0.5833,
        s: 0.0606,
        l: 0.1294,
        a: 1.0,
    };
    pub const SURFACE_3: Hsla = Hsla {
        h: 0.6000,
        s: 0.0588,
        l: 0.1667,
        a: 1.0,
    };
    pub const SURFACE_INSET: Hsla = Hsla {
        h: 0.5833,
        s: 0.0833,
        l: 0.0471,
        a: 1.0,
    };

    // Hairlines
    pub const BORDER: Hsla = Hsla {
        h: 0.5833,
        s: 0.0545,
        l: 0.2157,
        a: 1.0,
    };
    pub const BORDER_SOFT: Hsla = Hsla {
        h: 0.6000,
        s: 0.0617,
        l: 0.1588,
        a: 1.0,
    };
    pub const BORDER_FAINT: Hsla = Hsla {
        h: 0.5833,
        s: 0.0645,
        l: 0.1216,
        a: 1.0,
    };

    // Text
    pub const TEXT: Hsla = Hsla {
        h: 0.1333,
        s: 0.1613,
        l: 0.9392,
        a: 1.0,
    };
    pub const TEXT_DIM: Hsla = Hsla {
        h: 0.2222,
        s: 0.0213,
        l: 0.7235,
        a: 1.0,
    };
    pub const TEXT_FAINT: Hsla = Hsla {
        h: 0.3889,
        s: 0.0120,
        l: 0.5118,
        a: 1.0,
    };
    pub const TEXT_GHOST: Hsla = Hsla {
        h: 0.4444,
        s: 0.0155,
        l: 0.3784,
        a: 1.0,
    };

    // Signal
    pub const SOLID: Hsla = Hsla {
        h: 0.1429,
        s: 0.2000,
        l: 0.9314,
        a: 1.0,
    };
    pub const ON_SOLID: Hsla = Hsla {
        h: 0.5833,
        s: 0.0556,
        l: 0.0706,
        a: 1.0,
    };
    pub const ACCENT: Hsla = Hsla {
        h: 0.1144,
        s: 0.6344,
        l: 0.6353,
        a: 1.0,
    };
    pub const ACCENT_INK: Hsla = Hsla {
        h: 0.1090,
        s: 0.3939,
        l: 0.1294,
        a: 1.0,
    };
    pub const SUCCESS: Hsla = Hsla {
        h: 0.4035,
        s: 0.5191,
        l: 0.6412,
        a: 1.0,
    };
    pub const WARNING: Hsla = Hsla {
        h: 0.0986,
        s: 0.7143,
        l: 0.6843,
        a: 1.0,
    };
    pub const DANGER: Hsla = Hsla {
        h: 0.0061,
        s: 1.0000,
        l: 0.7314,
        a: 1.0,
    };
    pub const INFO: Hsla = Hsla {
        h: 0.5644,
        s: 0.2895,
        l: 0.7020,
        a: 1.0,
    };

    // Layout
    pub const RAIL: Pixels = px(64.);
    pub const CONTEXT: Pixels = px(296.);
    pub const SIGNAL: Pixels = px(304.);
    pub const HEADER: Pixels = px(60.);
    pub const TABS: Pixels = px(38.);
    pub const CONTROL_SM: Pixels = px(28.);
    pub const CONTROL_MD: Pixels = px(32.);
    pub const CONTROL_LG: Pixels = px(36.);
    pub const ROW_SM: Pixels = px(30.);
    pub const ROW_MD: Pixels = px(36.);
    pub const ROW_LG: Pixels = px(44.);
}

/// Translucent variant of a colour, for hover washes and soft fills.
pub fn alpha(color: Hsla, a: f32) -> Hsla {
    let mut color = color;
    color.a = a;
    color
}

pub const RADIUS_XS: Pixels = px(4.);
pub const RADIUS_SM: Pixels = px(6.);
pub const RADIUS_MD: Pixels = px(8.);
pub const RADIUS_LG: Pixels = px(10.);
pub const RADIUS_XL: Pixels = px(12.);

/// Type ramp. Display sizes use Inter Display for the editorial headlines.
pub struct Type;

impl Type {
    pub const MICRO: Pixels = px(10.);
    pub const LABEL: Pixels = px(11.);
    pub const BODY_SM: Pixels = px(12.);
    pub const BODY: Pixels = px(13.);
    pub const BODY_LG: Pixels = px(14.);
    pub const TITLE: Pixels = px(16.);
    pub const DISPLAY: Pixels = px(26.);
    pub const DISPLAY_LG: Pixels = px(34.);
}

pub const FONT_SANS: &str = "Inter";
pub const FONT_DISPLAY: &str = "Inter Display";
pub const FONT_MONO: &str = "JetBrains Mono";

/// Motion: short, decelerating. Used for panel reveals and state flashes.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
