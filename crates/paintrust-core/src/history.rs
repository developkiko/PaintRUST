//! История действий: отмена и повтор изменений документа.
//!
//! Прототип — `PaintDotNet.HistoryStack` из paint.net 3.36.7 (`HistoryStack.cs`):
//! линейный список записей от исходного состояния документа к последнему действию,
//! новое действие в середине истории отбрасывает будущее, а отмена и повтор
//! возвращают то, что изменило действие: пиксели слоя, состав слоёв, свойства слоя
//! или документ целиком.
//!
//! Отличие от оригинала: там запись хранит снимок пикселей и функцию, которую нужно
//! выполнить при отмене; здесь запись — снимок состояния, и отмена с повтором меняют
//! его местами с текущим состоянием документа.

use crate::blend::BlendMode;
use crate::document::{Document, Layer};
use crate::surface::SurfaceBgra;

/// Свойства слоя, которые меняются без изменения пикселей.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerProperties {
    /// Имя слоя.
    pub name: String,
    /// Участвует ли слой в композиции.
    pub visible: bool,
    /// Непрозрачность слоя: 255 — без изменения.
    pub opacity: u8,
    /// Режим наложения слоя на нижние.
    pub blend_mode: BlendMode,
}

impl LayerProperties {
    /// Свойства слоя `layer`.
    #[must_use]
    pub fn of(layer: &Layer) -> LayerProperties {
        LayerProperties {
            name: layer.name().to_owned(),
            visible: layer.visible(),
            opacity: layer.opacity(),
            blend_mode: layer.blend_mode(),
        }
    }

    /// Задаёт свойства слоя `layer`.
    pub fn apply_to(&self, layer: &mut Layer) {
        layer.set_name(self.name.clone());
        layer.set_visible(self.visible);
        layer.set_opacity(self.opacity);
        layer.set_blend_mode(self.blend_mode);
    }
}

/// Запись истории: имя действия и состояние, к которому возвращается документ при
/// отмене (после отмены — состояние, к которому возвращается повтор).
pub enum Memento {
    /// Пиксели слоя.
    Pixels {
        /// Имя действия.
        name: String,
        /// Индекс слоя.
        layer: usize,
        /// Пиксели слоя.
        surface: SurfaceBgra,
    },
    /// Слоя с индексом `index` нет в документе.
    LayerAbsent {
        /// Имя действия.
        name: String,
        /// Индекс, где слой появился (или где он снова появится).
        index: usize,
    },
    /// Слой `layer` стоит на позиции `index`.
    LayerPresent {
        /// Имя действия.
        name: String,
        /// Индекс слоя.
        index: usize,
        /// Сам слой.
        layer: Layer,
    },
    /// Свойства слоя с индексом `index`.
    LayerProperties {
        /// Имя действия.
        name: String,
        /// Индекс слоя.
        index: usize,
        /// Свойства слоя.
        properties: LayerProperties,
    },
    /// Слой стоит на позиции `index` (действие перенесло его на `target`).
    LayerMoved {
        /// Имя действия.
        name: String,
        /// Откуда слой перенесён.
        index: usize,
        /// Куда слой перенесён.
        target: usize,
    },
    /// Документ целиком.
    Document {
        /// Имя действия.
        name: String,
        /// Документ.
        document: Document,
    },
}

impl std::fmt::Debug for Memento {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Memento::Pixels {
                name,
                layer,
                surface,
            } => f
                .debug_struct("Pixels")
                .field("name", name)
                .field("layer", layer)
                .field("size", &surface.size())
                .finish(),
            Memento::LayerAbsent { name, index } => f
                .debug_struct("LayerAbsent")
                .field("name", name)
                .field("index", index)
                .finish(),
            Memento::LayerPresent { name, index, .. } => f
                .debug_struct("LayerPresent")
                .field("name", name)
                .field("index", index)
                .finish(),
            Memento::LayerProperties { name, index, .. } => f
                .debug_struct("LayerProperties")
                .field("name", name)
                .field("index", index)
                .finish(),
            Memento::LayerMoved {
                name,
                index,
                target,
            } => f
                .debug_struct("LayerMoved")
                .field("name", name)
                .field("index", index)
                .field("target", target)
                .finish(),
            Memento::Document { name, document } => f
                .debug_struct("Document")
                .field("name", name)
                .field("document", document)
                .finish(),
        }
    }
}

impl Memento {
    /// Пиксели слоя `layer` до действия (вызывается до их изменения).
    #[must_use]
    pub fn pixels(name: impl Into<String>, layer: usize, surface: &SurfaceBgra) -> Memento {
        Memento::Pixels {
            name: name.into(),
            layer,
            surface: surface.clone(),
        }
    }

    /// Слой с индексом `index` только что добавлен.
    #[must_use]
    pub fn layer_absent(name: impl Into<String>, index: usize) -> Memento {
        Memento::LayerAbsent {
            name: name.into(),
            index,
        }
    }

    /// Слой с индексом `index` только что удалён.
    #[must_use]
    pub fn layer_present(name: impl Into<String>, index: usize, layer: Layer) -> Memento {
        Memento::LayerPresent {
            name: name.into(),
            index,
            layer,
        }
    }

    /// Свойства слоя с индексом `index` до изменения.
    #[must_use]
    pub fn layer_properties(name: impl Into<String>, index: usize, layer: &Layer) -> Memento {
        Memento::LayerProperties {
            name: name.into(),
            index,
            properties: LayerProperties::of(layer),
        }
    }

    /// Слой с индексом `index` только что перенесён на позицию `target`.
    #[must_use]
    pub fn layer_moved(name: impl Into<String>, index: usize, target: usize) -> Memento {
        Memento::LayerMoved {
            name: name.into(),
            index,
            target,
        }
    }

    /// Документ только что заменён на другой.
    #[must_use]
    pub fn document(name: impl Into<String>, document: &Document) -> Memento {
        Memento::Document {
            name: name.into(),
            document: document.clone(),
        }
    }

    /// Имя действия.
    pub fn name(&self) -> &str {
        match self {
            Memento::Pixels { name, .. }
            | Memento::LayerAbsent { name, .. }
            | Memento::LayerPresent { name, .. }
            | Memento::LayerProperties { name, .. }
            | Memento::LayerMoved { name, .. }
            | Memento::Document { name, .. } => name,
        }
    }

    /// Применима ли запись к документу: индексы в диапазоне, размеры пикселей совпали.
    fn applies_to(&self, document: &Document) -> bool {
        let layers = document.layers().len();
        match self {
            Memento::Pixels { layer, surface, .. } => document
                .layer(*layer)
                .is_some_and(|target| target.surface().size() == surface.size()),
            Memento::LayerAbsent { index, .. } | Memento::LayerProperties { index, .. } => {
                *index < layers
            }
            Memento::LayerPresent { index, .. } => *index <= layers,
            Memento::LayerMoved { index, target, .. } => *index < layers && *target < layers,
            Memento::Document { .. } => true,
        }
    }

    /// Возвращает документ к записанному состоянию и даёт запись для противоположного
    /// направления (повтора после отмены и наоборот).
    ///
    /// Ожидает, что [`Memento::applies_to`] уже подтвердил применимость.
    fn restore(self, document: &mut Document) -> Memento {
        match self {
            Memento::Pixels {
                name,
                layer,
                mut surface,
            } => {
                std::mem::swap(document.layers_mut()[layer].surface_mut(), &mut surface);
                Memento::Pixels {
                    name,
                    layer,
                    surface,
                }
            }
            Memento::LayerAbsent { name, index } => {
                let layer = document
                    .remove_layer(index)
                    .expect("index checked by applies_to");
                Memento::LayerPresent { name, index, layer }
            }
            Memento::LayerPresent { name, index, layer } => {
                document.insert_layer(index, layer);
                Memento::LayerAbsent { name, index }
            }
            Memento::LayerProperties {
                name,
                index,
                properties,
            } => {
                let target = &mut document.layers_mut()[index];
                let previous = LayerProperties::of(target);
                properties.apply_to(target);
                Memento::LayerProperties {
                    name,
                    index,
                    properties: previous,
                }
            }
            Memento::LayerMoved {
                name,
                index,
                target,
            } => {
                let moved = document.move_layer(target, index);
                debug_assert!(moved, "indices checked by applies_to");
                Memento::LayerMoved {
                    name,
                    index,
                    target,
                }
            }
            Memento::Document {
                name,
                document: next,
            } => {
                let previous = std::mem::replace(document, next);
                Memento::Document {
                    name,
                    document: previous,
                }
            }
        }
    }
}

/// История действий над документом.
pub struct History {
    /// Имя исходного состояния (например, «File: New»).
    initial: String,
    /// Выполненные действия от исходного состояния к текущему.
    undo: Vec<Memento>,
    /// Отменённые действия от текущего состояния к будущему.
    redo: Vec<Memento>,
    /// Наибольшее число хранимых действий; исходное состояние не вытесняется.
    capacity: usize,
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("initial", &self.initial)
            .field("undo_count", &self.undo_count())
            .field("redo_count", &self.redo_count())
            .field("capacity", &self.capacity)
            .finish()
    }
}

impl History {
    /// История документа в исходном состоянии `initial` (например, «File: New»).
    /// В ней помещается `capacity` действий.
    #[must_use]
    pub fn new(initial: impl Into<String>, capacity: usize) -> History {
        History {
            initial: initial.into(),
            undo: Vec::new(),
            redo: Vec::new(),
            capacity,
        }
    }

    /// Записывает действие: `memento` — состояние до него. Отменённые действия
    /// отбрасываются.
    pub fn push(&mut self, memento: Memento) {
        self.redo.clear();
        self.undo.push(memento);
        // Самые старые действия вытесняются.
        let excess = self.undo.len().saturating_sub(self.capacity);
        if excess > 0 {
            self.undo.drain(..excess);
        }
    }

    /// Имена записей от текущего состояния к исходному — так, как их показывает
    /// список истории paint.net (свежее сверху).
    pub fn entries(&self) -> impl Iterator<Item = &str> {
        self.undo
            .iter()
            .rev()
            .map(Memento::name)
            .chain(std::iter::once(self.initial.as_str()))
    }

    /// Число действий, которые можно отменить.
    pub fn undo_count(&self) -> usize {
        self.undo.len()
    }

    /// Число действий, которые можно повторить.
    pub fn redo_count(&self) -> usize {
        self.redo.len()
    }

    /// Документ в исходном состоянии: отменять нечего.
    pub fn is_initial(&self) -> bool {
        self.undo.is_empty()
    }

    /// Отменяет последнее действие в документе.
    ///
    /// Возвращает `false`, если отменять нечего или запись не подходит к документу
    /// (история и документ рассогласованы) — тогда история остаётся прежней.
    pub fn undo(&mut self, document: &mut Document) -> bool {
        let Some(memento) = self.undo.pop() else {
            return false;
        };
        if !memento.applies_to(document) {
            self.undo.push(memento);
            return false;
        }
        let next = memento.restore(document);
        self.redo.push(next);
        true
    }

    /// Повторяет последнее отменённое действие в документе.
    ///
    /// Возвращает `false`, если повторять нечего или запись не подходит к документу.
    pub fn redo(&mut self, document: &mut Document) -> bool {
        let Some(memento) = self.redo.pop() else {
            return false;
        };
        if !memento.applies_to(document) {
            self.redo.push(memento);
            return false;
        }
        let next = memento.restore(document);
        self.undo.push(next);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ColorBgra;

    const WHITE: ColorBgra = ColorBgra::WHITE;
    const BLACK: ColorBgra = ColorBgra::BLACK;
    const RED: ColorBgra = ColorBgra::from_bgr(0, 0, 255);
    const BLUE: ColorBgra = ColorBgra::from_bgr(255, 0, 0);

    /// Белый «Background» и чёрный «Layer 1» поверх него.
    fn document() -> Document {
        let mut document = Document::new(1, 1);
        document.add_layer(Layer::new("Layer 1", 1, 1, BLACK));
        document
    }

    fn pixel(document: &Document, layer: usize) -> ColorBgra {
        document.layer(layer).unwrap().surface()[(0, 0)]
    }

    fn paint(document: &mut Document, history: &mut History, layer: usize, color: ColorBgra) {
        history.push(Memento::pixels(
            "Pencil",
            layer,
            document.layer(layer).unwrap().surface(),
        ));
        document.layer_mut(layer).unwrap().surface_mut()[(0, 0)] = color;
    }

    #[test]
    fn pixel_edits_undo_and_redo() {
        let mut document = document();
        let mut history = History::new("File: New", 8);
        assert!(history.is_initial());
        assert!(!history.undo(&mut document));

        paint(&mut document, &mut history, 1, RED);
        paint(&mut document, &mut history, 1, BLUE);
        assert_eq!(history.undo_count(), 2);
        assert_eq!(
            history.entries().collect::<Vec<_>>(),
            ["Pencil", "Pencil", "File: New"]
        );

        assert!(history.undo(&mut document));
        assert_eq!(
            pixel(&document, 1),
            RED,
            "после отмены — как перед последним мазком"
        );
        assert!(history.undo(&mut document));
        assert_eq!(pixel(&document, 1), BLACK);
        assert!(history.is_initial());
        assert_eq!(history.redo_count(), 2);
        assert_eq!(pixel(&document, 0), WHITE, "другой слой не затронут");

        assert!(history.redo(&mut document));
        assert_eq!(pixel(&document, 1), RED);
        assert!(history.redo(&mut document));
        assert_eq!(pixel(&document, 1), BLUE);
        assert!(!history.redo(&mut document));
        assert_eq!(history.undo_count(), 2);
    }

    #[test]
    fn layer_add_delete_and_properties_round_trip() {
        let mut document = document();
        let mut history = History::new("File: New", 8);

        document.add_layer(Layer::new("Layer 2", 1, 1, ColorBgra::ZERO));
        history.push(Memento::layer_absent("New Layer", 2));
        paint(&mut document, &mut history, 2, RED);

        history.push(Memento::layer_properties(
            "Layer Properties",
            2,
            document.layer(2).unwrap(),
        ));
        let layer = document.layer_mut(2).unwrap();
        layer.set_opacity(100);
        layer.set_blend_mode(BlendMode::Multiply);
        layer.set_visible(false);
        layer.set_name("Renamed");
        assert_eq!(document.layers().len(), 3);
        assert_eq!(history.undo_count(), 3);

        assert!(history.undo(&mut document));
        let layer = document.layer(2).unwrap();
        assert_eq!(layer.opacity(), 255);
        assert_eq!(layer.blend_mode(), BlendMode::Normal);
        assert!(layer.visible());
        assert_eq!(layer.name(), "Layer 2");
        assert!(history.undo(&mut document));
        assert_eq!(pixel(&document, 2), ColorBgra::ZERO);
        assert!(history.undo(&mut document));
        assert_eq!(document.layers().len(), 2);
        assert!(history.is_initial());

        assert!(history.redo(&mut document));
        assert_eq!(document.layers().len(), 3, "слой вернулся на своё место");
        assert_eq!(document.layer(2).unwrap().name(), "Layer 2");
        assert!(history.redo(&mut document));
        assert_eq!(pixel(&document, 2), RED, "мазки слоя сохранены");
        assert!(history.redo(&mut document));
        assert_eq!(document.layer(2).unwrap().opacity(), 100);

        let removed = document.remove_layer(2).unwrap();
        history.push(Memento::layer_present("Delete Layer", 2, removed));
        assert_eq!(document.layers().len(), 2);
        assert_eq!(document.layers()[1].name(), "Layer 1");

        assert!(history.undo(&mut document));
        assert_eq!(document.layers().len(), 3);
        let layer = document.layer(2).unwrap();
        assert_eq!(layer.name(), "Renamed");
        assert_eq!(layer.opacity(), 100);
        assert_eq!(layer.blend_mode(), BlendMode::Multiply);
        assert!(!layer.visible());
        assert_eq!(pixel(&document, 2), RED);

        assert!(history.redo(&mut document));
        assert_eq!(document.layers().len(), 2);
        assert_eq!(history.undo_count(), 4);
    }

    #[test]
    fn document_replacement_round_trip() {
        let mut document = document();
        let mut history = History::new("File: New", 8);
        paint(&mut document, &mut history, 1, RED);

        let mut flattened = Document::new(1, 1);
        flattened.layers_mut()[0].surface_mut()[(0, 0)] = RED;
        history.push(Memento::document("Flatten", &document));
        document = flattened;
        assert_eq!(document.layers().len(), 1);

        assert!(history.undo(&mut document));
        assert_eq!(document.layers().len(), 2);
        assert_eq!(pixel(&document, 1), RED);
        assert!(history.undo(&mut document));
        assert_eq!(pixel(&document, 1), BLACK);
        assert!(history.is_initial());

        assert!(history.redo(&mut document));
        assert!(history.redo(&mut document));
        assert_eq!(document.layers().len(), 1);
        assert_eq!(pixel(&document, 0), RED);
    }

    #[test]
    fn layer_move_round_trip() {
        let mut document = document();
        let mut history = History::new("File: New", 8);

        assert!(document.move_layer(1, 0));
        history.push(Memento::layer_moved("Move Layer", 1, 0));
        assert_eq!(document.layers()[0].name(), "Layer 1");

        assert!(history.undo(&mut document));
        assert_eq!(document.layers()[0].name(), "Background");
        assert!(history.redo(&mut document));
        assert_eq!(document.layers()[0].name(), "Layer 1");
    }

    #[test]
    fn new_action_discards_redo_future() {
        let mut document = document();
        let mut history = History::new("File: New", 8);
        paint(&mut document, &mut history, 1, RED);
        assert!(history.undo(&mut document));
        assert_eq!(history.redo_count(), 1);
        paint(&mut document, &mut history, 0, BLUE);
        assert_eq!(history.redo_count(), 0);
        assert!(!history.redo(&mut document));
        assert_eq!(pixel(&document, 0), BLUE);
        assert_eq!(pixel(&document, 1), BLACK);
    }

    #[test]
    fn capacity_drops_oldest_actions() {
        let mut document = document();
        let mut history = History::new("File: New", 3);
        for step in 0..20 {
            paint(
                &mut document,
                &mut history,
                1,
                ColorBgra::from_bgr(step, step, step),
            );
        }
        assert_eq!(history.undo_count(), 3);
        assert_eq!(history.entries().last(), Some("File: New"));
        assert_eq!(history.entries().count(), 4);
    }

    #[test]
    fn stale_memento_is_refused() {
        let mut document = document();
        let mut history = History::new("File: New", 8);
        paint(&mut document, &mut history, 1, RED);
        assert!(history.undo(&mut document));

        // Слой удалён в обход истории: повторить мазок нечем.
        let _removed = document.remove_layer(1);
        assert!(!history.redo(&mut document));
        assert_eq!(history.redo_count(), 1, "запись осталась в истории");
        assert_eq!(document.layers().len(), 1);

        history.push(Memento::pixels("Pencil", 0, &SurfaceBgra::new(2, 2)));
        assert!(!history.undo(&mut document), "размер пикселей не совпадает");
        assert_eq!(history.undo_count(), 1);
        history.push(Memento::layer_absent("New Layer", 7));
        assert!(!history.undo(&mut document));
        assert_eq!(history.undo_count(), 2);
    }

    #[test]
    fn debug_output() {
        let document = document();
        let mut history = History::new("File: New", 8);
        assert_eq!(
            format!("{history:?}"),
            "History { initial: \"File: New\", undo_count: 0, redo_count: 0, capacity: 8 }"
        );
        history.push(Memento::pixels(
            "Pencil",
            1,
            document.layer(1).unwrap().surface(),
        ));
        history.push(Memento::layer_absent("New Layer", 2));
        history.push(Memento::layer_present(
            "Delete Layer",
            2,
            Layer::new("L", 1, 1, WHITE),
        ));
        history.push(Memento::layer_properties(
            "Props",
            1,
            document.layer(1).unwrap(),
        ));
        history.push(Memento::layer_moved("Move", 1, 0));
        history.push(Memento::document("Flatten", &document));
        for memento in &history.undo {
            let _ = format!("{memento:?}");
        }
        let all = format!("{:?}", history.undo);
        assert!(all.contains("LayerMoved { name: \"Move\", index: 1, target: 0 }"));
        assert!(all.contains("Pixels { name: \"Pencil\", layer: 1, size: (1, 1) }"));
    }
}
