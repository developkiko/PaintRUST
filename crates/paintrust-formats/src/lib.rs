//! Открытие и сохранение изображений.
//!
//! Обычные форматы читаются и пишутся крейтом `image`: изображение открывается как
//! документ с одним слоем, а сохраняется как композиция слоёв документа. Формат
//! paint.net `.pdn`, хранящий слои, поддерживается отдельно.

use std::path::Path;

use paintrust_core::{BlendMode, BlendOp, ColorBgra, CompositionOp, Document, Layer, SurfaceBgra};

/// Формат файла изображения.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// PNG: сжатие без потерь, есть альфа-канал.
    Png,
    /// JPEG: сжатие с потерями, без альфа-канала.
    Jpeg,
    /// Windows Bitmap.
    Bmp,
    /// GIF: 256 цветов.
    Gif,
    /// TIFF.
    Tiff,
    /// WebP: сжатие без потерь.
    WebP,
    /// Собственный формат paint.net: сохраняет слои.
    Pdn,
}

impl ImageFormat {
    /// Все форматы, которые распознаёт [`ImageFormat::from_path`].
    pub const ALL: [ImageFormat; 7] = [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Bmp,
        ImageFormat::Gif,
        ImageFormat::Tiff,
        ImageFormat::WebP,
        ImageFormat::Pdn,
    ];

    /// Формат по расширению файла, либо `None`, если расширение неизвестно.
    pub fn from_path(path: &Path) -> Option<ImageFormat> {
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)?;
        match extension.as_str() {
            "png" => Some(ImageFormat::Png),
            "jpg" | "jpeg" | "jpe" | "jfif" => Some(ImageFormat::Jpeg),
            "bmp" | "dib" => Some(ImageFormat::Bmp),
            "gif" => Some(ImageFormat::Gif),
            "tif" | "tiff" => Some(ImageFormat::Tiff),
            "webp" => Some(ImageFormat::WebP),
            "pdn" => Some(ImageFormat::Pdn),
            _ => None,
        }
    }

    /// Расширение файла формата без точки.
    pub const fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Bmp => "bmp",
            ImageFormat::Gif => "gif",
            ImageFormat::Tiff => "tif",
            ImageFormat::WebP => "webp",
            ImageFormat::Pdn => "pdn",
        }
    }

    /// Название формата для диалогов.
    pub const fn name(self) -> &'static str {
        match self {
            ImageFormat::Png => "PNG",
            ImageFormat::Jpeg => "JPEG",
            ImageFormat::Bmp => "BMP",
            ImageFormat::Gif => "GIF",
            ImageFormat::Tiff => "TIFF",
            ImageFormat::WebP => "WebP",
            ImageFormat::Pdn => "PDN",
        }
    }

    /// Хранит ли формат альфа-канал.
    pub const fn has_alpha(self) -> bool {
        matches!(
            self,
            ImageFormat::Png
                | ImageFormat::Bmp
                | ImageFormat::Tiff
                | ImageFormat::WebP
                | ImageFormat::Pdn
        )
    }

    /// Формат в терминах крейта `image`; `None` для форматов, которые он не умеет.
    const fn image_crate_format(self) -> Option<image::ImageFormat> {
        match self {
            ImageFormat::Png => Some(image::ImageFormat::Png),
            ImageFormat::Jpeg => Some(image::ImageFormat::Jpeg),
            ImageFormat::Bmp => Some(image::ImageFormat::Bmp),
            ImageFormat::Gif => Some(image::ImageFormat::Gif),
            ImageFormat::Tiff => Some(image::ImageFormat::Tiff),
            ImageFormat::WebP => Some(image::ImageFormat::WebP),
            ImageFormat::Pdn => None,
        }
    }
}

/// Ошибка открытия или сохранения изображения.
#[derive(Debug)]
#[non_exhaustive]
pub enum FormatError {
    /// Расширение не соответствует ни одному формату.
    UnknownExtension(String),
    /// Формат пока не поддерживается.
    Unsupported(ImageFormat),
    /// Файл не удалось прочитать, декодировать или записать.
    Io(String),
    /// Размеры изображения не помещаются в `u32`.
    TooLarge {
        /// Ширина в пикселях.
        width: i32,
        /// Высота в пикселях.
        height: i32,
    },
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::UnknownExtension(extension) => {
                write!(f, "unknown image format: .{extension}")
            }
            FormatError::Unsupported(format) => {
                write!(f, "{} is not supported yet", format.name())
            }
            FormatError::Io(message) => write!(f, "{message}"),
            FormatError::TooLarge { width, height } => {
                write!(f, "image is too large: {width} x {height}")
            }
        }
    }
}

impl std::error::Error for FormatError {}

/// Открывает изображение как документ с одним слоем, названным по имени файла.
///
/// # Errors
///
/// [`FormatError::UnknownExtension`] для неизвестного расширения,
/// [`FormatError::Unsupported`] для формата без поддержки,
/// [`FormatError::Io`] при ошибке чтения или декодирования.
pub fn open(path: &Path) -> Result<Document, FormatError> {
    let format = ImageFormat::from_path(path)
        .ok_or_else(|| FormatError::UnknownExtension(extension_of(path)))?;
    let image_format = format
        .image_crate_format()
        .ok_or(FormatError::Unsupported(format))?;

    let file = std::fs::File::open(path).map_err(io_error)?;
    let decoded = image::ImageReader::with_format(std::io::BufReader::new(file), image_format)
        .decode()
        .map_err(io_error)?;
    let rgba = decoded.to_rgba8();

    let mut colors = Vec::with_capacity(rgba.width() as usize * rgba.height() as usize);
    for pixel in rgba.pixels() {
        colors.push(ColorBgra::from_bgra(pixel[2], pixel[1], pixel[0], pixel[3]));
    }
    let (width, height) = (i32::try_from(rgba.width()), i32::try_from(rgba.height()));
    let (Ok(width), Ok(height)) = (width, height) else {
        return Err(FormatError::TooLarge {
            width: rgba.width() as i64 as i32,
            height: rgba.height() as i64 as i32,
        });
    };

    let layer_name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Image")
        .to_owned();
    let surface = SurfaceBgra::from_pixels(width, height, colors)
        .map_err(|_| FormatError::TooLarge { width, height })?;
    Ok(Document::from_layer(Layer::from_surface(
        layer_name, surface,
    )))
}

/// Сохраняет изображение в файл. Для формата без альфа-канала прозрачное кладётся
/// на белый фон.
///
/// # Errors
///
/// [`FormatError::Unsupported`] для формата без поддержки,
/// [`FormatError::TooLarge`] и [`FormatError::Io`] при ошибке записи.
pub fn save_flat(
    surface: &SurfaceBgra,
    path: &Path,
    format: ImageFormat,
) -> Result<(), FormatError> {
    let image_format = format
        .image_crate_format()
        .ok_or(FormatError::Unsupported(format))?;
    let (width, height) = surface.size();
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return Err(FormatError::TooLarge {
            width: surface.width(),
            height: surface.height(),
        });
    };

    let (bytes, color_type) = if format.has_alpha() {
        (rgba_bytes(surface), image::ColorType::Rgba8)
    } else {
        (flattened_over_white(surface), image::ColorType::Rgb8)
    };
    image::save_buffer_with_format(path, &bytes, width, height, color_type, image_format)
        .map_err(io_error)
}

fn io_error(error: impl std::fmt::Display) -> FormatError {
    FormatError::Io(error.to_string())
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_owned()
}

/// Пиксели в порядке RGBA — так крейт `image` ожидает буфер.
fn rgba_bytes(surface: &SurfaceBgra) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(surface.len() * 4);
    for color in surface.pixels() {
        bytes.extend_from_slice(&[color.r, color.g, color.b, color.a]);
    }
    bytes
}

/// Пиксели, положенные на белый фон, в порядке RGB.
fn flattened_over_white(surface: &SurfaceBgra) -> Vec<u8> {
    let normal = BlendOp::new(BlendMode::Normal);
    let mut bytes = Vec::with_capacity(surface.len() * 3);
    for color in surface.pixels() {
        let over = normal.apply(ColorBgra::WHITE, *color);
        bytes.extend_from_slice(&[over.r, over.g, over.b]);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SurfaceBgra {
        SurfaceBgra::from_fn(3, 2, |x, y| {
            ColorBgra::from_bgra(
                (x * 100) as u8,
                (y * 200) as u8,
                (x * 50 + y * 25) as u8,
                if x == 2 { 128 } else { 255 },
            )
        })
    }

    #[test]
    fn formats_by_extension() {
        assert_eq!(
            ImageFormat::from_path(Path::new("a.PNG")),
            Some(ImageFormat::Png)
        );
        assert_eq!(
            ImageFormat::from_path(Path::new("a.jpeg")),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(
            ImageFormat::from_path(Path::new("a.tiff")),
            Some(ImageFormat::Tiff)
        );
        assert_eq!(
            ImageFormat::from_path(Path::new("dir.pdn/a")),
            None,
            "расширение — только последний компонент"
        );
        assert_eq!(ImageFormat::from_path(Path::new("noext")), None);
        for format in ImageFormat::ALL {
            assert_eq!(
                ImageFormat::from_path(Path::new(&format!("file.{}", format.extension()))),
                Some(format)
            );
        }
        assert!(ImageFormat::Png.has_alpha());
        assert!(!ImageFormat::Jpeg.has_alpha());
        assert_eq!(ImageFormat::Pdn.name(), "PDN");
    }

    #[test]
    fn png_round_trip_keeps_pixels() {
        let path = std::env::temp_dir().join(format!("paintrust-{}.png", std::process::id()));
        save_flat(&sample(), &path, ImageFormat::Png).unwrap();
        let opened = open(&path).unwrap();
        let layer = &opened.layers()[0];
        assert_eq!(layer.name(), path.file_stem().unwrap().to_str().unwrap());
        assert_eq!(layer.surface(), &sample());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn opaque_formats_flatten_over_white() {
        let path = std::env::temp_dir().join(format!("paintrust-{}.bmp", std::process::id()));
        save_flat(&sample(), &path, ImageFormat::Bmp).unwrap();
        let opened = open(&path).unwrap();
        assert_eq!(opened.layers()[0].surface(), &sample(), "BMP хранит альфу");
        std::fs::remove_file(&path).unwrap();

        let mut transparent = SurfaceBgra::new(1, 1);
        transparent[(0, 0)] = ColorBgra::from_bgra(0, 0, 255, 128);
        let rgb = flattened_over_white(&transparent);
        assert_eq!(rgb, [255, 127, 127], "полупрозрачный синий на белом");
    }

    #[test]
    fn errors_are_reported() {
        assert!(matches!(
            open(Path::new("image.xyz")).unwrap_err(),
            FormatError::UnknownExtension(_)
        ));
        assert!(matches!(
            save_flat(&sample(), Path::new("image.pdn"), ImageFormat::Pdn).unwrap_err(),
            FormatError::Unsupported(ImageFormat::Pdn)
        ));
        assert!(matches!(
            open(Path::new("image.png")).unwrap_err(),
            FormatError::Io(_)
        ));
        assert_eq!(
            FormatError::UnknownExtension("xyz".to_owned()).to_string(),
            "unknown image format: .xyz"
        );
    }
}
