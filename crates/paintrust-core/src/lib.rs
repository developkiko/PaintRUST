//! Ядро PaintRUST без зависимости от графического интерфейса и платформы.
//!
//! Типы и алгоритмы, пришедшие из paint.net 3.36.7 (последней версии с кодом под
//! лицензией MIT), переносятся дословно; уведомление об авторских правах — в
//! `THIRD_PARTY_NOTICES.md` в корне репозитория. Имена берутся из публичного API
//! paint.net 5.x (Plugin SDK), чтобы одно и то же понятие называлось одинаково.

#![deny(unsafe_code)]

pub mod blend;
pub mod color;
pub mod document;
pub mod geometry;
pub mod history;
pub mod surface;
pub mod util;

pub use blend::{BlendMode, BlendOp, CompositionOp};
pub use color::ColorBgra;
pub use document::{Document, Layer};
pub use geometry::RectInt;
pub use history::{History, LayerProperties, Memento};
pub use surface::{Mask, Surface, SurfaceBgra};

/// Ошибка в аргументах функции работы с цветом.
///
/// Каждому варианту соответствует исключение, которое в той же ситуации бросает
/// paint.net; [`CoreError::exception_name`] даёт имя этого исключения, а текст
/// [`std::fmt::Display`] совпадает с сообщением оригинала.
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
    /// Сообщения совпадают с теми, что бросает paint.net (записаны `rust-anything record`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::OpaqueValueOutOfRange(_) => {
                write!(f, "must be in the range [0, 0xffffff] (Parameter 'bgr')")
            }
            CoreError::AlphaNotOpaque(_) => {
                write!(f, "Alpha value must be 255 for this to work")
            }
            CoreError::LengthMismatch { .. } => write!(f, "c.Length != w.Length"),
            CoreError::ZeroWeightSum => write!(f, "Attempted to divide by zero."),
            CoreError::InvalidHexString => write!(f, "The input is not a valid Base-16 string"),
        }
    }
}

impl std::error::Error for CoreError {}
