//! Ядро PaintRUST без зависимости от графического интерфейса и платформы.
//!
//! Типы и алгоритмы, пришедшие из paint.net 3.36.7 (последней версии с кодом под
//! лицензией MIT), переносятся дословно; уведомление об авторских правах — в
//! `THIRD_PARTY_NOTICES.md` в корне репозитория. Имена берутся из публичного API
//! paint.net 5.x (Plugin SDK), чтобы одно и то же понятие называлось одинаково.

#![deny(unsafe_code)]

pub mod blend;
pub mod color;
pub mod geometry;
pub mod surface;
pub mod util;

pub use blend::{BlendMode, BlendOp, CompositionOp};
pub use color::ColorBgra;
pub use geometry::RectInt;
pub use surface::{Mask, Surface, SurfaceBgra};

/// Ошибка в аргументах функции работы с цветом.
///
/// Каждому варианту соответствует исключение, которое в той же ситуации бросает
/// paint.net; текст [`std::error::Error::source`] построен как имя этого исключения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CoreError {
    /// Значение вне диапазона `[0, 0xffffff]` у непрозрачного цвета
    /// (`ColorBgra::from_opaque_i32`): `ArgumentOutOfRangeException`.
    OpaqueValueOutOfRange(i32),
    /// Альфа-канал не равен 255 (`ColorBgra::to_opaque_i32`): `InvalidOperationException`.
    AlphaNotOpaque(u8),
    /// Массивы цветов и весов разной длины (`ColorBgra::blend_colors_waip`,
    /// `ColorBgra::blend_colors_wfp`): `ArgumentException`.
    LengthMismatch { colors: usize, weights: usize },
    /// Сумма весов равна нулю (`ColorBgra::blend_colors_waip`): `DivideByZeroException`.
    ZeroWeightSum,
    /// Строка не является шестнадцатеричной записью 32-битного числа
    /// (`ColorBgra::parse_hex_string`): `FormatException`.
    InvalidHexString,
}

impl CoreError {
    /// Имя исключения paint.net, соответствующего ошибке.
    pub const fn exception_name(&self) -> &'static str {
        match self {
            CoreError::OpaqueValueOutOfRange(_) => "System.ArgumentOutOfRangeException",
            CoreError::AlphaNotOpaque(_) => "System.InvalidOperationException",
            CoreError::LengthMismatch { .. } => "System.ArgumentException",
            CoreError::ZeroWeightSum => "System.DivideByZeroException",
            CoreError::InvalidHexString => "System.FormatException",
        }
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::OpaqueValueOutOfRange(value) => {
                write!(f, "bgr must be in the range [0, 0xffffff], got {value:#x}")
            }
            CoreError::AlphaNotOpaque(alpha) => {
                write!(f, "alpha value must be 255 for this to work, got {alpha}")
            }
            CoreError::LengthMismatch { colors, weights } => {
                write!(f, "c.Length != w.Length ({colors} != {weights})")
            }
            CoreError::ZeroWeightSum => write!(f, "the sum of the weights is zero"),
            CoreError::InvalidHexString => write!(f, "not a hexadecimal 32-bit number"),
        }
    }
}

impl std::error::Error for CoreError {}
