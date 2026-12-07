//! Режимы наложения слоёв и оператор композиции.
//!
//! Перенос `PaintDotNet.UserBlendOps` из paint.net 3.36.7: `Data/UserBlendOp.cs`,
//! `Data/UserBlendOps.cs`, `Data/UserBlendOps.Generated.cs` и макросы из
//! `Data/UserBlendOps.Generated.H.cs`.

use crate::color::ColorBgra;
use crate::util::scale_255;

/// Режим наложения — функция `F(A, B)` в обобщённой формуле композиции
/// `G = (a − a·b)·A + (b − a·b)·B + a·b·F(A, B)`, где `A`, `a` — цвет и альфа
/// нижнего пикселя, `B`, `b` — верхнего. Для режима Normal `F(A, B) = B`.
///
/// Порядок значений — тот, в каком режимы перечисляет paint.net.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// Обычное наложение: верхний пиксель закрывает нижний пропорционально альфе.
    #[default]
    Normal,
    /// Умножение: `A·B / 255`.
    Multiply,
    /// Сложение с насыщением: `min(255, A + B)`.
    Additive,
    /// Затемнение нижнего цвета верхним.
    ColorBurn,
    /// Осветление нижнего цвета верхним.
    ColorDodge,
    /// Отражение нижнего цвета в верхнем.
    Reflect,
    /// Отражение верхнего цвета в нижнем.
    Glow,
    /// Умножение или экранирование — смотря что темнее.
    Overlay,
    /// Модуль разности: `|A − B|`.
    Difference,
    /// Инвертированная разность.
    Negation,
    /// Светлейший из двух каналов.
    Lighten,
    /// Темнейший из двух каналов.
    Darken,
    /// Экранирование: `A + B − A·B / 255`.
    Screen,
    /// Побитовое исключающее или.
    Xor,
}

impl BlendMode {
    /// Все режимы в порядке paint.net.
    pub const ALL: [BlendMode; 14] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Additive,
        BlendMode::ColorBurn,
        BlendMode::ColorDodge,
        BlendMode::Reflect,
        BlendMode::Glow,
        BlendMode::Overlay,
        BlendMode::Difference,
        BlendMode::Negation,
        BlendMode::Lighten,
        BlendMode::Darken,
        BlendMode::Screen,
        BlendMode::Xor,
    ];

    /// Английское имя режима в том виде, в каком paint.net использует его в файле
    /// `.pdn`: `ColorBurn`, `ColorDodge` — слитно, остальные — одним словом.
    pub const fn name(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Multiply => "Multiply",
            BlendMode::Additive => "Additive",
            BlendMode::ColorBurn => "ColorBurn",
            BlendMode::ColorDodge => "ColorDodge",
            BlendMode::Reflect => "Reflect",
            BlendMode::Glow => "Glow",
            BlendMode::Overlay => "Overlay",
            BlendMode::Difference => "Difference",
            BlendMode::Negation => "Negation",
            BlendMode::Lighten => "Lighten",
            BlendMode::Darken => "Darken",
            BlendMode::Screen => "Screen",
            BlendMode::Xor => "Xor",
        }
    }
}

/// Оператор композиции: упорядоченное наложение `src` поверх `dst` („src OVER dst“).
///
/// Работает в прямом альфа-канале: и на входе, и на выходе альфа не премультиплицирована.
pub trait CompositionOp {
    /// Накладывает `src` на `dst`.
    fn apply(&self, dst: ColorBgra, src: ColorBgra) -> ColorBgra;

    /// Накладывает `src` на `dst` построчно, записывая результат в `dst`.
    ///
    /// # Panics
    ///
    /// Паникует, если длины срезов различаются.
    fn apply_in_place(&self, dst: &mut [ColorBgra], src: &[ColorBgra]);

    /// Накладывает `src` на `backdrop` и записывает результат в `dst`.
    ///
    /// # Panics
    ///
    /// Паникует, если длины срезов различаются.
    fn apply_span(&self, dst: &mut [ColorBgra], backdrop: &[ColorBgra], src: &[ColorBgra]);

    /// Режим наложения.
    fn mode(&self) -> BlendMode;

    /// Непрозрачность верхнего пикселя: 255 — без изменения.
    fn opacity(&self) -> u8;
}

/// Режим наложения с непрозрачностью — то, что задаётся у слоя.
///
/// Непрозрачность применяется к альфе верхнего пикселя до наложения:
/// `a' = a·opacity / 255`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlendOp {
    mode: BlendMode,
    opacity: u8,
}

impl BlendOp {
    /// Оператор с непрозрачностью 255.
    #[inline(always)]
    pub const fn new(mode: BlendMode) -> BlendOp {
        BlendOp { mode, opacity: 255 }
    }

    /// Оператор с заданной непрозрачностью.
    #[inline(always)]
    pub const fn with_opacity(mode: BlendMode, opacity: u8) -> BlendOp {
        BlendOp { mode, opacity }
    }

    /// Тот же режим с другой непрозрачностью.
    #[inline(always)]
    pub const fn with_opacity_value(self, opacity: u8) -> BlendOp {
        BlendOp {
            mode: self.mode,
            opacity,
        }
    }

    /// Режим наложения.
    #[inline(always)]
    pub const fn mode(&self) -> BlendMode {
        self.mode
    }

    /// Непрозрачность верхнего пикселя: 255 — без изменения.
    #[inline(always)]
    pub const fn opacity(&self) -> u8 {
        self.opacity
    }

    /// Функция `F(A, B)` режима, где `A` — канал нижнего пикселя, `B` — верхнего.
    #[inline(always)]
    fn blend_fn(self) -> fn(u8, u8) -> i32 {
        match self.mode {
            BlendMode::Normal => f_over,
            BlendMode::Multiply => f_multiply,
            BlendMode::Additive => f_additive,
            BlendMode::ColorBurn => f_color_burn,
            BlendMode::ColorDodge => f_color_dodge,
            BlendMode::Reflect => f_reflect,
            BlendMode::Glow => f_glow,
            BlendMode::Overlay => f_overlay,
            BlendMode::Difference => f_difference,
            BlendMode::Negation => f_negation,
            BlendMode::Lighten => f_lighten,
            BlendMode::Darken => f_darken,
            BlendMode::Screen => f_screen,
            BlendMode::Xor => f_xor,
        }
    }
}

impl From<BlendMode> for BlendOp {
    #[inline(always)]
    fn from(mode: BlendMode) -> BlendOp {
        BlendOp::new(mode)
    }
}

impl CompositionOp for BlendOp {
    #[inline]
    fn apply(&self, dst: ColorBgra, src: ColorBgra) -> ColorBgra {
        let src_alpha = if self.opacity == 255 {
            i32::from(src.a)
        } else {
            scale_255(i32::from(src.a), i32::from(self.opacity))
        };
        blend_pixels(dst, src, src_alpha, self.blend_fn())
    }

    #[inline]
    fn apply_in_place(&self, dst: &mut [ColorBgra], src: &[ColorBgra]) {
        assert_eq!(
            dst.len(),
            src.len(),
            "dst and src must have the same length"
        );
        let f = self.blend_fn();
        let opacity = i32::from(self.opacity);
        for (dst_pixel, src_pixel) in dst.iter_mut().zip(src) {
            let src_alpha = if opacity == 255 {
                i32::from(src_pixel.a)
            } else {
                scale_255(i32::from(src_pixel.a), opacity)
            };
            *dst_pixel = blend_pixels(*dst_pixel, *src_pixel, src_alpha, f);
        }
    }

    #[inline]
    fn apply_span(&self, dst: &mut [ColorBgra], backdrop: &[ColorBgra], src: &[ColorBgra]) {
        assert!(
            dst.len() == backdrop.len() && dst.len() == src.len(),
            "dst, backdrop and src must have the same length"
        );
        let f = self.blend_fn();
        let opacity = i32::from(self.opacity);
        for ((dst_pixel, backdrop_pixel), src_pixel) in dst.iter_mut().zip(backdrop).zip(src) {
            let src_alpha = if opacity == 255 {
                i32::from(src_pixel.a)
            } else {
                scale_255(i32::from(src_pixel.a), opacity)
            };
            *dst_pixel = blend_pixels(*backdrop_pixel, *src_pixel, src_alpha, f);
        }
    }

    #[inline(always)]
    fn mode(&self) -> BlendMode {
        self.mode
    }

    #[inline(always)]
    fn opacity(&self) -> u8 {
        self.opacity
    }
}

/// Размыкание макроса `BLEND(lhs, rhs, F, h, j)` оригинала.
///
/// `lhs` — нижний пиксель, `rhs` — верхний, `src_alpha` — альфа верхнего пикселя
/// после применения непрозрачности, `f` — функция режима.
#[inline(always)]
fn blend_pixels(lhs: ColorBgra, rhs: ColorBgra, src_alpha: i32, f: fn(u8, u8) -> i32) -> ColorBgra {
    // Доля нижнего пикселя, не закрытая верхним: a·(255 − b) / 255.
    let lhs_alpha = i32::from(lhs.a);
    let y = scale_255(lhs_alpha, 255 - src_alpha);
    let total_alpha = y + src_alpha;

    if total_alpha == 0 {
        ColorBgra::from_u32(0)
    } else {
        // Перекрытие: a·b / 255; z — часть верхнего пикселя вне перекрытия.
        let x = scale_255(lhs_alpha, src_alpha);
        let z = src_alpha - x;
        let combine = |lower: u8, upper: u8, mixed: i32| -> i32 {
            (i32::from(lower) * y + i32::from(upper) * z + mixed * x) / total_alpha
        };
        ColorBgra::from_bgra(
            combine(lhs.b, rhs.b, f(lhs.b, rhs.b)) as u8,
            combine(lhs.g, rhs.g, f(lhs.g, rhs.g)) as u8,
            combine(lhs.r, rhs.r, f(lhs.r, rhs.r)) as u8,
            (y + src_alpha) as u8,
        )
    }
}

// Функции режимов: A — канал нижнего пикселя, B — верхнего.
// Оригинал делит через таблицу множителей `masTable`; эквивалентность обычного
// деления доказана в tests/upstream_mas_table.rs.

#[inline(always)]
fn f_over(_a: u8, b: u8) -> i32 {
    i32::from(b)
}

#[inline(always)]
fn f_multiply(a: u8, b: u8) -> i32 {
    scale_255(i32::from(a), i32::from(b))
}

#[inline(always)]
fn f_additive(a: u8, b: u8) -> i32 {
    (i32::from(a) + i32::from(b)).min(255)
}

#[inline(always)]
fn f_color_burn(a: u8, b: u8) -> i32 {
    if b == 0 {
        0
    } else {
        let r = ((255 - i32::from(a)) * 255) / i32::from(b);
        (255 - r).max(0)
    }
}

#[inline(always)]
fn f_color_dodge(a: u8, b: u8) -> i32 {
    if b == 255 {
        255
    } else {
        let r = (i32::from(a) * 255) / (255 - i32::from(b));
        r.min(255)
    }
}

#[inline(always)]
fn f_reflect(a: u8, b: u8) -> i32 {
    if b == 255 {
        255
    } else {
        let r = (i32::from(a) * i32::from(a)) / (255 - i32::from(b));
        r.min(255)
    }
}

#[inline(always)]
fn f_glow(a: u8, b: u8) -> i32 {
    f_reflect(b, a)
}

#[inline(always)]
fn f_overlay(a: u8, b: u8) -> i32 {
    if a < 128 {
        scale_255(2 * i32::from(a), i32::from(b))
    } else {
        255 - scale_255(2 * (255 - i32::from(a)), 255 - i32::from(b))
    }
}

#[inline(always)]
fn f_difference(a: u8, b: u8) -> i32 {
    (i32::from(b) - i32::from(a)).abs()
}

#[inline(always)]
fn f_negation(a: u8, b: u8) -> i32 {
    255 - (255 - i32::from(a) - i32::from(b)).abs()
}

#[inline(always)]
fn f_lighten(a: u8, b: u8) -> i32 {
    i32::from(a.max(b))
}

#[inline(always)]
fn f_darken(a: u8, b: u8) -> i32 {
    i32::from(a.min(b))
}

#[inline(always)]
fn f_screen(a: u8, b: u8) -> i32 {
    let r = scale_255(i32::from(b), i32::from(a));
    i32::from(b) + i32::from(a) - r
}

#[inline(always)]
fn f_xor(a: u8, b: u8) -> i32 {
    i32::from(a ^ b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::scale_byte;

    fn rgba(r: u8, g: u8, b: u8, a: u8) -> ColorBgra {
        ColorBgra::from_bgra(b, g, r, a)
    }

    #[test]
    fn opaque_source_replaces_destination_in_normal_mode() {
        let dst = rgba(10, 20, 30, 255);
        let src = rgba(200, 150, 100, 255);
        assert_eq!(BlendOp::new(BlendMode::Normal).apply(dst, src), src);
        assert_eq!(BlendOp::default().mode(), BlendMode::Normal);
        assert_eq!(BlendOp::from(BlendMode::Normal).apply(dst, src), src);
    }

    #[test]
    fn transparent_source_keeps_destination() {
        let dst = rgba(10, 20, 30, 77);
        for mode in BlendMode::ALL {
            assert_eq!(
                BlendOp::new(mode).apply(dst, ColorBgra::TRANSPARENT),
                dst,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn transparent_destination_takes_source() {
        let src = rgba(10, 20, 30, 77);
        for mode in BlendMode::ALL {
            assert_eq!(
                BlendOp::new(mode).apply(ColorBgra::TRANSPARENT, src),
                src,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn fully_transparent_gives_transparent_black() {
        for mode in BlendMode::ALL {
            assert_eq!(
                BlendOp::new(mode).apply(ColorBgra::TRANSPARENT, ColorBgra::TRANSPARENT),
                ColorBgra::TRANSPARENT
            );
            // Прозрачный пиксель с цветом тоже даёт прозрачный чёрный: цвет теряется.
            assert_eq!(
                BlendOp::new(mode).apply(rgba(1, 2, 3, 0), rgba(4, 5, 6, 0)),
                ColorBgra::TRANSPARENT
            );
        }
    }

    #[test]
    fn half_alpha_over_opaque_black_halves_channels() {
        let src = rgba(200, 200, 200, 128);
        // y = scale(255, 127) = 127, x = scale(255, 128) = 128, z = 0, totalA = 255.
        // Normal: (0·127 + 200·0 + 200·128) / 255 = 100.
        assert_eq!(
            BlendOp::new(BlendMode::Normal).apply(ColorBgra::BLACK, src),
            rgba(100, 100, 100, 255)
        );
        // Multiply: F = scale(0, 200) = 0 → чёрный.
        assert_eq!(
            BlendOp::new(BlendMode::Multiply).apply(ColorBgra::BLACK, src),
            ColorBgra::BLACK
        );
        // Additive: F = min(255, 0 + 200) = 200 → тот же результат, что Normal.
        assert_eq!(
            BlendOp::new(BlendMode::Additive).apply(ColorBgra::BLACK, src),
            rgba(100, 100, 100, 255)
        );
        // Screen: F = B + A − B·A/255 = 200 + 0 − 0 → экранирование с чёрным
        // оставляет источник.
        assert_eq!(
            BlendOp::new(BlendMode::Screen).apply(ColorBgra::BLACK, src),
            rgba(100, 100, 100, 255)
        );
    }

    #[test]
    fn alpha_of_result_is_over_operator() {
        // a = 255·(1 − 128/255) + 128 = 255; при dst.a = 0 → 128.
        let src = rgba(0, 0, 0, 128);
        assert_eq!(
            BlendOp::new(BlendMode::Normal)
                .apply(ColorBgra::TRANSPARENT, src)
                .a,
            128
        );
        let dst = rgba(0, 0, 0, 100);
        let result = BlendOp::new(BlendMode::Normal).apply(dst, src);
        // y = scale(100, 127) = round(100·127/255) = 50; a = 50 + 128 = 178.
        assert_eq!(result.a, 178);
    }

    #[test]
    fn opacity_scales_source_alpha() {
        let dst = rgba(50, 60, 70, 255);
        let src = rgba(200, 210, 220, 255);
        // opacity = 255 — источник без изменений.
        assert_eq!(
            BlendOp::with_opacity(BlendMode::Normal, 255).apply(dst, src),
            src
        );
        // opacity = 0 — источник исчезает.
        assert_eq!(
            BlendOp::with_opacity(BlendMode::Normal, 0).apply(dst, src),
            dst
        );
        // opacity = 128: y = scale(255, 127) = 127, z = 0, x = 128 →
        // (50·127 + 200·128) / 255 = 125.
        let result = BlendOp::with_opacity(BlendMode::Normal, 128).apply(dst, src);
        assert_eq!(result, rgba(125, 135, 145, 255));
        assert_eq!(result.r, 125);
        assert_eq!(
            BlendOp::new(BlendMode::Normal)
                .with_opacity_value(0)
                .apply(dst, src),
            dst
        );
        assert_eq!(
            BlendOp::with_opacity(BlendMode::Xor, 7).mode(),
            BlendMode::Xor
        );
        assert_eq!(BlendOp::with_opacity(BlendMode::Xor, 7).opacity(), 7);
    }

    #[test]
    fn blend_functions_match_definitions() {
        assert_eq!(f_multiply(255, 255), 255);
        assert_eq!(f_multiply(128, 128), 64);
        assert_eq!(f_additive(200, 100), 255);
        assert_eq!(f_additive(200, 55), 255);
        assert_eq!(f_additive(200, 54), 254);
        // ColorBurn: 255 − (255 − A)·255 / B.
        assert_eq!(f_color_burn(200, 255), 200);
        assert_eq!(f_color_burn(0, 0), 0);
        assert_eq!(
            f_color_burn(128, 64),
            0,
            "результат не бывает отрицательным"
        );
        // ColorDodge: min(255, A·255 / (255 − B)).
        assert_eq!(f_color_dodge(100, 0), 100);
        assert_eq!(f_color_dodge(100, 255), 255);
        assert_eq!(f_color_dodge(128, 128), 255);
        // Reflect: min(255, A² / (255 − B)).
        assert_eq!(f_reflect(200, 0), 156);
        assert_eq!(f_reflect(200, 255), 255);
        assert_eq!(f_glow(255, 200), 255, "Glow(A, B) = Reflect(B, A)");
        // Overlay: тёмный нижний канал умножается, светлый экранируется.
        assert_eq!(f_overlay(100, 100), 78, "scale(200, 100)");
        assert_eq!(f_overlay(128, 100), 101, "255 − scale(254, 155)");
        assert_eq!(f_overlay(0, 100), 0, "чёрный нижний канал остаётся чёрным");
        assert_eq!(
            f_overlay(255, 100),
            255,
            "белый нижний канал остаётся белым"
        );
        assert_eq!(f_difference(10, 200), 190);
        assert_eq!(f_difference(200, 10), 190);
        assert_eq!(f_negation(10, 20), 30, "255 − |255 − 10 − 20|");
        assert_eq!(f_negation(200, 100), 210, "255 − |255 − 200 − 100|");
        assert_eq!(f_lighten(10, 200), 200);
        assert_eq!(f_darken(10, 200), 10);
        assert_eq!(f_screen(200, 100), 200 + 100 - scale_255(100, 200));
        assert_eq!(f_xor(0b1100, 0b1010), 0b0110);
    }

    #[test]
    fn row_variants_match_single_pixel() {
        let backdrop = [rgba(10, 20, 30, 77), rgba(200, 0, 0, 0), ColorBgra::BLACK];
        let src = [
            rgba(1, 2, 3, 200),
            rgba(9, 9, 9, 128),
            rgba(255, 255, 255, 255),
        ];
        for mode in BlendMode::ALL {
            for opacity in [255u8, 128, 0] {
                let op = BlendOp::with_opacity(mode, opacity);
                let single: Vec<_> = backdrop
                    .iter()
                    .zip(src.iter())
                    .map(|(d, s)| op.apply(*d, *s))
                    .collect();

                let mut in_place = backdrop;
                op.apply_in_place(&mut in_place, &src);
                assert_eq!(in_place.as_slice(), single.as_slice(), "{mode:?} {opacity}");

                let mut span = [ColorBgra::TRANSPARENT; 3];
                op.apply_span(&mut span, &backdrop, &src);
                assert_eq!(span.as_slice(), single.as_slice(), "{mode:?} {opacity}");
            }
        }
    }

    #[test]
    fn result_alpha_is_over_operator() {
        // a = a_dst·(255 − a_src)/255 + a_src при любом режиме и любых каналах.
        for mode in BlendMode::ALL {
            for dst_a in [0u8, 1, 2, 100, 127, 128, 200, 254, 255] {
                for src_a in [0u8, 1, 64, 127, 128, 129, 254, 255] {
                    for (dst_c, src_c) in [(0u8, 255u8), (255, 0), (128, 128), (1, 254)] {
                        let dst = rgba(dst_c, 255 - dst_c, dst_c, dst_a);
                        let src = rgba(255 - src_c, src_c, src_c, src_a);
                        let result = BlendOp::new(mode).apply(dst, src);
                        let expected_alpha = scale_byte(dst_a, 255 - src_a) + src_a;
                        assert_eq!(result.a, expected_alpha, "{mode:?} {dst_a} {src_a}");
                        // Прозрачный результат — прозрачный чёрный.
                        if expected_alpha == 0 {
                            assert_eq!(result, ColorBgra::TRANSPARENT, "{mode:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn names_are_stable() {
        let names: Vec<_> = BlendMode::ALL.iter().map(|mode| mode.name()).collect();
        assert_eq!(
            names,
            [
                "Normal",
                "Multiply",
                "Additive",
                "ColorBurn",
                "ColorDodge",
                "Reflect",
                "Glow",
                "Overlay",
                "Difference",
                "Negation",
                "Lighten",
                "Darken",
                "Screen",
                "Xor"
            ]
        );
    }
}
