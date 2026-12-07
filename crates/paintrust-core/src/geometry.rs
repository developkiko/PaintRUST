//! Целочисленная геометрия растра: прямоугольники и строки развёртки.
//!
//! Прототипы — `System.Drawing.Rectangle` и структура `PaintDotNet.Scanline` из
//! paint.net 3.36.7 (`Core/Scanline.cs`).

/// Прямоугольник со сторонами на целых координатах.
///
/// `x`, `y` — левый верхний угол, `width`, `height` — размеры в пикселях. Правая и нижняя
/// границы исключающие: пиксель с индексом `width` уже не принадлежит прямоугольнику.
/// Так же устроен `System.Drawing.Rectangle`, на котором держится paint.net.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RectInt {
    /// Координата левого края.
    pub x: i32,
    /// Координата верхнего края.
    pub y: i32,
    /// Ширина в пикселях.
    pub width: i32,
    /// Высота в пикселях.
    pub height: i32,
}

impl RectInt {
    /// Прямоугольник с левым верхним углом в `(x, y)` и данными размерами.
    #[inline(always)]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> RectInt {
        RectInt {
            x,
            y,
            width,
            height,
        }
    }

    /// Прямоугольник с началом в нуле и данными размерами.
    #[inline(always)]
    pub const fn at_origin(width: i32, height: i32) -> RectInt {
        RectInt {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    /// Прямоугольник по границам: `left` и `top` включаются, `right` и `bottom` — нет.
    #[inline(always)]
    pub const fn from_ltrb(left: i32, top: i32, right: i32, bottom: i32) -> RectInt {
        RectInt {
            x: left,
            y: top,
            width: right.wrapping_sub(left),
            height: bottom.wrapping_sub(top),
        }
    }

    /// Левый край.
    #[inline(always)]
    pub const fn left(self) -> i32 {
        self.x
    }

    /// Верхний край.
    #[inline(always)]
    pub const fn top(self) -> i32 {
        self.y
    }

    /// Правый край: первый пиксель за пределами прямоугольника.
    #[inline(always)]
    pub const fn right(self) -> i32 {
        self.x.wrapping_add(self.width)
    }

    /// Нижний край: первая строка за пределами прямоугольника.
    #[inline(always)]
    pub const fn bottom(self) -> i32 {
        self.y.wrapping_add(self.height)
    }

    /// Не содержит ни одного пикселя: ширина или высота не положительна.
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Число пикселей.
    #[inline(always)]
    pub const fn area(self) -> u64 {
        if self.is_empty() {
            0
        } else {
            (self.width as u64) * (self.height as u64)
        }
    }

    /// Попадает ли пиксель `(x, y)` в прямоугольник.
    #[inline(always)]
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left() && x < self.right() && y >= self.top() && y < self.bottom()
    }

    /// Лежит ли `other` целиком внутри: его границы не выходят за границы прямоугольника.
    ///
    /// Прямоугольник без пикселей считается лежащим, если его края внутри, — как в
    /// `System.Drawing.Rectangle.Contains`.
    #[inline(always)]
    pub const fn contains_rect(self, other: RectInt) -> bool {
        other.left() >= self.left()
            && other.right() <= self.right()
            && other.top() >= self.top()
            && other.bottom() <= self.bottom()
    }

    /// Есть ли у прямоугольников общие пиксели.
    #[inline(always)]
    pub const fn intersects(self, other: RectInt) -> bool {
        other.left() < self.right()
            && self.left() < other.right()
            && other.top() < self.bottom()
            && self.top() < other.bottom()
    }

    /// Пересечение: прямоугольник из общих пикселей, либо `None`, если их нет.
    #[inline(always)]
    pub const fn intersection(self, other: RectInt) -> Option<RectInt> {
        let left = if self.left() > other.left() {
            self.left()
        } else {
            other.left()
        };
        let top = if self.top() > other.top() {
            self.top()
        } else {
            other.top()
        };
        let right = if self.right() < other.right() {
            self.right()
        } else {
            other.right()
        };
        let bottom = if self.bottom() < other.bottom() {
            self.bottom()
        } else {
            other.bottom()
        };
        if left < right && top < bottom {
            Some(RectInt::from_ltrb(left, top, right, bottom))
        } else {
            None
        }
    }

    /// Объединение: наименьший прямоугольник, содержащий пиксели обоих. Прямоугольник
    /// без пикселей не влияет на результат.
    #[inline]
    pub fn union(self, other: RectInt) -> RectInt {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        RectInt::from_ltrb(
            self.left().min(other.left()),
            self.top().min(other.top()),
            self.right().max(other.right()),
            self.bottom().max(other.bottom()),
        )
    }

    /// Прямоугольник, сдвинутый на `(dx, dy)` пикселей.
    #[inline(always)]
    pub const fn translate(self, dx: i32, dy: i32) -> RectInt {
        RectInt {
            x: self.x.wrapping_add(dx),
            y: self.y.wrapping_add(dy),
            width: self.width,
            height: self.height,
        }
    }

    /// Усекает прямоугольник до `clip`, если они пересекаются.
    #[inline(always)]
    pub const fn clipped_to(self, clip: RectInt) -> Option<RectInt> {
        self.intersection(clip)
    }
}

impl std::ops::Add<(i32, i32)> for RectInt {
    type Output = RectInt;

    /// Сдвиг: `rect + (dx, dy)`.
    #[inline(always)]
    fn add(self, (dx, dy): (i32, i32)) -> RectInt {
        self.translate(dx, dy)
    }
}

/// Горизонтальный отрезок пикселей: строка `y`, начиная с пикселя `x`, длиной `length`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Scanline {
    /// Индекс первого пикселя отрезка.
    pub x: i32,
    /// Индекс строки.
    pub y: i32,
    /// Число пикселей.
    pub length: i32,
}

impl Scanline {
    /// Отрезок строки `y` из `length` пикселей, начиная с `x`.
    #[inline(always)]
    pub const fn new(x: i32, y: i32, length: i32) -> Scanline {
        Scanline { x, y, length }
    }

    /// Первый пиксель за пределами отрезка.
    #[inline(always)]
    pub const fn x_end(self) -> i32 {
        self.x.wrapping_add(self.length)
    }

    /// Часть отрезка, лежащая в `clip`, либо `None`, если общей части нет.
    #[inline(always)]
    pub fn clipped_to(self, clip: RectInt) -> Option<Scanline> {
        if self.y < clip.top() || self.y >= clip.bottom() {
            return None;
        }
        let start = self.x.max(clip.left());
        let end = self.x_end().min(clip.right());
        if start < end {
            Some(Scanline::new(start, self.y, end - start))
        } else {
            None
        }
    }
}

impl std::fmt::Display for Scanline {
    /// Запись в виде `(x,y):[length]`, как в paint.net.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({},{}):[{}]", self.x, self.y, self.length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: RectInt = RectInt::new(10, 20, 30, 40);

    #[test]
    fn edges_are_exclusive() {
        assert_eq!(UNIT.left(), 10);
        assert_eq!(UNIT.top(), 20);
        assert_eq!(UNIT.right(), 40);
        assert_eq!(UNIT.bottom(), 60);
        assert_eq!(UNIT.area(), 1200);
        assert_eq!(RectInt::from_ltrb(10, 20, 40, 60), UNIT);
        assert!(RectInt::from_ltrb(5, 7, 5, 9).is_empty());
        assert_eq!(RectInt::at_origin(30, 40).translate(10, 20), UNIT);
        assert_eq!(UNIT.translate(-10, -20), RectInt::at_origin(30, 40));
        assert_eq!(UNIT + (1, 2), RectInt::new(11, 22, 30, 40));
    }

    #[test]
    fn contains_uses_half_open_bounds() {
        assert!(UNIT.contains(10, 20));
        assert!(UNIT.contains(39, 59));
        assert!(!UNIT.contains(9, 20));
        assert!(!UNIT.contains(40, 20));
        assert!(!UNIT.contains(10, 60));
        assert!(!RectInt::new(0, 0, 0, 10).contains(0, 0));
    }

    #[test]
    fn intersection_and_overlap() {
        let overlapping = RectInt::new(30, 40, 50, 50);
        assert_eq!(
            UNIT.intersection(overlapping),
            Some(RectInt::new(30, 40, 10, 20))
        );
        assert_eq!(
            UNIT.clipped_to(overlapping),
            Some(RectInt::new(30, 40, 10, 20))
        );
        assert!(UNIT.intersects(overlapping));

        let touching = RectInt::new(40, 20, 10, 10);
        assert_eq!(UNIT.intersection(touching), None);
        assert!(!UNIT.intersects(touching));

        let separate = RectInt::new(100, 100, 5, 5);
        assert_eq!(UNIT.intersection(separate), None);
        assert!(!UNIT.intersects(separate));

        assert_eq!(UNIT.intersection(UNIT), Some(UNIT));
        assert_eq!(UNIT.intersection(RectInt::new(0, 0, 0, 0)), None);
    }

    #[test]
    fn union_ignores_empty_rects() {
        let other = RectInt::new(0, 0, 15, 30);
        assert_eq!(UNIT.union(other), RectInt::from_ltrb(0, 0, 40, 60));
        assert_eq!(UNIT.union(RectInt::new(5, 5, 0, 0)), UNIT);
        assert_eq!(RectInt::new(5, 5, 0, 0).union(UNIT), UNIT);
    }

    #[test]
    fn contains_rect() {
        let inner = RectInt::new(15, 25, 5, 5);
        assert!(UNIT.contains_rect(inner));
        assert!(!UNIT.contains_rect(RectInt::new(5, 25, 5, 5)));
        assert!(!inner.contains_rect(UNIT));
        assert!(UNIT.contains_rect(UNIT));
        // Прямоугольник без пикселей: смотрим только на его края.
        assert!(UNIT.contains_rect(RectInt::new(15, 25, 0, 0)));
    }

    #[test]
    fn scanline_clipping() {
        let clip = RectInt::new(5, 0, 10, 1);
        assert_eq!(
            Scanline::new(0, 0, 20).clipped_to(clip),
            Some(Scanline::new(5, 0, 10))
        );
        assert_eq!(
            Scanline::new(8, 0, 3).clipped_to(clip),
            Some(Scanline::new(8, 0, 3))
        );
        assert_eq!(
            Scanline::new(0, 1, 20).clipped_to(clip),
            None,
            "другая строка"
        );
        assert_eq!(Scanline::new(20, 0, 5).clipped_to(clip), None);
        assert_eq!(
            Scanline::new(15, 0, 5).clipped_to(clip),
            None,
            "касается края"
        );
        assert_eq!(Scanline::new(5, 0, 10).x_end(), 15);
        assert_eq!(Scanline::new(5, 0, 10).to_string(), "(5,0):[10]");
    }
}
