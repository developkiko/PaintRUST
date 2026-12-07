//! Порт `Adapters/BlendOps.cs`: режимы наложения paint.net.
//!
//! Вычисления делает `paintrust-core` (`blend.rs`), перенесённый из тех же макросов
//! `UserBlendOps.Generated.H.cs`, что и оригинал этих обёрток. Здесь только преобразование
//! аргументов моста (целые без типа оригинала) в типы ядра и обратно.
//!
//! Цвет идёт упакованным значением `ColorBgra.Bgra`: младший байт — B, затем G, R,
//! старший — A. Слева (`lhs_value`) — нижний пиксель, справа (`rhs_value`) — верхний.

#![forbid(unsafe_code)]

use paintrust_core::{BlendMode, BlendOp, ColorBgra, CompositionOp};

/// Аргумент типа `uint` оригинала.
fn uint_arg(value: i64, name: &str) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| format!("System.OverflowException: {name} must fit in uint"))
}

/// Аргумент типа `byte` оригинала.
fn byte_arg(value: i64, name: &str) -> Result<u8, String> {
    u8::try_from(value).map_err(|_| format!("System.OverflowException: {name} must fit in byte"))
}

/// Накладывает `rhs_value` на `lhs_value` в данном режиме, с непрозрачностью или без неё.
fn blend(
    mode: BlendMode,
    lhs_value: i64,
    rhs_value: i64,
    opacity: Option<i64>,
) -> Result<i64, String> {
    let lhs = ColorBgra::from_u32(uint_arg(lhs_value, "lhsValue")?);
    let rhs = ColorBgra::from_u32(uint_arg(rhs_value, "rhsValue")?);
    let op = match opacity {
        Some(opacity) => BlendOp::with_opacity(mode, byte_arg(opacity, "opacity")?),
        None => BlendOp::new(mode),
    };
    Ok(i64::from(op.apply(lhs, rhs).to_u32()))
}

macro_rules! port_ops {
    ($(($mode:ident, $plain:ident, $with_opacity:ident)),* $(,)?) => {
        $(
            /// Port of the blend mode without opacity.
            pub fn $plain(lhs_value: i64, rhs_value: i64) -> Result<i64, String> {
                blend(BlendMode::$mode, lhs_value, rhs_value, None)
            }

            /// Port of the blend mode with the source alpha scaled by `opacity`.
            pub fn $with_opacity(lhs_value: i64, rhs_value: i64, opacity: i64) -> Result<i64, String> {
                blend(BlendMode::$mode, lhs_value, rhs_value, Some(opacity))
            }
        )*
    };
}

port_ops!(
    (Normal, normal, normal_with_opacity),
    (Multiply, multiply, multiply_with_opacity),
    (Additive, additive, additive_with_opacity),
    (ColorBurn, color_burn, color_burn_with_opacity),
    (ColorDodge, color_dodge, color_dodge_with_opacity),
    (Reflect, reflect, reflect_with_opacity),
    (Glow, glow, glow_with_opacity),
    (Overlay, overlay, overlay_with_opacity),
    (Difference, difference, difference_with_opacity),
    (Negation, negation, negation_with_opacity),
    (Lighten, lighten, lighten_with_opacity),
    (Darken, darken, darken_with_opacity),
    (Screen, screen, screen_with_opacity),
    (Xor, xor, xor_with_opacity),
);

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: i64 = 0xff_00_00_00;
    const WHITE: i64 = 0xff_ff_ff_ff;

    #[test]
    fn packs_colors_like_the_original() {
        // b = 1, g = 2, r = 3, a = 4.
        assert_eq!(normal(0x0403_0201, 0), Ok(0x0403_0201));
    }

    #[test]
    fn transparent_result_is_zero_for_every_mode() {
        for mode in BlendMode::ALL {
            let plain = match mode {
                BlendMode::Normal => normal,
                BlendMode::Multiply => multiply,
                BlendMode::Additive => additive,
                BlendMode::ColorBurn => color_burn,
                BlendMode::ColorDodge => color_dodge,
                BlendMode::Reflect => reflect,
                BlendMode::Glow => glow,
                BlendMode::Overlay => overlay,
                BlendMode::Difference => difference,
                BlendMode::Negation => negation,
                BlendMode::Lighten => lighten,
                BlendMode::Darken => darken,
                BlendMode::Screen => screen,
                BlendMode::Xor => xor,
            };
            assert_eq!(plain(0, 0), Ok(0), "{mode:?}");
            // Непрозрачный белый поверх чёрного в режиме Normal даёт белый.
            assert_eq!(normal(BLACK, WHITE), Ok(WHITE));
        }
    }

    #[test]
    fn out_of_range_arguments_are_errors_not_panics() {
        assert!(normal(-1, 0).is_err());
        assert!(normal(0, 1 << 32).is_err());
        assert!(normal_with_opacity(0, 0, 256).is_err());
        assert!(normal_with_opacity(0, 0, -1).is_err());
    }
}
