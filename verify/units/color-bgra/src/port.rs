//! Порт `Adapters/ColorBgraOps.cs`: статические функции `ColorBgra`.
//!
//! Вычисления делает `paintrust-core` (`color.rs`), перенесённый из того же файла
//! оригинала (`Core/ColorBgra.cs`). Здесь только преобразование аргументов моста в типы
//! ядра и обратно. Цвет идёт упакованным значением `ColorBgra.Bgra`: младший байт — B,
//! затем G, R, старший — A.

#![forbid(unsafe_code)]

use paintrust_core::{ColorBgra, CoreError};

/// Ошибка ядра в виде «ТипИсключения: сообщение» — как её видит вызывающий оригинал.
fn core_error(error: CoreError) -> String {
    format!("{}: {error}", error.exception_name())
}

/// Аргумент типа `uint` оригинала.
fn uint_arg(value: i64, name: &str) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| format!("System.OverflowException: {name} must fit in uint"))
}

/// Аргумент типа `int` оригинала.
fn int_arg(value: i64, name: &str) -> Result<i32, String> {
    i32::try_from(value).map_err(|_| format!("System.OverflowException: {name} must fit in int"))
}

/// Аргумент типа `byte` оригинала.
fn byte_arg(value: i64, name: &str) -> Result<u8, String> {
    u8::try_from(value).map_err(|_| format!("System.OverflowException: {name} must fit in byte"))
}

/// Упакованный цвет оригинала.
fn color_arg(value: i64) -> Result<ColorBgra, String> {
    uint_arg(value, "color").map(ColorBgra::from_u32)
}

/// Массив упакованных цветов.
fn colors_arg(values: &[i64]) -> Result<Vec<ColorBgra>, String> {
    values.iter().map(|value| color_arg(*value)).collect()
}

fn packed(color: ColorBgra) -> i64 {
    i64::from(color.to_u32())
}

/// Port of `BgraToUInt32` (`Adapters/ColorBgraOps.cs:18`).
pub fn bgra_to_u_int32(b: i64, g: i64, r: i64, a: i64) -> Result<i64, String> {
    Ok(packed(ColorBgra::from_bgra(
        byte_arg(b, "b")?,
        byte_arg(g, "g")?,
        byte_arg(r, "r")?,
        byte_arg(a, "a")?,
    )))
}

/// Port of `FromBgraClampedInt32` (`Adapters/ColorBgraOps.cs:23`).
pub fn from_bgra_clamped_int32(b: i64, g: i64, r: i64, a: i64) -> Result<i64, String> {
    Ok(packed(ColorBgra::from_bgra_clamped_i32(
        int_arg(b, "b")?,
        int_arg(g, "g")?,
        int_arg(r, "r")?,
        int_arg(a, "a")?,
    )))
}

/// Port of `FromBgraClampedSingle` (`Adapters/ColorBgraOps.cs:28`).
pub fn from_bgra_clamped_single(b: f64, g: f64, r: f64, a: f64) -> Result<i64, String> {
    // Оригинал принимает float и усекает к байту в одинарной точности.
    Ok(packed(ColorBgra::from_bgra_clamped_f32(
        b as f32, g as f32, r as f32, a as f32,
    )))
}

/// Port of `FromOpaqueInt32` (`Adapters/ColorBgraOps.cs:34`).
pub fn from_opaque_int32(bgr: i64) -> Result<i64, String> {
    ColorBgra::from_opaque_i32(int_arg(bgr, "bgr")?)
        .map(packed)
        .map_err(core_error)
}

/// Port of `ToOpaqueInt32` (`Adapters/ColorBgraOps.cs:40`).
pub fn to_opaque_int32(value: i64) -> Result<i64, String> {
    color_arg(value)?
        .to_opaque_i32()
        .map(i64::from)
        .map_err(core_error)
}

/// Port of `NewAlpha` (`Adapters/ColorBgraOps.cs:45`).
pub fn new_alpha(value: i64, new_a: i64) -> Result<i64, String> {
    Ok(packed(
        color_arg(value)?.new_alpha(byte_arg(new_a, "newA")?),
    ))
}

/// Port of `GetIntensity` (`Adapters/ColorBgraOps.cs:50`).
pub fn get_intensity(value: i64) -> Result<f64, String> {
    Ok(color_arg(value)?.intensity())
}

/// Port of `GetIntensityByte` (`Adapters/ColorBgraOps.cs:55`).
pub fn get_intensity_byte(value: i64) -> Result<i64, String> {
    Ok(i64::from(color_arg(value)?.intensity_byte()))
}

/// Port of `GetMaxColorChannelValue` (`Adapters/ColorBgraOps.cs:60`).
pub fn get_max_color_channel_value(value: i64) -> Result<i64, String> {
    Ok(i64::from(color_arg(value)?.max_color_channel_value()))
}

/// Port of `GetAverageColorChannelValue` (`Adapters/ColorBgraOps.cs:65`).
pub fn get_average_color_channel_value(value: i64) -> Result<i64, String> {
    Ok(i64::from(color_arg(value)?.average_color_channel_value()))
}

/// Port of `BlendWithAlpha` (`Adapters/ColorBgraOps.cs:71`).
pub fn blend_with_alpha(ca: i64, cb: i64, cb_alpha: i64) -> Result<i64, String> {
    Ok(packed(ColorBgra::blend(
        color_arg(ca)?,
        color_arg(cb)?,
        byte_arg(cb_alpha, "cbAlpha")?,
    )))
}

/// Port of `LerpSingle` (`Adapters/ColorBgraOps.cs:76`).
pub fn lerp_single(from: i64, to: i64, frac: f64) -> Result<i64, String> {
    // Оригинал считает в одинарной точности.
    Ok(packed(ColorBgra::lerp_f32(
        color_arg(from)?,
        color_arg(to)?,
        frac as f32,
    )))
}

/// Port of `LerpDouble` (`Adapters/ColorBgraOps.cs:81`).
pub fn lerp_double(from: i64, to: i64, frac: f64) -> Result<i64, String> {
    Ok(packed(ColorBgra::lerp_f64(
        color_arg(from)?,
        color_arg(to)?,
        frac,
    )))
}

/// Port of `BlendColors4W16IP` (`Adapters/ColorBgraOps.cs:86`).
#[allow(clippy::too_many_arguments)] // сигнатуру задаёт мост по сигнатуре оригинала
pub fn blend_colors4_w16_ip(
    c1: i64,
    w1: i64,
    c2: i64,
    w2: i64,
    c3: i64,
    w3: i64,
    c4: i64,
    w4: i64,
) -> Result<i64, String> {
    Ok(packed(ColorBgra::blend_colors_4w16ip(
        color_arg(c1)?,
        uint_arg(w1, "w1")?,
        color_arg(c2)?,
        uint_arg(w2, "w2")?,
        color_arg(c3)?,
        uint_arg(w3, "w3")?,
        color_arg(c4)?,
        uint_arg(w4, "w4")?,
    )))
}

/// Port of `BlendColorsWAIP` (`Adapters/ColorBgraOps.cs:93`).
pub fn blend_colors_waip(colors: Vec<i64>, weights: Vec<i64>) -> Result<i64, String> {
    let weights = weights
        .iter()
        .map(|weight| uint_arg(*weight, "w"))
        .collect::<Result<Vec<_>, _>>()?;
    ColorBgra::blend_colors_waip(&colors_arg(&colors)?, &weights)
        .map(packed)
        .map_err(core_error)
}

/// Port of `BlendColorsWFP` (`Adapters/ColorBgraOps.cs:99`).
pub fn blend_colors_wfp(colors: Vec<i64>, weights: Vec<f64>) -> Result<i64, String> {
    ColorBgra::blend_colors_wfp(&colors_arg(&colors)?, &weights)
        .map(packed)
        .map_err(core_error)
}

/// Port of `BlendEqual` (`Adapters/ColorBgraOps.cs:104`).
pub fn blend_equal(colors: Vec<i64>) -> Result<i64, String> {
    Ok(packed(ColorBgra::blend_equal(&colors_arg(&colors)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: i64 = 0xff_00_00_00;
    const WHITE: i64 = 0xff_ff_ff_ff;

    #[test]
    fn packs_like_the_original() {
        assert_eq!(bgra_to_u_int32(1, 2, 3, 4), Ok(0x0403_0201));
        assert_eq!(from_opaque_int32(0x00_12_34_56), Ok(0xff_12_34_56));
        assert_eq!(to_opaque_int32(0xff_12_34_56), Ok(0x12_34_56));
        assert_eq!(blend_with_alpha(BLACK, WHITE, 0), Ok(BLACK));
        assert_eq!(blend_with_alpha(BLACK, WHITE, 255), Ok(WHITE));
        // Пустой набор — Transparent оригинала, а не ноль.
        assert_eq!(blend_equal(Vec::new()), Ok(0x00ff_ffff));
        assert_eq!(blend_colors_waip(vec![], vec![]), Ok(0));
    }

    #[test]
    fn errors_carry_the_exception_type() {
        assert_eq!(
            from_opaque_int32(-1).unwrap_err(),
            "System.ArgumentOutOfRangeException: must be in the range [0, 0xffffff] (Parameter 'bgr')"
        );
        assert_eq!(
            from_opaque_int32(0x1_00_00_00).unwrap_err(),
            "System.ArgumentOutOfRangeException: must be in the range [0, 0xffffff] (Parameter 'bgr')"
        );
        assert_eq!(
            to_opaque_int32(0x7f_ff_ff_ff).unwrap_err(),
            "System.InvalidOperationException: Alpha value must be 255 for this to work"
        );
        assert_eq!(
            blend_colors_waip(vec![0], vec![1, 2]).unwrap_err(),
            "System.ArgumentException: c.Length != w.Length"
        );
        assert_eq!(
            blend_colors_waip(vec![BLACK, WHITE], vec![0, 0]).unwrap_err(),
            "System.DivideByZeroException: Attempted to divide by zero."
        );
        assert_eq!(
            blend_colors_wfp(vec![BLACK], vec![1.0, 2.0]).unwrap_err(),
            "System.ArgumentException: c.Length != w.Length"
        );
    }

    #[test]
    fn non_finite_single_values_saturate_like_dotnet() {
        // NaN → 0, +∞ → 255, −∞ → 0, отрицательное → 0.
        assert_eq!(
            from_bgra_clamped_single(f64::NAN, f64::INFINITY, 0.0, f64::NEG_INFINITY),
            Ok(0x0000_ff00)
        );
        assert_eq!(lerp_single(BLACK, WHITE, f64::NAN), Ok(0));
    }
}
