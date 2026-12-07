//! Пиксель и операции с цветом.
//!
//! Перенос структуры `PaintDotNet.ColorBgra` из paint.net 3.36.7 (`Core/ColorBgra.cs`).

use crate::CoreError;
use crate::util::{
    clamp_to_byte_f32, clamp_to_byte_f64, clamp_to_byte_i32, lerp_f32, lerp_f64, scale_byte,
};

/// 32-битный цвет: 4 байта в порядке B, G, R, A.
///
/// Альфа-канал прямой (не premultiplied): R, G и B задают цвет независимо от прозрачности.
/// В памяти занимает ровно 4 байта в порядке [`ColorBgra::b`], [`ColorBgra::g`],
/// [`ColorBgra::r`], [`ColorBgra::a`], поэтому буфер пикселей можно передавать
/// графическому API как есть.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ColorBgra {
    /// Синий канал.
    pub b: u8,
    /// Зелёный канал.
    pub g: u8,
    /// Красный канал.
    pub r: u8,
    /// Альфа-канал: 0 — полностью прозрачный, 255 — непрозрачный.
    pub a: u8,
}

impl ColorBgra {
    /// Полностью прозрачный белый, `0x00FFFFFF` — как `System.Drawing.Color.Transparent`.
    ///
    /// Это значение оригинал возвращает там, где «цвета нет»: у полностью прозрачного
    /// пикселя цвет не определён, и оригинал выбирает белый.
    pub const TRANSPARENT: ColorBgra = ColorBgra::from_bgra(255, 255, 255, 0);
    /// Нулевые байты: полностью прозрачный чёрный, `0x00000000`.
    ///
    /// Так обозначается «пустой» результат в формулах наложения: при нулевой альфе
    /// результата оригинал обнуляет и цвет.
    pub const ZERO: ColorBgra = ColorBgra::from_u32(0);
    /// Чёрный, непрозрачный.
    pub const BLACK: ColorBgra = ColorBgra::from_bgr(0, 0, 0);
    /// Белый, непрозрачный.
    pub const WHITE: ColorBgra = ColorBgra::from_bgr(255, 255, 255);

    /// Цвет из каналов.
    #[inline(always)]
    pub const fn from_bgra(b: u8, g: u8, r: u8, a: u8) -> ColorBgra {
        ColorBgra { b, g, r, a }
    }

    /// Непрозрачный цвет из каналов.
    #[inline(always)]
    pub const fn from_bgr(b: u8, g: u8, r: u8) -> ColorBgra {
        ColorBgra { b, g, r, a: 255 }
    }

    /// Цвет из упакованного значения: младший байт — B, старший — A.
    #[inline(always)]
    pub const fn from_u32(bgra: u32) -> ColorBgra {
        ColorBgra {
            b: (bgra & 0xff) as u8,
            g: ((bgra >> 8) & 0xff) as u8,
            r: ((bgra >> 16) & 0xff) as u8,
            a: (bgra >> 24) as u8,
        }
    }

    /// Цвет из упакованного значения, лежащего в памяти как [`ColorBgra::b`], [`ColorBgra::g`],
    /// [`ColorBgra::r`], [`ColorBgra::a`] подряд.
    #[inline(always)]
    pub const fn from_le_bytes(bytes: [u8; 4]) -> ColorBgra {
        ColorBgra::from_u32(u32::from_le_bytes(bytes))
    }

    /// Каналы в виде упакованного значения: младший байт — B, старший — A.
    #[inline(always)]
    pub const fn to_u32(self) -> u32 {
        self.b as u32 | (self.g as u32) << 8 | (self.r as u32) << 16 | (self.a as u32) << 24
    }

    /// Цвет из целых каналов, значения вне `[0, 255]` усекаются до границ.
    #[inline(always)]
    pub const fn from_bgra_clamped_i32(b: i32, g: i32, r: i32, a: i32) -> ColorBgra {
        ColorBgra::from_bgra(
            clamp_to_byte_i32(b),
            clamp_to_byte_i32(g),
            clamp_to_byte_i32(r),
            clamp_to_byte_i32(a),
        )
    }

    /// Цвет из дробных каналов: значения вне `[0, 255]` усекаются до границ,
    /// дробная часть отбрасывается.
    #[inline(always)]
    pub const fn from_bgra_clamped_f32(b: f32, g: f32, r: f32, a: f32) -> ColorBgra {
        ColorBgra::from_bgra(
            clamp_to_byte_f32(b),
            clamp_to_byte_f32(g),
            clamp_to_byte_f32(r),
            clamp_to_byte_f32(a),
        )
    }

    /// Цвет из 24-битного значения `0x00RRGGBB` с альфой 255.
    ///
    /// # Errors
    ///
    /// [`CoreError::OpaqueValueOutOfRange`], если `bgr` вне `[0, 0xffffff]`.
    pub const fn from_opaque_i32(bgr: i32) -> Result<ColorBgra, CoreError> {
        match bgr {
            0..=0xff_ffff => Ok(ColorBgra::from_bgra(
                (bgr & 0xff) as u8,
                ((bgr >> 8) & 0xff) as u8,
                ((bgr >> 16) & 0xff) as u8,
                255,
            )),
            _ => Err(CoreError::OpaqueValueOutOfRange(bgr)),
        }
    }

    /// Значение `0x00RRGGBB` для непрозрачного цвета.
    ///
    /// # Errors
    ///
    /// [`CoreError::AlphaNotOpaque`], если альфа не равна 255.
    pub const fn to_opaque_i32(self) -> Result<i32, CoreError> {
        match self.a {
            255 => Ok((self.to_u32() & 0xff_ffff) as i32),
            alpha => Err(CoreError::AlphaNotOpaque(alpha)),
        }
    }

    /// Тот же цвет с другой альфой.
    #[inline(always)]
    pub const fn new_alpha(self, new_a: u8) -> ColorBgra {
        ColorBgra { a: new_a, ..self }
    }

    /// Яркость по Recommendation ITU-R BT.601 с учётом только R, G, B.
    pub fn intensity(self) -> f64 {
        (0.114 * self.b as f64 + 0.587 * self.g as f64 + 0.299 * self.r as f64) / 255.0
    }

    /// [`ColorBgra::intensity`], округлённая до байта.
    #[inline(always)]
    pub const fn intensity_byte(self) -> u8 {
        ((7471 * self.b as u32 + 38470 * self.g as u32 + 19595 * self.r as u32) >> 16) as u8
    }

    /// Наибольший из каналов R, G, B.
    #[inline(always)]
    pub const fn max_color_channel_value(self) -> u8 {
        let max = if self.b > self.g { self.b } else { self.g };
        if max > self.r { max } else { self.r }
    }

    /// Среднее каналов R, G, B, усечённое до целого.
    #[inline(always)]
    pub const fn average_color_channel_value(self) -> u8 {
        ((self.b as u32 + self.g as u32 + self.r as u32) / 3) as u8
    }

    /// Смешивает два цвета: `cb` берётся с альфой `cb_alpha` вместо собственной.
    #[allow(clippy::manual_checked_ops)] // ветвление повторяет оригинал
    pub fn blend(ca: ColorBgra, cb: ColorBgra, cb_alpha: u8) -> ColorBgra {
        let ca_a = scale_byte(255 - cb_alpha, ca.a) as u32;
        let cb_a = scale_byte(cb_alpha, cb.a) as u32;
        let cb_at = ca_a + cb_a;

        if cb_at == 0 {
            ColorBgra::from_bgra(0, 0, 0, 0)
        } else {
            let r = (ca.r as u32 * ca_a + cb.r as u32 * cb_a) / cb_at;
            let g = (ca.g as u32 * ca_a + cb.g as u32 * cb_a) / cb_at;
            let b = (ca.b as u32 * ca_a + cb.b as u32 * cb_a) / cb_at;
            ColorBgra::from_bgra(b as u8, g as u8, r as u8, cb_at as u8)
        }
    }

    /// Интерполирует каналы по отдельности в арифметике `f32`, без учёта альфы.
    pub fn lerp_f32(from: ColorBgra, to: ColorBgra, frac: f32) -> ColorBgra {
        ColorBgra::from_bgra(
            clamp_to_byte_f32(lerp_f32(from.b as f32, to.b as f32, frac)),
            clamp_to_byte_f32(lerp_f32(from.g as f32, to.g as f32, frac)),
            clamp_to_byte_f32(lerp_f32(from.r as f32, to.r as f32, frac)),
            clamp_to_byte_f32(lerp_f32(from.a as f32, to.a as f32, frac)),
        )
    }

    /// Интерполирует каналы по отдельности в арифметике `f64`, без учёта альфы.
    pub fn lerp_f64(from: ColorBgra, to: ColorBgra, frac: f64) -> ColorBgra {
        ColorBgra::from_bgra(
            clamp_to_byte_f64(lerp_f64(from.b as f64, to.b as f64, frac)),
            clamp_to_byte_f64(lerp_f64(from.g as f64, to.g as f64, frac)),
            clamp_to_byte_f64(lerp_f64(from.r as f64, to.r as f64, frac)),
            clamp_to_byte_f64(lerp_f64(from.a as f64, to.a as f64, frac)),
        )
    }

    /// Смешивает четыре цвета с весами — 16-битными числами с фиксированной точкой,
    /// в сумме дающими 65536.
    ///
    /// Вычисления повторяют оригинал: веса могут быть любыми, переполнение 32-битных
    /// сумм происходит так же, как в C# без проверки переполнения.
    #[allow(clippy::too_many_arguments)] // сигнатура повторяет оригинал: четыре пары цвет-вес
    pub fn blend_colors_4w16ip(
        c1: ColorBgra,
        w1: u32,
        c2: ColorBgra,
        w2: u32,
        c3: ColorBgra,
        w3: u32,
        c4: ColorBgra,
        w4: u32,
    ) -> ColorBgra {
        const WW: u32 = 32768;
        let weighted_alpha = |c: ColorBgra, w: u32| u32::from(c.a).wrapping_mul(w);
        let af = weighted_alpha(c1, w1)
            .wrapping_add(weighted_alpha(c2, w2))
            .wrapping_add(weighted_alpha(c3, w3))
            .wrapping_add(weighted_alpha(c4, w4));
        let a = af.wrapping_add(WW) >> 16;

        if a == 0 {
            ColorBgra::from_bgra(0, 0, 0, 0)
        } else {
            let term = |c: ColorBgra, w: u32, channel: fn(ColorBgra) -> u8| -> u64 {
                u64::from(c.a) * u64::from(channel(c)) * u64::from(w)
            };
            let sum = |channel: fn(ColorBgra) -> u8| -> u64 {
                term(c1, w1, channel)
                    + term(c2, w2, channel)
                    + term(c3, w3, channel)
                    + term(c4, w4, channel)
            };
            let af64 = u64::from(af);
            ColorBgra::from_bgra(
                (sum(|c| c.b) / af64) as u8,
                (sum(|c| c.g) / af64) as u8,
                (sum(|c| c.r) / af64) as u8,
                a as u8,
            )
        }
    }

    /// Смешивает цвета с целыми весами: сумма весов принимается за 1.
    ///
    /// # Errors
    ///
    /// [`CoreError::LengthMismatch`], если длины массивов различаются;
    /// [`CoreError::ZeroWeightSum`], если все веса нулевые.
    pub fn blend_colors_waip(
        colors: &[ColorBgra],
        weights: &[u32],
    ) -> Result<ColorBgra, CoreError> {
        if colors.len() != weights.len() {
            return Err(CoreError::LengthMismatch {
                colors: colors.len(),
                weights: weights.len(),
            });
        }
        if colors.is_empty() {
            return Ok(ColorBgra::ZERO);
        }

        let mut wsum: i64 = 0;
        let mut asum: i64 = 0;
        for (color, weight) in colors.iter().zip(weights) {
            wsum += i64::from(*weight);
            // В оригинале byte * uint вычисляется в uint и переполняется по модулю 2^32
            // (проверено на коде оригинала). При больших весах это меняет результат.
            asum += i64::from(u32::from(color.a).wrapping_mul(*weight));
        }

        if wsum == 0 {
            return Err(CoreError::ZeroWeightSum);
        }

        let a = ((asum + (wsum >> 1)) / wsum) as u32;

        if a == 0 {
            return Ok(ColorBgra::ZERO);
        }

        let (mut b, mut g, mut r) = (0i64, 0i64, 0i64);
        for (color, weight) in colors.iter().zip(weights) {
            let aw = i64::from(color.a) * i64::from(*weight);
            b += aw * i64::from(color.b);
            g += aw * i64::from(color.g);
            r += aw * i64::from(color.r);
        }

        // Оригинал складывает каналы как uint без контроля переполнения: канал, не
        // уместившийся в байт, переносится в соседние.
        let (b, g, r) = ((b / asum) as u32, (g / asum) as u32, (r / asum) as u32);
        Ok(ColorBgra::from_u32(
            b.wrapping_add(g << 8)
                .wrapping_add(r << 16)
                .wrapping_add(a << 24),
        ))
    }

    /// Смешивает цвета с дробными весами: сумма весов принимается за 1.
    ///
    /// # Errors
    ///
    /// [`CoreError::LengthMismatch`], если длины массивов различаются.
    pub fn blend_colors_wfp(colors: &[ColorBgra], weights: &[f64]) -> Result<ColorBgra, CoreError> {
        if colors.len() != weights.len() {
            return Err(CoreError::LengthMismatch {
                colors: colors.len(),
                weights: weights.len(),
            });
        }
        if colors.is_empty() {
            return Ok(ColorBgra::TRANSPARENT);
        }

        let mut wsum = 0.0;
        let mut asum = 0.0;
        for (color, weight) in colors.iter().zip(weights) {
            wsum += weight;
            asum += f64::from(color.a) * weight;
        }

        let a = asum / wsum;
        let a_mult_wsum = a * wsum;

        if asum == 0.0 {
            return Ok(ColorBgra::from_bgra(0, 0, 0, a as u8));
        }

        let (mut b, mut g, mut r) = (0.0, 0.0, 0.0);
        for (color, weight) in colors.iter().zip(weights) {
            // Порядок умножения как в оригинале: (a·канал)·вес. Произведение байтов точно,
            // поэтому округляется один раз; другой порядок дал бы расхождение в младшем бите.
            b += f64::from(color.a) * f64::from(color.b) * weight;
            g += f64::from(color.a) * f64::from(color.g) * weight;
            r += f64::from(color.a) * f64::from(color.r) * weight;
        }

        Ok(ColorBgra::from_bgra(
            (b / a_mult_wsum) as u8,
            (g / a_mult_wsum) as u8,
            (r / a_mult_wsum) as u8,
            a as u8,
        ))
    }

    /// Смешивает цвета с равными весами.
    pub fn blend_equal(colors: &[ColorBgra]) -> ColorBgra {
        if colors.is_empty() {
            return ColorBgra::TRANSPARENT;
        }

        let a_sum: u64 = colors.iter().map(|color| u64::from(color.a)).sum();
        let a = (a_sum / colors.len() as u64) as u8;

        if a_sum == 0 {
            return ColorBgra::from_bgra(0, 0, 0, 0);
        }

        let weighted = |channel: fn(&ColorBgra) -> u8| -> u64 {
            colors
                .iter()
                .map(|color| u64::from(color.a) * u64::from(channel(color)))
                .sum()
        };

        ColorBgra::from_bgra(
            (weighted(|c| c.b) / a_sum) as u8,
            (weighted(|c| c.g) / a_sum) as u8,
            (weighted(|c| c.r) / a_sum) as u8,
            a,
        )
    }

    /// Запись цвета в шестнадцатеричном виде `AARRGGBB` прописными буквами.
    ///
    /// В этом виде paint.net хранит цвета в настройках.
    pub fn to_hex_string(self) -> String {
        format!("{:02X}{:02X}{:02X}{:02X}", self.a, self.r, self.g, self.b)
    }

    /// Читает цвет из записи [`ColorBgra::to_hex_string`].
    ///
    /// # Errors
    ///
    /// [`CoreError::InvalidHexString`], если строка не является шестнадцатеричной
    /// записью 32-битного числа. Пробелы по краям и префикс `0x` допускаются, как в
    /// `System.Convert.ToUInt32`.
    pub fn parse_hex_string(hex_string: &str) -> Result<ColorBgra, CoreError> {
        let trimmed = hex_string.trim();
        let digits = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);
        u32::from_str_radix(digits, 16)
            .map(ColorBgra::from_u32)
            .map_err(|_| CoreError::InvalidHexString)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_and_unpack() {
        let color = ColorBgra::from_bgra(1, 2, 3, 4);
        assert_eq!(color.to_u32(), 0x0403_0201);
        assert_eq!(ColorBgra::from_u32(0x0403_0201), color);
        assert_eq!(ColorBgra::from_le_bytes([1, 2, 3, 4]), color);
        assert_eq!(bytemuck::bytes_of(&color), &[1, 2, 3, 4]);
        assert_eq!(std::mem::size_of::<ColorBgra>(), 4);
    }

    #[test]
    fn opaque_int32_round_trip() {
        let color = ColorBgra::from_opaque_i32(0x0012_3456).unwrap();
        assert_eq!(color, ColorBgra::from_bgra(0x56, 0x34, 0x12, 255));
        assert_eq!(color.to_opaque_i32(), Ok(0x0012_3456));
        assert_eq!(
            ColorBgra::from_opaque_i32(0x1_00_00_00),
            Err(CoreError::OpaqueValueOutOfRange(0x1_00_00_00))
        );
        assert_eq!(
            ColorBgra::TRANSPARENT.to_opaque_i32(),
            Err(CoreError::AlphaNotOpaque(0))
        );
    }

    #[test]
    fn intensity_matches_formula() {
        assert_eq!(ColorBgra::WHITE.intensity(), 1.0);
        assert_eq!(ColorBgra::BLACK.intensity(), 0.0);
        assert_eq!(ColorBgra::WHITE.intensity_byte(), 255);
        assert_eq!(ColorBgra::BLACK.intensity_byte(), 0);
        let red = ColorBgra::from_bgr(0, 0, 255);
        assert!((red.intensity() - 0.299).abs() < 1e-12);
        assert_eq!(red.intensity_byte(), 76);
    }

    #[test]
    fn channel_statistics() {
        let color = ColorBgra::from_bgra(10, 20, 30, 0);
        assert_eq!(color.max_color_channel_value(), 30);
        assert_eq!(color.average_color_channel_value(), 20);
        assert_eq!(color.new_alpha(7), ColorBgra::from_bgra(10, 20, 30, 7));
        assert_eq!(
            ColorBgra::from_bgra_clamped_i32(-1, 256, 7, 300),
            ColorBgra::from_bgra(0, 255, 7, 255)
        );
        assert_eq!(
            ColorBgra::from_bgra_clamped_f32(1.9, -0.5, 255.4, 70.0),
            ColorBgra::from_bgra(1, 0, 255, 70)
        );
    }

    #[test]
    fn blend_uses_the_replacement_alpha() {
        // cb_alpha = 0: остаётся ca с альфой, уменьшенной на 0/255.
        let ca = ColorBgra::from_bgra(10, 20, 30, 200);
        let cb = ColorBgra::from_bgra(200, 150, 100, 255);
        assert_eq!(ColorBgra::blend(ca, cb, 0), ca);
        // cb_alpha = 255: остаётся cb, альфа ca не участвует.
        assert_eq!(ColorBgra::blend(ca, cb, 255), cb);
        // Всё прозрачное — прозрачный чёрный.
        let clear = ColorBgra::TRANSPARENT;
        assert_eq!(ColorBgra::blend(clear, clear, 128), ColorBgra::from_u32(0));
    }

    #[test]
    fn blend_matches_hand_computed_value() {
        let ca = ColorBgra::from_bgra(0, 0, 0, 255);
        let cb = ColorBgra::from_bgra(200, 200, 200, 255);
        // Альфы: caA = scale(255 - 128, 255) = 127, cbA = scale(128, 255) = 128.
        // Канал: (0·127 + 200·128) / 255.
        let blended = ColorBgra::blend(ca, cb, 128);
        assert_eq!(
            blended,
            ColorBgra::from_bgra(
                (200u32 * 128 / 255) as u8,
                (200u32 * 128 / 255) as u8,
                (200u32 * 128 / 255) as u8,
                255
            )
        );
    }

    #[test]
    fn lerp_endpoints_and_middle() {
        let black = ColorBgra::BLACK;
        let white = ColorBgra::WHITE;
        assert_eq!(ColorBgra::lerp_f64(black, white, 0.0), black);
        assert_eq!(ColorBgra::lerp_f64(black, white, 1.0), white);
        // 255·0,5 = 127,5 → усечение даёт 127.
        assert_eq!(ColorBgra::lerp_f64(black, white, 0.5).b, 127);
        assert_eq!(ColorBgra::lerp_f64(black, white, 2.0), white);
        assert_eq!(ColorBgra::lerp_f64(black, white, -1.0), black);
        assert_eq!(ColorBgra::lerp_f32(black, white, 0.5).b, 127);
    }

    #[test]
    fn blend_four_equal_weights_averages() {
        let colors = [
            ColorBgra::from_bgra(100, 0, 0, 255),
            ColorBgra::from_bgra(0, 100, 0, 255),
            ColorBgra::from_bgra(0, 0, 100, 255),
            ColorBgra::from_bgra(40, 40, 40, 255),
        ];
        let blended = ColorBgra::blend_colors_4w16ip(
            colors[0], 16384, colors[1], 16384, colors[2], 16384, colors[3], 16384,
        );
        assert_eq!(blended, ColorBgra::from_bgra(35, 35, 35, 255));
    }

    #[test]
    fn weighted_blends_match_hand_computed_values() {
        let colors = [
            ColorBgra::from_bgra(255, 0, 0, 255),
            ColorBgra::from_bgra(0, 255, 0, 128),
            ColorBgra::from_bgra(0, 0, 255, 64),
        ];
        // wsum = 114688, asum = 21954560; asum / wsum = 191,42.
        // b = 255·255·65536 / asum = 194,09; g = 48,72; r = 12,18.
        let integer = ColorBgra::blend_colors_waip(&colors, &[65536, 32768, 16384]).unwrap();
        assert_eq!(integer, ColorBgra::from_bgra(194, 48, 12, 191));
        let float = ColorBgra::blend_colors_wfp(&colors, &[65536.0, 32768.0, 16384.0]).unwrap();
        assert_eq!(float, ColorBgra::from_bgra(194, 48, 12, 191));

        // Где дробная часть альфы >= 0,5, версии расходятся: целая округляет
        // альфу вверх, дробная усекает. asum = 3, wsum = 2.
        let pair = [
            ColorBgra::from_bgra(30, 0, 0, 1),
            ColorBgra::from_bgra(60, 0, 0, 2),
        ];
        assert_eq!(
            ColorBgra::blend_colors_waip(&pair, &[1, 1]).unwrap(),
            ColorBgra::from_bgra(50, 0, 0, 2)
        );
        assert_eq!(
            ColorBgra::blend_colors_wfp(&pair, &[1.0, 1.0]).unwrap(),
            ColorBgra::from_bgra(50, 0, 0, 1)
        );
    }

    #[test]
    fn weighted_blends_handle_degenerate_input() {
        let colors = [ColorBgra::TRANSPARENT, ColorBgra::TRANSPARENT];
        assert_eq!(
            ColorBgra::blend_colors_waip(&colors, &[1, 2]).unwrap(),
            ColorBgra::from_u32(0)
        );
        assert_eq!(
            ColorBgra::blend_colors_waip(&colors, &[0, 0]),
            Err(CoreError::ZeroWeightSum)
        );
        assert_eq!(
            ColorBgra::blend_colors_wfp(&colors, &[0.0, 0.0]).unwrap(),
            ColorBgra::from_bgra(0, 0, 0, 0)
        );
        assert_eq!(
            ColorBgra::blend_colors_waip(&colors, &[1]),
            Err(CoreError::LengthMismatch {
                colors: 2,
                weights: 1
            })
        );
        assert_eq!(
            ColorBgra::blend_colors_wfp(&colors, &[1.0]),
            Err(CoreError::LengthMismatch {
                colors: 2,
                weights: 1
            })
        );
        assert_eq!(
            ColorBgra::blend_colors_waip(&[], &[]).unwrap(),
            ColorBgra::from_u32(0)
        );
        assert_eq!(
            ColorBgra::blend_colors_wfp(&[], &[]).unwrap(),
            ColorBgra::TRANSPARENT
        );
    }

    #[test]
    fn constants_match_the_original() {
        // Значения сняты с оригинала (verify/units/color-bgra, случаи BlendEqual и
        // BlendColorsWFP с пустым набором).
        assert_eq!(ColorBgra::TRANSPARENT.to_u32(), 0x00ff_ffff);
        assert_eq!(ColorBgra::ZERO.to_u32(), 0);
        assert_eq!(ColorBgra::default(), ColorBgra::ZERO);
    }

    #[test]
    fn integer_weights_overflow_like_the_original() {
        // Случай из записи оригинала: byte * uint в C# переполняется по модулю 2^32,
        // поэтому 127·2147483647 превращается в 2147483521, альфа выходит равной 1,
        // каналы — 32385, и при упаковке каналы переносятся друг в друга.
        let colors = [
            ColorBgra::from_u32(0x7fff_ffff),
            ColorBgra::from_u32(0x0000_002a),
        ];
        assert_eq!(
            ColorBgra::blend_colors_waip(&colors, &[2_147_483_647, 1]).unwrap(),
            ColorBgra::from_u32(0x7fff_ff81)
        );
    }

    #[test]
    fn equal_weight_blend() {
        assert_eq!(ColorBgra::blend_equal(&[]), ColorBgra::TRANSPARENT);
        let colors = [
            ColorBgra::from_bgra(200, 0, 0, 255),
            ColorBgra::from_bgra(100, 0, 0, 255),
        ];
        assert_eq!(
            ColorBgra::blend_equal(&colors),
            ColorBgra::from_bgra(150, 0, 0, 255)
        );
        // Альфа усредняется, цвет взвешивается по альфе.
        let faded = [
            ColorBgra::from_bgra(200, 0, 0, 255),
            ColorBgra::from_bgra(100, 0, 0, 0),
        ];
        assert_eq!(
            ColorBgra::blend_equal(&faded),
            ColorBgra::from_bgra(200, 0, 0, 127)
        );
    }

    #[test]
    fn hex_string_round_trip() {
        let color = ColorBgra::from_bgra(0xab, 0xcd, 0xef, 0x12);
        assert_eq!(color.to_hex_string(), "12EFCDAB");
        assert_eq!(ColorBgra::parse_hex_string("12EFCDAB").unwrap(), color);
        assert_eq!(ColorBgra::parse_hex_string(" 0x12efcdab ").unwrap(), color);
        assert!(ColorBgra::parse_hex_string("nothex").is_err());
        assert!(ColorBgra::parse_hex_string("").is_err());
    }
}
