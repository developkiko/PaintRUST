//! История действий: отмены и повтора изменений пикселей слоёв.
//!
//! Прототип — `PaintDotNet.HistoryStack` из paint.net 3.36.7 (`HistoryStack.cs`):
//! список записей от исходного состояния документа к последнему действию. Запись
//! хранит имя действия и снимок пикселей слоя до этого действия. Отмена возвращает
//! снимок в документ, новое действие в середине истории отбрасывает будущее.

use crate::surface::SurfaceBgra;

/// Снимок пикселей одного слоя до действия.
pub struct Memento {
    /// Имя действия, каким его показывает список истории (например, «Pencil»).
    pub name: String,
    /// Индекс слоя, которого касается действие.
    pub layer: usize,
    /// Пиксели слоя до действия.
    pub surface: SurfaceBgra,
}

impl std::fmt::Debug for Memento {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Memento")
            .field("name", &self.name)
            .field("layer", &self.layer)
            .field("size", &self.surface.size())
            .finish()
    }
}

/// Изменение, которое нужно применить к документу: вернуть снимок в слой.
#[derive(Debug, Clone)]
pub struct Restore {
    /// Индекс слоя.
    pub layer: usize,
    /// Пиксели, которые слой имел до отменённого (или после повторённого) действия.
    pub surface: SurfaceBgra,
    /// Имя записи, на которой теперь стоит указатель истории.
    pub current: String,
}

/// История действий над документом.
pub struct History {
    /// Выполненные записи; последняя — текущее состояние.
    undo: Vec<Memento>,
    /// Отменённые записи.
    redo: Vec<Memento>,
    /// Наибольшее число записей до исходной, которое хранится.
    capacity: usize,
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("undo_count", &self.undo_count())
            .field("redo_count", &self.redo_count())
            .field("capacity", &self.capacity)
            .finish()
    }
}

impl History {
    /// История документа в исходном состоянии `initial` (например, «File: New»).
    ///
    /// # Panics
    ///
    /// Паникует при нулевой ёмкости.
    #[must_use]
    pub fn new(initial: Memento, capacity: usize) -> History {
        assert!(capacity > 0, "history capacity must be positive");
        History {
            undo: vec![initial],
            redo: Vec::new(),
            capacity,
        }
    }

    /// Запоминает состояние `surface` слоя `layer` перед действием `name` и делает
    /// это действие последним: ранее отменённые записи отбрасываются.
    ///
    /// Вызывается до изменения пикселей.
    pub fn push(&mut self, name: impl Into<String>, layer: usize, surface: &SurfaceBgra) {
        self.redo.clear();
        self.undo.push(Memento {
            name: name.into(),
            layer,
            surface: surface.clone(),
        });
        // Исходная запись остаётся всегда; вытесняются самые старые действия.
        let excess = self.undo.len().saturating_sub(1 + self.capacity);
        if excess > 0 {
            self.undo.drain(1..1 + excess);
        }
    }

    /// Имена записей от текущего состояния к исходному — так, как их показывает
    /// список истории paint.net (свежее сверху).
    pub fn entries(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().rev().map(|memento| memento.name.as_str())
    }

    /// Число действий, которые можно отменить.
    pub fn undo_count(&self) -> usize {
        self.undo.len() - 1
    }

    /// Число действий, которые можно повторить.
    pub fn redo_count(&self) -> usize {
        self.redo.len()
    }

    /// Документ в исходном состоянии: отменять нечего.
    pub fn is_initial(&self) -> bool {
        self.undo.len() == 1
    }

    /// Отменяет последнее действие: запоминает текущие пиксели `current` для повтора
    /// и сообщает, какими пикселями заменить слой.
    ///
    /// Возвращает `None`, если отменять нечего.
    pub fn undo(&mut self, current: &SurfaceBgra) -> Option<Restore> {
        if self.is_initial() {
            return None;
        }
        let undone = self.undo.pop()?;
        let restore = Restore {
            layer: undone.layer,
            surface: undone.surface.clone(),
            current: self.undo.last()?.name.clone(),
        };
        self.redo.push(Memento {
            name: undone.name,
            layer: undone.layer,
            surface: current.clone(),
        });
        Some(restore)
    }

    /// Повторяет последнее отменённое действие.
    ///
    /// Возвращает `None`, если повторять нечего.
    pub fn redo(&mut self, current: &SurfaceBgra) -> Option<Restore> {
        let redone = self.redo.pop()?;
        let restore = Restore {
            layer: redone.layer,
            surface: redone.surface.clone(),
            current: redone.name.clone(),
        };
        self.undo.push(Memento {
            name: redone.name,
            layer: redone.layer,
            surface: current.clone(),
        });
        Some(restore)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ColorBgra;

    fn surface(color: ColorBgra) -> SurfaceBgra {
        SurfaceBgra::filled(1, 1, color)
    }

    const WHITE: ColorBgra = ColorBgra::WHITE;
    const BLACK: ColorBgra = ColorBgra::BLACK;
    const RED: ColorBgra = ColorBgra::from_bgr(0, 0, 255);
    const BLUE: ColorBgra = ColorBgra::from_bgr(255, 0, 0);

    fn fresh() -> History {
        History::new(
            Memento {
                name: "File: New".to_owned(),
                layer: 0,
                surface: surface(WHITE),
            },
            8,
        )
    }

    #[test]
    fn undo_returns_previous_pixels_and_redo_reapplies() {
        let mut history = fresh();
        assert!(history.is_initial());
        assert!(history.undo(&surface(WHITE)).is_none());

        history.push("Pencil", 0, &surface(WHITE));
        assert_eq!(history.undo_count(), 1);
        assert!(!history.is_initial());
        history.push("Eraser", 0, &surface(RED));

        assert_eq!(
            history.entries().collect::<Vec<_>>(),
            ["Eraser", "Pencil", "File: New"]
        );

        // После «Pencil» пиксель был красным, после «Eraser» — синим.
        let restore = history.undo(&surface(BLUE)).unwrap();
        assert_eq!(restore.layer, 0);
        assert_eq!(restore.surface, surface(RED));
        assert_eq!(restore.current, "Pencil");
        assert_eq!(history.undo_count(), 1);
        assert_eq!(history.redo_count(), 1);

        let restore = history.undo(&surface(RED)).unwrap();
        assert_eq!(restore.surface, surface(WHITE));
        assert_eq!(restore.current, "File: New");
        assert!(history.is_initial());
        assert_eq!(history.redo_count(), 2);

        let restore = history.redo(&surface(WHITE)).unwrap();
        assert_eq!(restore.surface, surface(RED));
        assert_eq!(restore.current, "Pencil");
        let restore = history.redo(&surface(RED)).unwrap();
        assert_eq!(restore.surface, surface(BLUE));
        assert_eq!(restore.current, "Eraser");
        assert_eq!(history.redo_count(), 0);
        assert!(history.redo(&surface(BLUE)).is_none());
    }

    #[test]
    fn new_action_discards_redo_future() {
        let mut history = fresh();
        history.push("Pencil", 0, &surface(WHITE));
        history.undo(&surface(RED));
        assert_eq!(history.redo_count(), 1);
        history.push("Fill", 0, &surface(WHITE));
        assert_eq!(history.redo_count(), 0);
        assert_eq!(history.undo_count(), 1);
        assert!(history.redo(&surface(BLACK)).is_none());
    }

    #[test]
    fn history_keeps_layers_apart() {
        let mut history = fresh();
        history.push("New Layer", 0, &surface(WHITE));
        history.push("Pencil", 1, &surface(BLACK));
        let restore = history.undo(&surface(RED)).unwrap();
        assert_eq!(restore.layer, 1, "отменяется действие над вторым слоем");
        assert_eq!(restore.surface, surface(BLACK));
    }

    #[test]
    fn capacity_drops_oldest_entries() {
        let mut history = fresh();
        for step in 0..20 {
            history.push(format!("Step {step}"), 0, &surface(WHITE));
        }
        assert_eq!(
            history.undo_count(),
            8,
            "ёмкость — число действий сверх исходного"
        );
        assert_eq!(history.entries().last(), Some("File: New"));
        assert_eq!(history.entries().next(), Some("Step 19"));
    }

    #[test]
    fn debug_output() {
        let history = fresh();
        let _ = format!("{history:?}");
        let memento = Memento {
            name: "x".to_owned(),
            layer: 0,
            surface: surface(WHITE),
        };
        assert_eq!(
            format!("{memento:?}"),
            "Memento { name: \"x\", layer: 0, size: (1, 1) }"
        );
    }
}
