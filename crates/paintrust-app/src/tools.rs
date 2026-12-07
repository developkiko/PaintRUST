//! Инструменты: перечень и действия над пикселями.
//!
//! Перечень и порядок инструментов — как на панели paint.net. Реализованы пока
//! простые варианты без сглаживания и без выделения: точные алгоритмы оригинала
//! (строчная растеризация с покрытием, мазки кисти, выделения) переносятся позже.

use egui::{Rect, Vec2, pos2};
use paintrust_core::{ColorBgra, SurfaceBgra};

/// Инструмент.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    /// Прямоугольное выделение.
    RectangleSelect,
    /// Перемещение выделенных пикселей.
    MoveSelectedPixels,
    /// Лассо.
    LassoSelect,
    /// Перемещение выделения.
    MoveSelection,
    /// Эллиптическое выделение.
    EllipseSelect,
    /// Масштаб.
    Zoom,
    /// Рука: прокрутка.
    Pan,
    /// Волшебная палочка.
    MagicWand,
    /// Текст.
    Text,
    /// Градиент.
    Gradient,
    /// Заливка.
    PaintBucket,
    /// Ластик.
    Eraser,
    /// Карандаш.
    Pencil,
    /// Пипетка.
    ColorPicker,
    /// Штамп.
    CloneStamp,
    /// Перекрашивание.
    Recolor,
    /// Кисть.
    Brush,
    /// Прямоугольник.
    Rectangle,
    /// Эллипс.
    Ellipse,
    /// Произвольная фигура.
    FreeformShape,
    /// Линия или кривая.
    LineCurve,
}

impl Tool {
    /// Инструменты в порядке панели paint.net.
    pub const ALL: [Tool; 21] = [
        Tool::RectangleSelect,
        Tool::MoveSelectedPixels,
        Tool::LassoSelect,
        Tool::MoveSelection,
        Tool::EllipseSelect,
        Tool::Zoom,
        Tool::Pan,
        Tool::MagicWand,
        Tool::Text,
        Tool::Gradient,
        Tool::PaintBucket,
        Tool::Eraser,
        Tool::Pencil,
        Tool::ColorPicker,
        Tool::CloneStamp,
        Tool::Recolor,
        Tool::Brush,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::FreeformShape,
        Tool::LineCurve,
    ];

    /// Название, под которым инструмент показан в paint.net.
    pub const fn name(self) -> &'static str {
        match self {
            Tool::RectangleSelect => "Rectangle Select",
            Tool::MoveSelectedPixels => "Move Selected Pixels",
            Tool::LassoSelect => "Lasso Select",
            Tool::MoveSelection => "Move Selection",
            Tool::EllipseSelect => "Ellipse Select",
            Tool::Zoom => "Zoom",
            Tool::Pan => "Pan",
            Tool::MagicWand => "Magic Wand",
            Tool::Text => "Text",
            Tool::Gradient => "Gradient",
            Tool::PaintBucket => "Paint Bucket",
            Tool::Eraser => "Eraser",
            Tool::Pencil => "Pencil",
            Tool::ColorPicker => "Color Picker",
            Tool::CloneStamp => "Clone Stamp",
            Tool::Recolor => "Recolor",
            Tool::Brush => "Brush",
            Tool::Rectangle => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::FreeformShape => "Freeform Shape",
            Tool::LineCurve => "Line / Curve",
        }
    }

    /// Работает ли инструмент в текущей версии.
    pub const fn implemented(self) -> bool {
        matches!(
            self,
            Tool::Pan
                | Tool::PaintBucket
                | Tool::Eraser
                | Tool::Pencil
                | Tool::ColorPicker
                | Tool::Rectangle
                | Tool::Ellipse
        )
    }
}

/// Параметры инструментов.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolOptions {
    /// Диаметр кисти, карандаша и ластика в пикселях изображения.
    pub brush_size: f32,
    /// Допуск заливки в процентах: 0 заливает только равные цвета, 100 — всё.
    pub tolerance: f32,
    /// Заливать фигуры цветом (иначе только рамка).
    pub fill_shapes: bool,
}

impl Default for ToolOptions {
    fn default() -> ToolOptions {
        ToolOptions {
            brush_size: 2.0,
            tolerance: 50.0,
            fill_shapes: true,
        }
    }
}

/// Точки для отпечатков кисти вдоль отрезка — с шагом не больше трети радиуса,
/// чтобы мазок не распадался на точки.
pub fn stroke_points(from: Vec2, to: Vec2, radius: f32) -> Vec<Vec2> {
    let length = (to - from).length();
    let step = (radius / 3.0).max(0.25);
    let count = (length / step).ceil().max(1.0) as usize;
    (0..=count)
        .map(|index| from + (to - from) * (index as f32 / count as f32))
        .collect()
}

/// Закрашивает круг радиусом `radius` вокруг точки `center` (в координатах изображения).
pub fn stamp(surface: &mut SurfaceBgra, center: Vec2, radius: f32, color: ColorBgra) {
    for_each_pixel_in_circle(surface, center, radius, |_, _, pixel| *pixel = color);
}

/// Стирает круг радиусом `radius` вокруг точки `center`.
pub fn erase(surface: &mut SurfaceBgra, center: Vec2, radius: f32) {
    for_each_pixel_in_circle(surface, center, radius, |_, _, pixel| {
        *pixel = ColorBgra::ZERO
    });
}

/// Применяет `apply` к пикселям, центры которых лежат внутри круга.
fn for_each_pixel_in_circle(
    surface: &mut SurfaceBgra,
    center: Vec2,
    radius: f32,
    mut apply: impl FnMut(i32, i32, &mut ColorBgra),
) {
    let radius = radius.max(0.5);
    let area = Rect::from_center_size(pos2(center.x, center.y), Vec2::splat(radius * 2.0 + 1.0));
    let bounds = paintrust_core::RectInt::new(
        area.min.x.floor() as i32,
        area.min.y.floor() as i32,
        area.width().ceil() as i32 + 1,
        area.height().ceil() as i32 + 1,
    );
    let Some(bounds) = surface.bounds().intersection(bounds) else {
        return;
    };
    let radius_squared = radius * radius;
    for y in bounds.y..bounds.bottom() {
        for x in bounds.x..bounds.right() {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            if dx * dx + dy * dy <= radius_squared {
                apply(x, y, &mut surface[(x, y)]);
            }
        }
    }
}

/// Заливает цветом `color` область из пикселей, соединённых с `start` и похожих
/// на исходный цвет не менее чем на `tolerance` процентов.
pub fn flood_fill(surface: &mut SurfaceBgra, start: (i32, i32), color: ColorBgra, tolerance: f32) {
    let Some(origin) = surface.get(start.0, start.1) else {
        return;
    };
    let (width, height) = (surface.width(), surface.height());
    let mut visited = vec![false; surface.len()];
    let mut queue = vec![start];
    // Наибольшее расстояние цветов — между чёрным и белым непрозрачным.
    let max_distance = (3.0f32 * 255.0 * 255.0 + 255.0 * 255.0).sqrt();
    let limit = tolerance.clamp(0.0, 100.0) / 100.0 * max_distance;
    let matches = |pixel: ColorBgra| color_distance(origin, pixel) <= limit;

    let index = |x: i32, y: i32| (y * width + x) as usize;
    visited[index(start.0, start.1)] = true;
    if matches(origin) {
        surface[(start.0, start.1)] = color;
    }

    while let Some((x, y)) = queue.pop() {
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            let position = index(nx, ny);
            if visited[position] {
                continue;
            }
            visited[position] = true;
            let pixel = surface[(nx, ny)];
            if matches(pixel) {
                surface[(nx, ny)] = color;
                queue.push((nx, ny));
            }
        }
    }
}

/// Расстояние между цветами в пространстве RGBA.
fn color_distance(a: ColorBgra, b: ColorBgra) -> f32 {
    let square = |x: f32| x * x;
    (square(i32::from(a.r) as f32 - f32::from(b.r))
        + square(i32::from(a.g) as f32 - f32::from(b.g))
        + square(i32::from(a.b) as f32 - f32::from(b.b))
        + square(i32::from(a.a) as f32 - f32::from(b.a)))
    .sqrt()
}

/// Закрашивает прямоугольник или эллипс в границах `bounds` (в координатах изображения).
///
/// Без заливки рисуется рамка толщиной в один пиксель. Края получаются резкими:
/// сглаживание переносится вместе со строчными растеризаторами оригинала.
pub fn fill_shape(
    surface: &mut SurfaceBgra,
    bounds: Rect,
    ellipse: bool,
    color: ColorBgra,
    fill: bool,
) {
    let area = paintrust_core::RectInt::new(
        bounds.min.x.floor() as i32,
        bounds.min.y.floor() as i32,
        bounds.width().ceil() as i32 + 1,
        bounds.height().ceil() as i32 + 1,
    );
    let Some(area) = surface.bounds().intersection(area) else {
        return;
    };
    let center = bounds.center().to_vec2();
    let radii = bounds.size() / 2.0;
    let inner = Rect::from_min_max(bounds.min + Vec2::splat(1.0), bounds.max - Vec2::splat(1.0));
    let inner_radii = (radii - Vec2::splat(1.0)).max(Vec2::splat(0.5));

    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            let point = pos2(x as f32 + 0.5, y as f32 + 0.5);
            let offset = point.to_vec2() - center;
            let inside = if ellipse {
                (offset / radii).length_sq() <= 1.0
            } else {
                bounds.contains(point)
            };
            if !inside {
                continue;
            }
            let on_edge = if ellipse {
                (offset / inner_radii).length_sq() > 1.0
            } else {
                !inner.contains(point)
            };
            if fill || on_edge {
                surface[(x, y)] = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: ColorBgra = ColorBgra::from_bgr(0, 0, 255);
    const BLUE: ColorBgra = ColorBgra::from_bgr(255, 0, 0);

    #[test]
    fn tool_list_matches_paint_net_panel() {
        assert_eq!(Tool::ALL.len(), 21);
        assert_eq!(Tool::ALL[Tool::ALL.len() - 1], Tool::LineCurve);
        assert_eq!(
            Tool::ALL.iter().filter(|tool| tool.implemented()).count(),
            7
        );
        assert!(!Tool::MagicWand.implemented());
    }

    #[test]
    fn stamp_fills_a_circle_and_is_clipped() {
        let mut surface = SurfaceBgra::new(8, 8);
        stamp(&mut surface, Vec2::new(4.0, 4.0), 2.0, RED);
        assert_eq!(surface[(4, 4)], RED);
        assert_eq!(
            surface[(5, 4)],
            RED,
            "центр пикселя (5,5)·: 1,5² + 0,5² ≤ 4"
        );
        assert_eq!(
            surface[(6, 4)],
            ColorBgra::ZERO,
            "центр пикселя на расстоянии 2,5 > 2"
        );
        assert_eq!(surface[(3, 3)], RED, "по диагонали от центра");
        assert_eq!(surface[(2, 2)], ColorBgra::ZERO, "1,5² + 1,5² > 4");
        assert_eq!(surface[(0, 0)], ColorBgra::ZERO);

        erase(&mut surface, Vec2::new(4.0, 4.0), 50.0);
        assert_eq!(surface.pixels(), &[ColorBgra::ZERO; 64]);
    }

    #[test]
    fn stroke_points_are_dense() {
        let points = stroke_points(Vec2::new(0.0, 0.0), Vec2::new(9.0, 0.0), 3.0);
        assert!(points.len() >= 9);
        assert_eq!(points[0], Vec2::new(0.0, 0.0));
        assert_eq!(*points.last().unwrap(), Vec2::new(9.0, 0.0));
    }

    #[test]
    fn flood_fill_stops_at_color_boundary_and_tolerates_noise() {
        let mut surface = SurfaceBgra::from_fn(4, 2, |x, _| if x < 2 { BLUE } else { RED });
        flood_fill(&mut surface, (0, 0), ColorBgra::WHITE, 0.0);
        assert_eq!(surface[(1, 1)], ColorBgra::WHITE);
        assert_eq!(surface[(2, 1)], RED, "другой цвет не заливается");
        flood_fill(&mut surface, (3, 0), ColorBgra::BLACK, 0.0);
        assert_eq!(surface[(3, 0)], ColorBgra::BLACK);

        let mut noisy = SurfaceBgra::from_fn(3, 1, |x, _| {
            ColorBgra::from_bgr(100 + x as u8, 100 + x as u8, 100 + x as u8)
        });
        flood_fill(&mut noisy, (0, 0), ColorBgra::WHITE, 5.0);
        assert_eq!(
            noisy[(2, 0)],
            ColorBgra::WHITE,
            "разница в 2 на канал в пределах допуска"
        );
    }

    #[test]
    fn shapes_are_filled_or_outlined() {
        let bounds = Rect::from_min_max(pos2(1.0, 1.0), pos2(5.0, 4.0));
        let mut surface = SurfaceBgra::new(6, 5);
        fill_shape(&mut surface, bounds, false, RED, true);
        assert_eq!(surface[(1, 1)], RED);
        assert_eq!(surface[(4, 3)], RED);
        assert_eq!(surface[(5, 3)], ColorBgra::ZERO);

        let mut outline = SurfaceBgra::new(6, 5);
        fill_shape(&mut outline, bounds, false, RED, false);
        assert_eq!(outline[(1, 1)], RED);
        assert_eq!(outline[(2, 2)], ColorBgra::ZERO, "внутри рамки пусто");
        assert_eq!(outline[(4, 2)], RED);

        let mut ellipse = SurfaceBgra::new(8, 8);
        fill_shape(
            &mut ellipse,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(8.0, 8.0)),
            true,
            RED,
            true,
        );
        assert_eq!(ellipse[(4, 4)], RED);
        assert_eq!(ellipse[(0, 0)], ColorBgra::ZERO, "угол вне эллипса");
        assert_eq!(ellipse[(0, 4)], RED);
    }
}
