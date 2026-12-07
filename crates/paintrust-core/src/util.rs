//! Числовые помощники.
//!
//! Прототипы — статические функции `PaintDotNet.Utility` из paint.net 3.36.7
//! (`Core/Utility.cs`) и макрос `INT_SCALE` из `Data/UserBlendOps.Generated.H.cs`.

/// Умножает два неотрицательных числа, как если бы они были нормированы на 255,
/// с округлением к ближайшему: результат равен `⌊a·b/255 + 1/2⌋`.
///
/// Формула перенесена дословно: `r = a·b + 0x80; r = ((r >> 8) + r) >> 8`.
#[inline(always)]
pub const fn scale_255(a: i32, b: i32) -> i32 {
    let r = a * b + 0x80;
    ((r >> 8) + r) >> 8
}

/// [`scale_255`] для байтов (`Utility.FastScaleByteByByte`).
#[inline(always)]
pub const fn scale_byte(a: u8, b: u8) -> u8 {
    scale_255(a as i32, b as i32) as u8
}

/// Ограничивает значение диапазоном (`Utility.Clamp`).
#[inline]
pub fn clamp_i32(x: i32, min: i32, max: i32) -> i32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// Ограничивает значение диапазоном (`Utility.Clamp`).
///
/// Не заменяется на `f64::clamp`: при `NaN` обе версии возвращают `NaN`, но при
/// `min > max` `clamp` паникует, а оригинал возвращает `max`.
#[inline]
pub fn clamp_f64(x: f64, min: f64, max: f64) -> f64 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// Ограничивает значение диапазоном (`Utility.Clamp`).
#[inline]
pub fn clamp_f32(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// Усекает число к байту с насыщением (`Utility.ClampToByte`): значения вне
/// диапазона `[0, 255]` дают границу, дробная часть отбрасывается, `NaN` даёт 0.
#[inline(always)]
pub const fn clamp_to_byte_f64(x: f64) -> u8 {
    if x > 255.0 {
        255
    } else if x < 0.0 {
        0
    } else {
        x as u8
    }
}

/// [`clamp_to_byte_f64`] для `f32`.
#[inline(always)]
pub const fn clamp_to_byte_f32(x: f32) -> u8 {
    if x > 255.0 {
        255
    } else if x < 0.0 {
        0
    } else {
        x as u8
    }
}

/// [`clamp_to_byte_f64`] для целых.
#[inline(always)]
pub const fn clamp_to_byte_i32(x: i32) -> u8 {
    if x > 255 {
        255
    } else if x < 0 {
        0
    } else {
        x as u8
    }
}

/// Линейная интерполяция `from + frac·(to − from)` (`Utility.Lerp`).
#[inline(always)]
pub fn lerp_f64(from: f64, to: f64, frac: f64) -> f64 {
    from + frac * (to - from)
}

/// [`lerp_f64`] для `f32`.
#[inline(always)]
pub fn lerp_f32(from: f32, to: f32, frac: f32) -> f32 {
    from + frac * (to - from)
}

/// Конечное ли число: не `NaN` и не бесконечность (`Utility.IsNumber`).
#[inline(always)]
pub const fn is_number(x: f32) -> bool {
    x.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_255_matches_rounded_division() {
        for a in 0..=255i32 {
            for b in 0..=255i32 {
                let expected = (a * b * 2 + 255) / 510;
                assert_eq!(scale_255(a, b), expected, "{a} * {b}");
            }
        }
    }

    #[test]
    fn scale_255_extremes() {
        assert_eq!(scale_255(0, 255), 0);
        assert_eq!(scale_255(255, 255), 255);
        assert_eq!(scale_255(255, 128), 128);
        assert_eq!(scale_255(255, 127), 127);
    }

    #[test]
    fn clamp_to_byte_truncates_and_saturates() {
        assert_eq!(clamp_to_byte_f64(254.999), 254);
        assert_eq!(clamp_to_byte_f64(255.0), 255);
        assert_eq!(clamp_to_byte_f64(300.0), 255);
        assert_eq!(clamp_to_byte_f64(-0.5), 0);
        assert_eq!(clamp_to_byte_f64(f64::NAN), 0);
        assert_eq!(clamp_to_byte_f64(f64::INFINITY), 255);
        assert_eq!(clamp_to_byte_f32(-3.25), 0);
        assert_eq!(clamp_to_byte_i32(256), 255);
        assert_eq!(clamp_to_byte_i32(200), 200);
    }

    #[test]
    fn is_number_rejects_non_finite() {
        assert!(is_number(0.0));
        assert!(is_number(-1.5));
        assert!(!is_number(f32::NAN));
        assert!(!is_number(f32::INFINITY));
        assert!(!is_number(f32::NEG_INFINITY));
    }
}
