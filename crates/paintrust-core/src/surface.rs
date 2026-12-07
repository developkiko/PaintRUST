//! Поверхность — прямоугольный растр пикселей.
//!
//! Перенос `PaintDotNet.Surface` из paint.net 3.36.7 (`Core/Surface.cs`). В отличие от
//! оригинала поверхность параметризована типом пикселя: [`SurfaceBgra`] — изображение,
//! [`Mask`] — маска выделения. Строки в памяти идут подряд без отступов.

use crate::color::ColorBgra;
use crate::geometry::RectInt;
use crate::util::is_number;

/// Изображение: поверхность из пикселей [`ColorBgra`].
pub type SurfaceBgra = Surface<ColorBgra>;

/// Маска: 0 — пиксель не выделен, 255 — выделен полностью, промежуточные значения дают
/// сглаженную границу.
pub type Mask = Surface<u8>;

/// Ошибка при создании поверхности.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SurfaceError {
    /// Ширина или высота отрицательна.
    NegativeSize {
        /// Переданная ширина.
        width: i32,
        /// Переданная высота.
        height: i32,
    },
    /// Число пикселей не равно `width · height`.
    SizeMismatch {
        /// Число переданных пикселей.
        pixels: usize,
        /// Ожидаемое число пикселей.
        expected: usize,
    },
}

impl std::fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SurfaceError::NegativeSize { width, height } => {
                write!(
                    f,
                    "width and height must not be negative ({width} x {height})"
                )
            }
            SurfaceError::SizeMismatch { pixels, expected } => {
                write!(f, "expected {expected} pixels, got {pixels}")
            }
        }
    }
}

impl std::error::Error for SurfaceError {}

/// Прямоугольный растр пикселей типа `T`.
///
/// Пиксель `(x, y)` хранится в `pixels()[y · width + x]`. Начало координат — левый
/// верхний угол, `x` растёт вправо, `y` вниз.
#[derive(PartialEq, Eq)]
pub struct Surface<T> {
    width: i32,
    height: i32,
    pixels: Box<[T]>,
}

impl<T> std::fmt::Debug for Surface<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Surface({} x {})", self.width, self.height)
    }
}

impl<T: Clone> Clone for Surface<T> {
    fn clone(&self) -> Surface<T> {
        Surface {
            width: self.width,
            height: self.height,
            pixels: self.pixels.clone(),
        }
    }
}

impl<T: Copy + Default> Surface<T> {
    /// Поверхность, заполненная значением по умолчанию.
    ///
    /// # Panics
    ///
    /// Паникует, если ширина или высота отрицательна.
    #[must_use]
    pub fn new(width: i32, height: i32) -> Surface<T> {
        Surface::filled(width, height, T::default())
    }

    /// Поверхность, заполненная данным значением.
    ///
    /// # Panics
    ///
    /// Паникует, если ширина или высота отрицательна.
    #[must_use]
    pub fn filled(width: i32, height: i32, value: T) -> Surface<T> {
        Surface::from_fn(width, height, |_, _| value)
    }

    /// Поверхность, каждый пиксель которой вычисляется функцией от его координат.
    ///
    /// # Panics
    ///
    /// Паникует, если ширина или высота отрицательна.
    #[must_use]
    pub fn from_fn(width: i32, height: i32, mut fill: impl FnMut(i32, i32) -> T) -> Surface<T> {
        assert!(
            width >= 0 && height >= 0,
            "width and height must not be negative ({width} x {height})"
        );
        let mut pixels = Vec::with_capacity(width as usize * height as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(fill(x, y));
            }
        }
        Surface {
            width,
            height,
            pixels: pixels.into_boxed_slice(),
        }
    }
}

impl<T: Copy> Surface<T> {
    /// Поверхность из готового буфера пикселей.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::NegativeSize`], если размеры отрицательны;
    /// [`SurfaceError::SizeMismatch`], если длина буфера не равна `width · height`.
    pub fn from_pixels(
        width: i32,
        height: i32,
        pixels: Vec<T>,
    ) -> Result<Surface<T>, SurfaceError> {
        if width < 0 || height < 0 {
            return Err(SurfaceError::NegativeSize { width, height });
        }
        let expected = width as usize * height as usize;
        if pixels.len() != expected {
            return Err(SurfaceError::SizeMismatch {
                pixels: pixels.len(),
                expected,
            });
        }
        Ok(Surface {
            width,
            height,
            pixels: pixels.into_boxed_slice(),
        })
    }

    /// Ширина в пикселях.
    #[inline(always)]
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Высота в пикселях.
    #[inline(always)]
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Размеры `(width, height)`.
    #[inline(always)]
    pub const fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Прямоугольник, занимаемый поверхностью.
    #[inline(always)]
    pub const fn bounds(&self) -> RectInt {
        RectInt::at_origin(self.width, self.height)
    }

    /// Число пикселей.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    /// Не содержит ли поверхность ни одного пикселя.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// Все пиксели построчно.
    #[inline(always)]
    pub fn pixels(&self) -> &[T] {
        &self.pixels
    }

    /// Все пиксели построчно, для изменения.
    #[inline(always)]
    pub fn pixels_mut(&mut self) -> &mut [T] {
        &mut self.pixels
    }

    /// Итератор по строкам.
    #[inline]
    pub fn rows(&self) -> std::slice::Chunks<'_, T> {
        let width = self.width as usize;
        if width == 0 {
            self.pixels[..0].chunks(1)
        } else {
            self.pixels.chunks(width)
        }
    }

    /// Итератор по строкам, для изменения.
    #[inline]
    pub fn rows_mut(&mut self) -> std::slice::ChunksMut<'_, T> {
        let width = self.width as usize;
        if width == 0 {
            self.pixels[..0].chunks_mut(1)
        } else {
            self.pixels.chunks_mut(width)
        }
    }

    /// Строка `y`.
    ///
    /// # Panics
    ///
    /// Паникует, если `y` вне `[0, height)`.
    #[inline(always)]
    pub fn row(&self, y: i32) -> &[T] {
        assert!(
            y >= 0 && y < self.height,
            "row {y} is outside 0..{}",
            self.height
        );
        let width = self.width as usize;
        &self.pixels[y as usize * width..y as usize * width + width]
    }

    /// Строка `y`, для изменения.
    ///
    /// # Panics
    ///
    /// Паникует, если `y` вне `[0, height)`.
    #[inline(always)]
    pub fn row_mut(&mut self, y: i32) -> &mut [T] {
        assert!(
            y >= 0 && y < self.height,
            "row {y} is outside 0..{}",
            self.height
        );
        let width = self.width as usize;
        &mut self.pixels[y as usize * width..y as usize * width + width]
    }

    /// Пиксель `(x, y)`, либо `None`, если координата за пределами поверхности.
    #[inline(always)]
    pub fn get(&self, x: i32, y: i32) -> Option<T> {
        if self.is_visible(x, y) {
            Some(self.pixels[y as usize * self.width as usize + x as usize])
        } else {
            None
        }
    }

    /// Ссылка на пиксель `(x, y)`, либо `None`, если координата за пределами поверхности.
    #[inline(always)]
    pub fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut T> {
        if self.is_visible(x, y) {
            Some(&mut self.pixels[y as usize * self.width as usize + x as usize])
        } else {
            None
        }
    }

    /// Заполняет всю поверхность данным значением.
    pub fn clear(&mut self, value: T) {
        self.pixels.fill(value);
    }

    /// Заполняет данным значением пиксели прямоугольника, усечённого до поверхности.
    pub fn fill_rect(&mut self, rect: RectInt, value: T) {
        if let Some(clipped) = self.bounds().intersection(rect) {
            let x = clipped.x as usize;
            let end = x + clipped.width as usize;
            for row in self
                .rows_mut()
                .skip(clipped.y as usize)
                .take(clipped.height as usize)
            {
                row[x..end].fill(value);
            }
        }
    }

    /// Копирует область `src_roi` поверхности `src` в `self`: пиксель `(x, y)` из `src`
    /// попадает в `(x + dx, y + dy)`. Область усекается до границ обеих поверхностей.
    pub fn copy_region(&mut self, src: &Surface<T>, (dx, dy): (i32, i32), src_roi: RectInt) {
        let Some(src_rect) = src.bounds().intersection(src_roi) else {
            return;
        };
        let dst_rect = src_rect.translate(dx, dy);
        let Some(dst_rect) = self.bounds().intersection(dst_rect) else {
            return;
        };
        let src_rect = dst_rect.translate(dx.wrapping_neg(), dy.wrapping_neg());

        let (src_x, dst_x, len) = (
            src_rect.x as usize,
            dst_rect.x as usize,
            dst_rect.width as usize,
        );
        for (dst_y, src_y) in (dst_rect.y..dst_rect.bottom()).zip(src_rect.y..src_rect.bottom()) {
            self.row_mut(dst_y)[dst_x..dst_x + len]
                .copy_from_slice(&src.row(src_y)[src_x..src_x + len]);
        }
    }

    /// Копия области `bounds`, усечённой до поверхности.
    #[must_use]
    pub fn create_window(&self, bounds: RectInt) -> Surface<T> {
        let Some(rect) = self.bounds().intersection(bounds) else {
            return Surface {
                width: 0,
                height: 0,
                pixels: Box::default(),
            };
        };
        let width = self.width as usize;
        let (x0, x1) = (rect.x as usize, rect.right() as usize);
        let mut pixels = Vec::with_capacity(rect.area() as usize);
        for y in rect.y..rect.bottom() {
            pixels
                .extend_from_slice(&self.pixels[y as usize * width + x0..y as usize * width + x1]);
        }
        Surface {
            width: rect.width,
            height: rect.height,
            pixels: pixels.into_boxed_slice(),
        }
    }
}

impl<T> Surface<T> {
    /// Попадает ли пиксель `(x, y)` в поверхность.
    #[inline(always)]
    pub const fn is_visible(&self, x: i32, y: i32) -> bool {
        x >= 0 && x < self.width && y >= 0 && y < self.height
    }
}

impl<T> std::ops::Index<(i32, i32)> for Surface<T> {
    type Output = T;

    /// Пиксель `(x, y)`.
    ///
    /// # Panics
    ///
    /// Паникует, если координата за пределами поверхности.
    #[inline(always)]
    fn index(&self, (x, y): (i32, i32)) -> &T {
        assert!(
            self.is_visible(x, y),
            "pixel ({x}, {y}) is outside 0..{0} x 0..{1}",
            self.width,
            self.height
        );
        &self.pixels[y as usize * self.width as usize + x as usize]
    }
}

impl<T> std::ops::IndexMut<(i32, i32)> for Surface<T> {
    #[inline(always)]
    fn index_mut(&mut self, (x, y): (i32, i32)) -> &mut T {
        assert!(
            self.is_visible(x, y),
            "pixel ({x}, {y}) is outside 0..{0} x 0..{1}",
            self.width,
            self.height
        );
        &mut self.pixels[y as usize * self.width as usize + x as usize]
    }
}

impl Surface<ColorBgra> {
    /// Билинейная выборка в точке `(x, y)`.
    ///
    /// За пределами поверхности даёт прозрачный чёрный; на правом и нижнем краю
    /// недостающие соседи заменяются краевым пикселем. Нечисловые координаты дают
    /// прозрачный чёрный.
    pub fn get_bilinear_sample(&self, x: f32, y: f32) -> ColorBgra {
        if !is_number(x) || !is_number(y) {
            return ColorBgra::TRANSPARENT;
        }
        let (width, height) = (self.width, self.height);
        if x >= 0.0 && y >= 0.0 && x < width as f32 && y < height as f32 {
            let weights = bilinear_weights(x, y);
            let right = if weights.left == width - 1 {
                weights.left
            } else {
                weights.left + 1
            };
            let bottom = if weights.top == height - 1 {
                weights.top
            } else {
                weights.top + 1
            };
            self.blend_corners(weights, right, bottom)
        } else {
            ColorBgra::from_u32(0)
        }
    }

    /// Билинейная выборка с зажатием координат к поверхности: за краем выборка
    /// продолжается краевыми пикселями.
    pub fn get_bilinear_sample_clamped(&self, x: f32, y: f32) -> ColorBgra {
        if !is_number(x) || !is_number(y) || self.width == 0 || self.height == 0 {
            return ColorBgra::TRANSPARENT;
        }
        let (width, height) = (self.width, self.height);
        let last_x = (width - 1) as f32;
        let last_y = (height - 1) as f32;
        let u = if x < 0.0 {
            0.0
        } else if x > last_x {
            last_x
        } else {
            x
        };
        let v = if y < 0.0 {
            0.0
        } else if y > last_y {
            last_y
        } else {
            y
        };

        let weights = bilinear_weights(u, v);
        let right = if weights.left == width - 1 {
            weights.left
        } else {
            weights.left + 1
        };
        let bottom = if weights.top == height - 1 {
            weights.top
        } else {
            weights.top + 1
        };
        self.blend_corners(weights, right, bottom)
    }

    /// Билинейная выборка с заворачиванием координат: поверхность считается бесконечно
    /// повторяющейся.
    pub fn get_bilinear_sample_wrapped(&self, x: f32, y: f32) -> ColorBgra {
        if !is_number(x) || !is_number(y) || self.width == 0 || self.height == 0 {
            return ColorBgra::TRANSPARENT;
        }
        let (width, height) = (self.width, self.height);
        let weights = bilinear_weights(x, y);
        let left = wrap_index(weights.left, width);
        let top = wrap_index(weights.top, height);
        let right = if left == width - 1 { 0 } else { left + 1 };
        let bottom = if top == height - 1 { 0 } else { top + 1 };
        self.blend_corners(
            BilinearWeights {
                left,
                top,
                ..weights
            },
            right,
            bottom,
        )
    }

    fn blend_corners(&self, weights: BilinearWeights, right: i32, bottom: i32) -> ColorBgra {
        ColorBgra::blend_colors_4w16ip(
            self[(weights.left, weights.top)],
            weights.upper_left,
            self[(right, weights.top)],
            weights.upper_right,
            self[(weights.left, bottom)],
            weights.lower_left,
            self[(right, bottom)],
            weights.lower_right,
        )
    }
}

/// Пиксельные координаты и веса билинейной выборки.
struct BilinearWeights {
    left: i32,
    top: i32,
    upper_left: u32,
    upper_right: u32,
    lower_left: u32,
    lower_right: u32,
}

/// Вычисляет веса выборки в точке `(u, v)`: левый верхний пиксель и четыре веса
/// 8-битной фиксированной точкой, в сумме дающие 65536.
fn bilinear_weights(u: f32, v: f32) -> BilinearWeights {
    let left = u.floor() as i32;
    let x_fraction = (256.0 * (u - left as f32)) as u32;
    let x_inverse = 256 - x_fraction;

    let top = v.floor() as i32;
    let y_fraction = (256.0 * (v - top as f32)) as u32;
    let y_inverse = 256 - y_fraction;

    BilinearWeights {
        left,
        top,
        upper_left: x_inverse * y_inverse,
        upper_right: x_fraction * y_inverse,
        lower_left: x_inverse * y_fraction,
        lower_right: x_fraction * y_fraction,
    }
}

/// Приводит индекс к диапазону `[0, size)` заворачиванием.
fn wrap_index(index: i32, size: i32) -> i32 {
    if index < 0 {
        (size - 1) + ((index + 1) % size)
    } else if index > size - 1 {
        index % size
    } else {
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(r: u8, g: u8, b: u8, a: u8) -> ColorBgra {
        ColorBgra::from_bgra(b, g, r, a)
    }

    #[test]
    fn new_surface_is_filled_with_default() {
        let surface: Surface<u8> = Surface::new(3, 2);
        assert_eq!(surface.size(), (3, 2));
        assert_eq!(surface.len(), 6);
        assert_eq!(surface.bounds(), RectInt::new(0, 0, 3, 2));
        assert_eq!(surface.pixels(), &[0; 6]);
        assert!(!surface.is_empty());
        assert_eq!(format!("{surface:?}"), "Surface(3 x 2)");

        let filled: Surface<u8> = Surface::filled(2, 2, 7);
        assert_eq!(filled.pixels(), &[7, 7, 7, 7]);

        let coordinates = Surface::from_fn(3, 2, |x, y| (x, y));
        assert_eq!(coordinates[(2, 1)], (2, 1));
        assert_eq!(
            coordinates.pixels(),
            &[(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)]
        );

        let empty: Surface<u8> = Surface::new(0, 0);
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.rows().count(), 0);
    }

    #[test]
    fn rows_and_indexing() {
        let surface = Surface::from_fn(3, 2, |x, _| x);
        let rows: Vec<_> = surface.rows().map(<[i32]>::to_vec).collect();
        assert_eq!(rows, vec![vec![0, 1, 2], vec![0, 1, 2]]);
        assert_eq!(surface.row(1), &[0, 1, 2]);

        let mut mutable = surface.clone();
        mutable.row_mut(1)[2] = 9;
        assert_eq!(mutable[(2, 1)], 9);
        assert_eq!(surface.row(1), &[0, 1, 2]);

        let mut rows_iter = mutable.rows_mut();
        rows_iter.next().unwrap()[0] = 5;
        assert_eq!(mutable[(0, 0)], 5);
    }

    #[test]
    fn get_returns_none_outside() {
        let surface: Surface<u8> = Surface::filled(3, 3, 1);
        assert_eq!(surface.get(0, 0), Some(1));
        assert_eq!(surface.get(2, 2), Some(1));
        assert_eq!(surface.get(3, 0), None);
        assert_eq!(surface.get(-1, 0), None);
        assert_eq!(surface.get(0, 3), None);
        assert!(surface.is_visible(2, 2));
        assert!(!surface.is_visible(3, 2));

        let mut mutable = surface;
        *mutable.get_mut(1, 1).unwrap() = 5;
        assert_eq!(mutable[(1, 1)], 5);
        assert!(mutable.get_mut(3, 0).is_none());
    }

    #[test]
    fn fill_rect_is_clipped() {
        let mut surface: Surface<u8> = Surface::new(4, 3);
        surface.fill_rect(RectInt::new(-2, -2, 4, 4), 9);
        // Пересечение с поверхностью: (0,0)-(2,2).
        assert_eq!(surface.pixels(), &[9, 9, 0, 0, 9, 9, 0, 0, 0, 0, 0, 0]);
        surface.fill_rect(RectInt::new(10, 10, 5, 5), 5);
        surface.fill_rect(RectInt::new(0, 0, 0, 5), 5);
        assert_eq!(surface.pixels(), &[9, 9, 0, 0, 9, 9, 0, 0, 0, 0, 0, 0]);
        surface.clear(3);
        assert_eq!(surface.pixels(), &[3; 12]);
    }

    #[test]
    fn copy_region_respects_offsets_and_clipping() {
        let src: Surface<i32> = Surface::from_fn(4, 3, |x, y| y * 10 + x);
        let mut dst: Surface<i32> = Surface::new(4, 3);

        dst.copy_region(&src, (0, 0), src.bounds());
        assert_eq!(dst.pixels(), src.pixels());

        dst.clear(-1);
        dst.copy_region(&src, (1, 1), RectInt::new(0, 0, 2, 2));
        assert_eq!(
            dst.pixels(),
            &[-1, -1, -1, -1, -1, 0, 1, -1, -1, 10, 11, -1]
        );

        // Область за пределами источника усекается до него.
        dst.clear(0);
        dst.copy_region(&src, (0, 0), RectInt::new(2, 1, 10, 10));
        assert_eq!(dst.pixels(), &[0, 0, 0, 0, 0, 0, 12, 13, 0, 0, 22, 23]);

        // Смещение за край приёмника усекается до приёмника.
        dst.clear(0);
        dst.copy_region(&src, (2, 0), src.bounds());
        assert_eq!(dst.pixels(), &[0, 0, 0, 1, 0, 0, 10, 11, 0, 0, 20, 21]);
    }

    #[test]
    fn create_window_copies_clipped_area() {
        let surface = Surface::from_fn(4, 3, |x, y| y * 10 + x);
        let window = surface.create_window(RectInt::new(1, 1, 10, 10));
        assert_eq!(window.size(), (3, 2));
        assert_eq!(window.pixels(), &[11, 12, 13, 21, 22, 23]);
        let outside = surface.create_window(RectInt::new(100, 100, 2, 2));
        assert_eq!(outside.size(), (0, 0));
        assert!(outside.is_empty());
    }

    #[test]
    fn from_pixels_validates_arguments() {
        assert_eq!(
            Surface::from_pixels(2, 2, vec![1, 2, 3]).err(),
            Some(SurfaceError::SizeMismatch {
                pixels: 3,
                expected: 4
            })
        );
        assert_eq!(
            Surface::<u8>::from_pixels(-1, 2, vec![]).err(),
            Some(SurfaceError::NegativeSize {
                width: -1,
                height: 2
            })
        );
        assert!(Surface::from_pixels(2, 2, vec![1, 2, 3, 4]).is_ok());
    }

    #[test]
    fn bilinear_sample_on_pixel_centers() {
        let surface = SurfaceBgra::from_fn(2, 2, |x, y| {
            [
                rgba(255, 0, 0, 255),
                rgba(0, 255, 0, 255),
                rgba(0, 0, 255, 255),
                rgba(255, 255, 255, 255),
            ][(y * 2 + x) as usize]
        });
        assert_eq!(surface.get_bilinear_sample(0.0, 0.0), rgba(255, 0, 0, 255));
        assert_eq!(surface.get_bilinear_sample(1.0, 0.0), rgba(0, 255, 0, 255));
        assert_eq!(
            surface.get_bilinear_sample(1.0, 1.0),
            rgba(255, 255, 255, 255)
        );
        // Между центрами: равные веса четырёх соседей, 2·255·16384 / (4·255·16384) = 127,5 → 127.
        assert_eq!(
            surface.get_bilinear_sample(0.5, 0.5),
            rgba(127, 127, 127, 255)
        );
        // За пределами — прозрачный чёрный.
        assert_eq!(
            surface.get_bilinear_sample(2.0, 0.0),
            ColorBgra::from_u32(0)
        );
        assert_eq!(
            surface.get_bilinear_sample(-0.1, 0.0),
            ColorBgra::from_u32(0)
        );
        assert_eq!(
            surface.get_bilinear_sample(f32::NAN, 0.0),
            ColorBgra::TRANSPARENT
        );
        assert_eq!(
            surface.get_bilinear_sample(0.0, f32::INFINITY),
            ColorBgra::TRANSPARENT
        );
    }

    #[test]
    fn bilinear_sample_between_two_pixels() {
        let surface = SurfaceBgra::from_fn(2, 1, |x, _| {
            [rgba(0, 0, 0, 255), rgba(200, 100, 50, 255)][x as usize]
        });
        assert_eq!(
            surface.get_bilinear_sample(0.5, 0.0),
            rgba(100, 50, 25, 255)
        );
        // На правом краю сосед справа — тот же пиксель.
        assert_eq!(
            surface.get_bilinear_sample(1.5, 0.0),
            rgba(200, 100, 50, 255)
        );
    }

    #[test]
    fn bilinear_sample_clamped_and_wrapped() {
        let black = rgba(0, 0, 0, 255);
        let colored = rgba(200, 100, 50, 255);
        let surface = SurfaceBgra::from_fn(2, 1, |x, _| [black, colored][x as usize]);

        // Зажатие: за краем — крайний пиксель.
        assert_eq!(surface.get_bilinear_sample_clamped(-5.0, 0.0), black);
        assert_eq!(surface.get_bilinear_sample_clamped(5.0, 0.0), colored);
        assert_eq!(
            surface.get_bilinear_sample_clamped(f32::NAN, 0.0),
            ColorBgra::TRANSPARENT
        );

        // Заворачивание: x = −1 — это последний столбец, x = 2 — первый.
        assert_eq!(surface.get_bilinear_sample_wrapped(-1.0, 0.0), colored);
        assert_eq!(surface.get_bilinear_sample_wrapped(2.0, 0.0), black);
        assert_eq!(wrap_index(-3, 2), 1);
        assert_eq!(wrap_index(5, 2), 1);
    }
}
