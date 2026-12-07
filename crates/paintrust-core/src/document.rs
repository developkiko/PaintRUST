//! Документ: изображение из слоёв и композиция слоёв в одно изображение.
//!
//! Прототипы — `PaintDotNet.Document`, `PaintDotNet.Layer` и `PaintDotNet.BitmapLayer`
//! из paint.net 3.36.7 (`Data/Document.cs`, `Data/Layer.cs`, `Data/BitmapLayer.cs`).
//! Композиция перенесена из `Document.Render(args, roi, clearBackground)`,
//! `Document.ClearBackground` и `BitmapLayer.RenderImpl`; она же даёт изображение,
//! которое сохраняется в файл и выводится на холст.

use crate::ColorBgra;
use crate::blend::{BlendMode, BlendOp, CompositionOp};
use crate::geometry::RectInt;
use crate::surface::SurfaceBgra;

/// Слой растрового изображения.
///
/// Пиксели хранятся в прямом альфа-канале; [`Layer::opacity`] и [`Layer::blend_mode`]
/// задают, как слой накладывается на нижние.
#[derive(Clone)]
pub struct Layer {
    name: String,
    visible: bool,
    opacity: u8,
    blend_mode: BlendMode,
    surface: SurfaceBgra,
}

impl std::fmt::Debug for Layer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Layer")
            .field("name", &self.name)
            .field("visible", &self.visible)
            .field("opacity", &self.opacity)
            .field("blend_mode", &self.blend_mode)
            .field("size", &self.surface.size())
            .finish()
    }
}

impl Layer {
    /// Слой, заполненный одним цветом.
    ///
    /// # Panics
    ///
    /// Паникует при отрицательных размерах (как [`SurfaceBgra::filled`]).
    #[must_use]
    pub fn new(name: impl Into<String>, width: i32, height: i32, fill: ColorBgra) -> Layer {
        Layer::from_surface(name, SurfaceBgra::filled(width, height, fill))
    }

    /// Слой с готовыми пикселями.
    #[must_use]
    pub fn from_surface(name: impl Into<String>, surface: SurfaceBgra) -> Layer {
        Layer {
            name: name.into(),
            visible: true,
            opacity: 255,
            blend_mode: BlendMode::Normal,
            surface,
        }
    }

    /// Имя слоя.
    #[inline(always)]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Переименовывает слой.
    #[inline(always)]
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// Участвует ли слой в композиции.
    #[inline(always)]
    pub const fn visible(&self) -> bool {
        self.visible
    }

    /// Включает или выключает участие слоя в композиции.
    #[inline(always)]
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Непрозрачность слоя: 255 — без изменения.
    #[inline(always)]
    pub const fn opacity(&self) -> u8 {
        self.opacity
    }

    /// Задаёт непрозрачность слоя.
    #[inline(always)]
    pub fn set_opacity(&mut self, opacity: u8) {
        self.opacity = opacity;
    }

    /// Режим наложения слоя на нижние.
    #[inline(always)]
    pub const fn blend_mode(&self) -> BlendMode {
        self.blend_mode
    }

    /// Задаёт режим наложения слоя.
    #[inline(always)]
    pub fn set_blend_mode(&mut self, mode: BlendMode) {
        self.blend_mode = mode;
    }

    /// Пиксели слоя.
    #[inline(always)]
    pub fn surface(&self) -> &SurfaceBgra {
        &self.surface
    }

    /// Пиксели слоя, для изменения.
    #[inline(always)]
    pub fn surface_mut(&mut self) -> &mut SurfaceBgra {
        &mut self.surface
    }

    /// Ширина слоя в пикселях.
    #[inline(always)]
    pub const fn width(&self) -> i32 {
        self.surface.width()
    }

    /// Высота слоя в пикселях.
    #[inline(always)]
    pub const fn height(&self) -> i32 {
        self.surface.height()
    }

    /// Оператор, которым слой накладывается: режим с непрозрачностью слоя
    /// (`BitmapLayer.CompileBlendOp`).
    fn op(&self) -> BlendOp {
        BlendOp::with_opacity(self.blend_mode, self.opacity)
    }

    /// Накладывает область `roi` слоя на `dst` (`BitmapLayer.RenderImpl`).
    fn render(&self, roi: RectInt, dst: &mut SurfaceBgra) {
        if self.opacity == 0 {
            return;
        }
        let op = self.op();
        let x = roi.x as usize;
        let end = x + roi.width as usize;
        for (dst_row, src_row) in dst
            .rows_mut()
            .skip(roi.y as usize)
            .take(roi.height as usize)
            .zip(self.surface.rows().skip(roi.y as usize))
        {
            op.apply_in_place(&mut dst_row[x..end], &src_row[x..end]);
        }
    }
}

/// Документ: изображение из слоёв, от нижнего к верхнему.
#[derive(Clone)]
pub struct Document {
    width: i32,
    height: i32,
    layers: Vec<Layer>,
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Document")
            .field("size", &self.size())
            .field("layers", &self.layers)
            .finish()
    }
}

impl Document {
    /// Новый документ с одним непрозрачным белым слоем «Background», как создаёт
    /// paint.net через File → New.
    ///
    /// # Panics
    ///
    /// Паникует при отрицательных размерах.
    #[must_use]
    pub fn new(width: i32, height: i32) -> Document {
        Document::from_layer(Layer::new("Background", width, height, ColorBgra::WHITE))
    }

    /// Документ из одного слоя; размеры документа равны размерам слоя.
    #[must_use]
    pub fn from_layer(layer: Layer) -> Document {
        let (width, height) = (layer.width(), layer.height());
        Document {
            width,
            height,
            layers: vec![layer],
        }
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

    /// Прямоугольник документа.
    #[inline(always)]
    pub const fn bounds(&self) -> RectInt {
        RectInt::at_origin(self.width, self.height)
    }

    /// Слои от нижнего к верхнему.
    #[inline(always)]
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// Слои от нижнего к верхнему, для изменения.
    #[inline(always)]
    pub fn layers_mut(&mut self) -> &mut [Layer] {
        &mut self.layers
    }

    /// Слой с данным индексом: 0 — нижний.
    #[inline(always)]
    pub fn layer(&self, index: usize) -> Option<&Layer> {
        self.layers.get(index)
    }

    /// Слой с данным индексом, для изменения.
    #[inline(always)]
    pub fn layer_mut(&mut self, index: usize) -> Option<&mut Layer> {
        self.layers.get_mut(index)
    }

    /// Добавляет слой поверх остальных.
    pub fn add_layer(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    /// Вставляет слой на позицию `index`: 0 — под всеми, сверх длины списка —
    /// поверх всех.
    pub fn insert_layer(&mut self, index: usize, layer: Layer) {
        let index = index.min(self.layers.len());
        self.layers.insert(index, layer);
    }

    /// Удаляет слой с данным индексом.
    pub fn remove_layer(&mut self, index: usize) -> Option<Layer> {
        if index < self.layers.len() {
            Some(self.layers.remove(index))
        } else {
            None
        }
    }

    /// Переставляет слой: он окажется на месте `to`, остальные сдвинутся.
    ///
    /// Возвращает `false`, если индексы вне диапазона, и ничего не меняет.
    pub fn move_layer(&mut self, from: usize, to: usize) -> bool {
        if from >= self.layers.len() || to >= self.layers.len() {
            return false;
        }
        let layer = self.layers.remove(from);
        self.layers.insert(to, layer);
        true
    }

    /// Сливает слой `index` с лежащим под ним: пиксели слоя накладываются прямо на
    /// пиксели нижнего слоя, после чего верхний слой удаляется — независимо от
    /// видимости обоих (`MergeLayerDownFunction`).
    ///
    /// Возвращает `false` для нижнего слоя и для индексов вне диапазона; тогда
    /// документ не меняется.
    pub fn merge_layer_down(&mut self, index: usize) -> bool {
        let Some(bottom) = index.checked_sub(1) else {
            return false;
        };
        if index >= self.layers.len() {
            return false;
        }
        let bounds = self.bounds();
        let (below, top) = self.layers.split_at_mut(index);
        top[0].render(bounds, &mut below[bottom].surface);
        self.layers.remove(index);
        true
    }

    /// Новый документ с одним слоем «Background» — наложенными друг на друга
    /// пикселями этого документа (`Document.Flatten`).
    #[must_use]
    pub fn flattened(&self) -> Document {
        let mut document = Document::new(self.width, self.height);
        document.layers_mut()[0]
            .surface_mut()
            .clone_from(&self.compose());
        document
    }

    /// Изображение документа: все видимые слои, наложенные друг на друга.
    #[must_use]
    pub fn compose(&self) -> SurfaceBgra {
        let mut composed = SurfaceBgra::new(self.width, self.height);
        self.compose_into(self.bounds(), &mut composed, true);
        composed
    }

    /// Накладывает видимые слои на область `roi` поверхности `dst`
    /// (`Document.Render`).
    ///
    /// При `clear_background == false` слои накладываются на то, что уже есть в `dst`.
    /// Координаты `roi` — в системе документа; считается, что начало `dst` совпадает
    /// с началом документа.
    pub fn compose_into(&self, roi: RectInt, dst: &mut SurfaceBgra, clear_background: bool) {
        let Some(roi) = dst.bounds().intersection(roi) else {
            return;
        };

        let mut start = 0;
        if clear_background {
            // Первый слой с полной непрозрачностью в режиме Normal можно просто скопировать.
            let plain = self.layers.first().is_some_and(|layer| {
                layer.visible && layer.opacity == 255 && layer.blend_mode == BlendMode::Normal
            });
            if plain {
                dst.copy_region(&self.layers[0].surface, (0, 0), roi);
                start = 1;
            } else {
                dst.fill_rect(roi, ColorBgra::ZERO);
            }
        }

        for layer in &self.layers[start..] {
            if layer.visible {
                layer.render(roi, dst);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: ColorBgra = ColorBgra::from_bgr(0, 0, 255);
    const HALF_BLUE: ColorBgra = ColorBgra::from_bgra(255, 0, 0, 128);

    fn sample(surface: &SurfaceBgra) -> ColorBgra {
        surface[(2, 2)]
    }

    #[test]
    fn new_document_has_white_background() {
        let document = Document::new(5, 4);
        assert_eq!(document.size(), (5, 4));
        assert_eq!(document.bounds(), RectInt::new(0, 0, 5, 4));
        assert_eq!(document.layers().len(), 1);
        assert_eq!(document.layers()[0].name(), "Background");
        assert!(document.layers()[0].visible());
        assert_eq!(document.layers()[0].opacity(), 255);
        assert_eq!(document.layers()[0].blend_mode(), BlendMode::Normal);
        assert_eq!(document.compose().pixels(), &[ColorBgra::WHITE; 20]);
    }

    #[test]
    fn compose_blends_layers_bottom_to_top() {
        let mut document = Document::new(5, 4);
        document.add_layer(Layer::new("Blue", 5, 4, HALF_BLUE));
        let composed = document.compose();
        // Белый фон, сверху синий с альфой 128: y = scale(255, 127) = 127, z = 0, x = 128.
        // B = (255·127 + 255·128) / 255 = 255; G = R = (255·127 + 0) / 255 = 127.
        assert_eq!(sample(&composed), ColorBgra::from_bgra(255, 127, 127, 255));
        for pixel in composed.pixels() {
            assert_eq!(*pixel, ColorBgra::from_bgra(255, 127, 127, 255));
        }
    }

    #[test]
    fn compose_respects_visibility_opacity_and_blend_mode() {
        let mut document = Document::new(2, 1);
        document.layers_mut()[0].set_visible(false);
        assert_eq!(
            document.compose().pixels(),
            &[ColorBgra::ZERO; 2],
            "нет видимых слоёв"
        );

        document.layers_mut()[0].set_visible(true);
        document.add_layer(Layer::new("Red", 2, 1, RED));
        document.layers_mut()[1].set_opacity(0);
        assert_eq!(
            document.compose().pixels(),
            &[ColorBgra::WHITE; 2],
            "слой с нулевой непрозрачностью пропускается"
        );

        document.layers_mut()[1].set_opacity(128);
        document.layers_mut()[1].set_blend_mode(BlendMode::Multiply);
        // Красный с непрозрачностью 128 в режиме Multiply на белом: альфа результата 255,
        // y = 127, z = 0, x = 128; F = Multiply(255, канал) = канал.
        // B = G = (255·127 + 0·128) / 255 = 127; R = (255·127 + 255·128) / 255 = 255.
        assert_eq!(
            document.compose().pixels(),
            &[ColorBgra::from_bgra(127, 127, 255, 255); 2]
        );

        document.layers_mut()[1].set_opacity(255);
        assert_eq!(
            document.compose().pixels(),
            &[RED; 2],
            "непрозрачный слой заменяет нижний"
        );
    }

    #[test]
    fn compose_matches_single_pixel_blend() {
        let mut document = Document::new(3, 3);
        document.layers_mut()[0].set_opacity(200);
        document.add_layer(Layer::new("Top", 3, 3, HALF_BLUE));
        document.layers_mut()[1].set_blend_mode(BlendMode::Overlay);
        document.layers_mut()[1].set_opacity(77);
        let composed = document.compose();
        let expected = BlendOp::with_opacity(BlendMode::Overlay, 77).apply(
            BlendOp::with_opacity(BlendMode::Normal, 200).apply(ColorBgra::ZERO, ColorBgra::WHITE),
            HALF_BLUE,
        );
        assert_eq!(sample(&composed), expected);
    }

    #[test]
    fn compose_into_overlays_without_clearing() {
        let mut document = Document::new(2, 1);
        document.layers_mut()[0].set_visible(false);
        document.add_layer(Layer::new("Red", 2, 1, RED));
        let mut dst = SurfaceBgra::filled(2, 1, ColorBgra::from_bgra(0, 255, 0, 255));
        document.compose_into(RectInt::new(0, 0, 1, 1), &mut dst, false);
        assert_eq!(dst.pixels(), &[RED, ColorBgra::from_bgra(0, 255, 0, 255)]);
    }

    #[test]
    fn layer_order_is_bottom_to_top() {
        let mut document = Document::new(1, 1);
        document.add_layer(Layer::new("Top", 1, 1, RED));
        assert_eq!(document.compose()[(0, 0)], RED);
        assert!(document.move_layer(1, 0));
        assert_eq!(document.layers()[0].name(), "Top");
        assert_eq!(
            document.compose()[(0, 0)],
            ColorBgra::WHITE,
            "белый слой теперь верхний"
        );
        assert!(!document.move_layer(0, 5));
        assert_eq!(
            document
                .remove_layer(1)
                .map(|layer| layer.name().to_owned()),
            Some("Background".to_owned())
        );
        assert!(document.remove_layer(1).is_none());
        assert_eq!(document.layer(0).map(Layer::name), Some("Top"));
        assert!(document.layer(1).is_none());
        assert_eq!(document.layer_mut(0).map(|layer| layer.name()), Some("Top"));
    }

    #[test]
    fn merge_layer_down_composites_onto_the_layer_below() {
        let mut document = Document::new(2, 1);
        document.layers_mut()[0].surface_mut()[(1, 0)] = ColorBgra::ZERO;
        document.add_layer(Layer::new("Middle", 2, 1, HALF_BLUE));
        document.add_layer(Layer::new("Top", 2, 1, RED));
        document.layers_mut()[2].set_visible(false);

        assert!(
            !document.merge_layer_down(0),
            "нижний слой сливать не с чем"
        );
        assert!(!document.merge_layer_down(5));
        assert_eq!(document.layers().len(), 3);
        assert!(document.merge_layer_down(2));

        // Видимость слоя при слиянии не учитывается.
        assert_eq!(document.layers().len(), 2);
        assert_eq!(document.layers()[1].name(), "Middle");
        assert_eq!(document.layers()[1].surface().pixels(), &[RED, RED]);
        assert_eq!(
            document.layers()[0].surface()[(1, 0)],
            ColorBgra::ZERO,
            "нижний слой не затронут"
        );

        assert!(document.merge_layer_down(1));
        assert_eq!(document.layers().len(), 1);
        assert_eq!(document.layers()[0].surface().pixels(), &[RED; 2]);
    }

    #[test]
    fn flattened_document_is_a_single_background_layer() {
        let mut document = Document::new(2, 1);
        document.add_layer(Layer::new("Blue", 2, 1, HALF_BLUE));
        let flattened = document.flattened();
        assert_eq!(flattened.size(), (2, 1));
        assert_eq!(flattened.layers().len(), 1);
        assert_eq!(flattened.layers()[0].name(), "Background");
        assert_eq!(
            flattened.layers()[0].surface().pixels(),
            document.compose().pixels()
        );
        assert_eq!(document.layers().len(), 2, "исходный документ не меняется");
    }

    #[test]
    fn layer_properties_are_editable() {
        let mut layer = Layer::from_surface("L", SurfaceBgra::new(2, 2));
        assert_eq!((layer.width(), layer.height()), (2, 2));
        layer.set_name("Renamed");
        layer.set_visible(false);
        layer.set_opacity(7);
        layer.set_blend_mode(BlendMode::Screen);
        assert_eq!(layer.name(), "Renamed");
        assert!(!layer.visible());
        assert_eq!(layer.opacity(), 7);
        assert_eq!(layer.blend_mode(), BlendMode::Screen);
        layer.surface_mut()[(0, 0)] = RED;
        assert_eq!(layer.surface()[(0, 0)], RED);
        assert_eq!(
            format!("{layer:?}"),
            "Layer { name: \"Renamed\", visible: false, opacity: 7, blend_mode: Screen, size: (2, 2) }"
        );
    }
}
