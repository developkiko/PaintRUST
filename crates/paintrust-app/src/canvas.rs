//! Холст: вид документа на экране, преобразование координат, отрисовка.
//!
//! Масштаб и положение документа в рабочей области. Отрисовка — композиция слоёв
//! документа как текстура egui поверх шахматного фона, обозначающего прозрачность.

use egui::{Color32, Pos2, Rect, Vec2, pos2};

/// Ступени масштаба холста, как на ползунке paint.net: от 1/32 до 32.
pub const ZOOM_STEPS: [f32; 18] = [
    1.0 / 32.0,
    1.0 / 16.0,
    1.0 / 8.0,
    1.0 / 6.0,
    1.0 / 4.0,
    1.0 / 3.0,
    1.0 / 2.0,
    2.0 / 3.0,
    1.0,
    2.0,
    3.0,
    4.0,
    6.0,
    8.0,
    12.0,
    16.0,
    24.0,
    32.0,
];

/// Вид документа: масштаб и положение на экране.
///
/// Координаты рабочей области отсчитываются от левого верхнего угла холста.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasView {
    /// Масштаб: 1.0 — один пиксель изображения занимает один логический пиксель.
    pub zoom: f32,
    /// Положение левого верхнего угла изображения в координатах рабочей области.
    pub pan: Pos2,
}

impl Default for CanvasView {
    fn default() -> CanvasView {
        CanvasView {
            zoom: 1.0,
            pan: pos2(20.0, 20.0),
        }
    }
}

impl CanvasView {
    /// Точка рабочей области в координатах изображения (начало — левый верхний угол).
    pub fn screen_to_image(&self, point: Pos2) -> Vec2 {
        (point - self.pan) / self.zoom
    }

    /// Прямоугольник изображения в координатах рабочей области.
    pub fn image_rect(&self, size: (i32, i32)) -> Rect {
        let size = Vec2::new(size.0 as f32, size.1 as f32);
        Rect::from_min_size(self.pan, size * self.zoom)
    }

    /// Индекс ближайшей не меньшей ступени масштаба.
    pub fn zoom_step(&self) -> usize {
        ZOOM_STEPS
            .iter()
            .position(|step| *step >= self.zoom)
            .unwrap_or(ZOOM_STEPS.len() - 1)
    }

    /// Задаёт масштаб, удерживая точку изображения под `anchor` на месте.
    pub fn zoom_at(&mut self, zoom: f32, anchor: Pos2) {
        let image_point = self.screen_to_image(anchor);
        self.zoom = zoom.clamp(ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
        self.pan = anchor - image_point * self.zoom;
    }

    /// Шаг масштаба относительно текущего: `direction` < 0 уменьшает, > 0 увеличивает.
    pub fn zoom_step_to(&mut self, direction: i32, anchor: Pos2) {
        let current = self.zoom_step() as i32 + direction.signum();
        let index = (current.max(0) as usize).min(ZOOM_STEPS.len() - 1);
        self.zoom_at(ZOOM_STEPS[index], anchor);
    }

    /// Вписывает изображение в область `area`: масштаб не больше 1, изображение по центру.
    ///
    /// Область без положительных размеров оставляет вид прежним.
    pub fn fit_to(&mut self, size: (i32, i32), area: Vec2) {
        if !area.x.is_finite() || !area.y.is_finite() || area.x <= 0.0 || area.y <= 0.0 {
            return;
        }
        let image = Vec2::new(size.0 as f32, size.1 as f32);
        let fit = (area.x / image.x).min(area.y / image.y);
        let index = ZOOM_STEPS
            .iter()
            .rposition(|step| *step <= fit)
            .unwrap_or(0);
        self.zoom = ZOOM_STEPS[index];
        self.pan = pos2(
            ((area.x - image.x * self.zoom) / 2.0).max(0.0),
            ((area.y - image.y * self.zoom) / 2.0).max(0.0),
        );
    }

    /// Процент масштаба для статусной строки: `100` означает 1:1.
    pub fn zoom_percent(&self) -> i32 {
        (self.zoom * 100.0).round() as i32
    }
}

/// Рисует шахматный фон, обозначающий прозрачность, в прямоугольнике `rect`.
///
/// Клетка — 8 логических пикселей и не масштабируется вместе с изображением.
pub fn paint_checkerboard(painter: &egui::Painter, rect: Rect, clip: Rect) {
    let cell = 8.0;
    let light = Color32::from_gray(204);
    let dark = Color32::from_gray(153);
    let visible = rect.intersect(clip);
    if !visible.is_positive() {
        return;
    }
    let columns = (visible.right() / cell).ceil() as i32 - (visible.left() / cell).floor() as i32;
    let rows = (visible.bottom() / cell).ceil() as i32 - (visible.top() / cell).floor() as i32;

    for row in 0..=rows {
        for column in 0..=columns {
            let min = pos2(
                (visible.left() / cell).floor() * cell + column as f32 * cell,
                (visible.top() / cell).floor() * cell + row as f32 * cell,
            );
            let square = Rect::from_min_size(min, Vec2::splat(cell)).intersect(visible);
            let even = (row
                + column
                + (visible.left() / cell).floor() as i32
                + (visible.top() / cell).floor() as i32)
                .rem_euclid(2)
                == 0;
            painter.rect_filled(square, 0.0, if even { light } else { dark });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Rect;

    fn view(zoom: f32, x: f32, y: f32) -> CanvasView {
        CanvasView {
            zoom,
            pan: pos2(x, y),
        }
    }

    #[test]
    fn coordinates_round_trip() {
        let view = view(0.5, 10.0, 20.0);
        let image = view.screen_to_image(pos2(14.0, 26.0));
        assert_eq!(image, Vec2::new(8.0, 12.0));
        let rect = view.image_rect((8, 12));
        assert_eq!((rect.width(), rect.height()), (4.0, 6.0));
        assert_eq!(rect.min, pos2(10.0, 20.0));
    }

    #[test]
    fn zoom_keeps_anchor_in_place() {
        let mut view = view(1.0, 0.0, 0.0);
        let anchor = pos2(100.0, 50.0);
        view.zoom_at(4.0, anchor);
        assert_eq!(view.zoom, 4.0);
        assert_eq!(view.screen_to_image(anchor), Vec2::new(100.0, 50.0));
        assert_eq!(view.image_rect((10, 10)).size(), Vec2::splat(40.0));
    }

    #[test]
    fn zoom_steps_follow_the_scale_and_stop_at_the_ends() {
        let anchor = pos2(0.0, 0.0);
        let mut view = CanvasView::default();
        assert_eq!(view.zoom_step(), 8);
        view.zoom_step_to(1, anchor);
        assert_eq!(view.zoom, 2.0);
        view.zoom_step_to(-3, anchor);
        assert_eq!(view.zoom, 1.0, "важен только знак направления");
        view.zoom_step_to(-1, anchor);
        assert_eq!(view.zoom, 2.0 / 3.0);
        view.zoom_step_to(0, anchor);
        assert_eq!(
            view.zoom,
            2.0 / 3.0,
            "нулевое направление не меняет масштаб"
        );
        for _ in 0..40 {
            view.zoom_step_to(-1, anchor);
        }
        assert_eq!(view.zoom, ZOOM_STEPS[0]);
        for _ in 0..40 {
            view.zoom_step_to(1, anchor);
        }
        assert_eq!(view.zoom, ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
        assert_eq!(view.zoom_percent(), 3200);
    }

    #[test]
    fn fit_centers_the_image_without_upscaling() {
        let mut view = CanvasView::default();
        view.fit_to((800, 600), Vec2::new(1000.0, 800.0));
        assert_eq!(view.zoom, 1.0, "изображение помещается — масштаб 100%");
        assert_eq!(view.pan, pos2(100.0, 100.0));

        view.fit_to((1600, 600), Vec2::new(1000.0, 800.0));
        assert_eq!(view.zoom, 0.5);
        let rect = view.image_rect((1600, 600));
        assert_eq!((rect.width(), rect.height()), (800.0, 300.0));
        assert_eq!(rect.center(), pos2(500.0, 400.0));

        view.fit_to((800, 600), Vec2::new(10.0, 10.0));
        assert_eq!(view.zoom, ZOOM_STEPS[0]);
        assert_eq!(view.pan, pos2(0.0, 0.0), "без отрицательных полей");

        let before = view;
        view.fit_to((800, 600), Vec2::new(0.0, -40.0));
        assert_eq!(view, before, "холст без размера не меняет вид");
    }

    #[test]
    fn zoom_percent_rounds() {
        assert_eq!(view(2.0 / 3.0, 0.0, 0.0).zoom_percent(), 67);
        assert_eq!(view(1.0 / 32.0, 0.0, 0.0).zoom_percent(), 3);
    }

    #[test]
    fn rect_helpers_used_by_checkerboard() {
        let a = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(10.0));
        let b = Rect::from_min_size(pos2(5.0, 5.0), Vec2::splat(10.0));
        assert_eq!(
            a.intersect(b),
            Rect::from_min_max(pos2(5.0, 5.0), pos2(10.0, 10.0))
        );
        assert!(!Rect::from_min_max(pos2(1.0, 1.0), pos2(1.0, 5.0)).is_positive());
    }
}
