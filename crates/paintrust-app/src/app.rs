//! Состояние приложения и интерфейс: меню, панели инструментов, слоёв и истории,
//! холст и статусная строка.
//!
//! Раскладка повторяет paint.net: строка меню и панель инструментов сверху, панель
//! инструментов слева, панели History и Layers справа, статусная строка снизу.
//! Иконки и тексты — собственные: графика и строки интерфейса paint.net
//! распространяются на условиях, запрещающих производные произведения.

use std::path::PathBuf;

use eframe::egui;
use egui::{
    Color32, MouseWheelUnit, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2, pos2,
};
use paintrust_core::{BlendMode, ColorBgra, Document, History, Layer, Memento, SurfaceBgra};
use paintrust_formats::ImageFormat;

use crate::canvas::{self, CanvasView};
use crate::tools::{self, Tool, ToolOptions};

/// Цвет рабочей области вокруг изображения.
const WORKSPACE_BACKGROUND: Color32 = Color32::from_gray(72);
/// Поля между изображением и краями холста при вписывании.
const CANVAS_MARGIN: f32 = 20.0;
/// Сколько действий хранится в истории.
const HISTORY_CAPACITY: usize = 256;
/// Размер нового изображения по умолчанию.
const DEFAULT_IMAGE_SIZE: (u32, u32) = (800, 600);
/// Наибольший размер стороны нового изображения.
const MAX_IMAGE_SIZE: u32 = 32767;
/// Имя, под которым файл предлагает себя по умолчанию.
const DEFAULT_FILE_NAME: &str = "Untitled.png";

/// Режимы наложения слоя в том порядке, в каком их перечисляет paint.net.
const BLEND_MODES: [(BlendMode, &str); 14] = [
    (BlendMode::Normal, "Normal"),
    (BlendMode::Multiply, "Multiply"),
    (BlendMode::Additive, "Additive"),
    (BlendMode::ColorBurn, "Color Burn"),
    (BlendMode::ColorDodge, "Color Dodge"),
    (BlendMode::Reflect, "Reflect"),
    (BlendMode::Glow, "Glow"),
    (BlendMode::Overlay, "Overlay"),
    (BlendMode::Difference, "Difference"),
    (BlendMode::Negation, "Negation"),
    (BlendMode::Lighten, "Lighten"),
    (BlendMode::Darken, "Darken"),
    (BlendMode::Screen, "Screen"),
    (BlendMode::Xor, "Xor"),
];

/// Название режима наложения в списке paint.net.
fn blend_mode_name(mode: BlendMode) -> &'static str {
    BLEND_MODES
        .iter()
        .find(|(candidate, _)| *candidate == mode)
        .map_or("Normal", |(_, name)| *name)
}

fn to_core_color(color: Color32) -> ColorBgra {
    ColorBgra::from_bgra(color.b(), color.g(), color.r(), color.a())
}

/// Форматы, которые открывает и сохраняет приложение.
fn file_formats() -> impl Iterator<Item = ImageFormat> {
    ImageFormat::ALL
        .into_iter()
        .filter(|format| *format != ImageFormat::Pdn)
}

/// Диалог открытия или сохранения файла со всеми поддерживаемыми форматами.
fn file_dialog(title: &str) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    for format in file_formats() {
        dialog = dialog.add_filter(format.name(), &[format.extension()]);
    }
    dialog.add_filter("All files", &["*"])
}

/// Открытый документ со своим видом, историей и текстурой на экране.
struct DocumentTab {
    document: Document,
    history: History,
    view: CanvasView,
    path: Option<PathBuf>,
    active_layer: usize,
    texture: Option<TextureHandle>,
    /// Сэмплируется ли текстура без интерполяции (для масштаба от 100%).
    nearest: bool,
    /// Пиксели изменились после последней загрузки текстуры.
    texture_dirty: bool,
    /// Пиксели активного слоя с наложенной фигурой, пока тянется рамка.
    preview: Option<SurfaceBgra>,
    /// Изображение ещё нужно вписать в холст: размер холста станет известен в первом кадре.
    needs_fit: bool,
}

impl DocumentTab {
    fn new(document: Document, initial_action: &str, path: Option<PathBuf>) -> DocumentTab {
        DocumentTab {
            document,
            history: History::new(initial_action, HISTORY_CAPACITY),
            view: CanvasView::default(),
            path,
            active_layer: 0,
            texture: None,
            nearest: true,
            texture_dirty: true,
            preview: None,
            needs_fit: true,
        }
    }

    fn active_layer(&self) -> &Layer {
        &self.document.layers()[self.active_layer]
    }

    fn active_layer_mut(&mut self) -> &mut Layer {
        &mut self.document.layers_mut()[self.active_layer]
    }

    /// Изображение документа с учётом предварительного просмотра фигуры.
    fn composed(&mut self) -> SurfaceBgra {
        let layer = self.active_layer;
        match &mut self.preview {
            Some(preview) => {
                std::mem::swap(self.document.layers_mut()[layer].surface_mut(), preview);
                let composed = self.document.compose();
                std::mem::swap(self.document.layers_mut()[layer].surface_mut(), preview);
                composed
            }
            None => self.document.compose(),
        }
    }

    /// Следит, чтобы активный слой существовал.
    fn clamp_active_layer(&mut self) {
        if self.document.layer(self.active_layer).is_none() {
            self.active_layer = 0;
        }
    }
}

/// Что рисует текущий мазок.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrawKind {
    Pencil,
    Eraser,
    Rectangle,
    Ellipse,
}

impl DrawKind {
    /// Название инструмента — под ним мазок попадает в историю.
    fn name(self) -> &'static str {
        match self {
            DrawKind::Pencil => Tool::Pencil.name(),
            DrawKind::Eraser => Tool::Eraser.name(),
            DrawKind::Rectangle => Tool::Rectangle.name(),
            DrawKind::Ellipse => Tool::Ellipse.name(),
        }
    }

    /// Растягивается ли фигура с просмотром (иначе мазок оставляет след сразу).
    const fn is_shape(self) -> bool {
        matches!(self, DrawKind::Rectangle | DrawKind::Ellipse)
    }
}

/// Что рисует инструмент.
fn draw_kind(tool: Tool) -> Option<DrawKind> {
    match tool {
        Tool::Pencil => Some(DrawKind::Pencil),
        Tool::Eraser => Some(DrawKind::Eraser),
        Tool::Rectangle => Some(DrawKind::Rectangle),
        Tool::Ellipse => Some(DrawKind::Ellipse),
        _ => None,
    }
}

/// Мазок инструмента: от `start` до `last` в координатах изображения.
struct ToolStroke {
    kind: DrawKind,
    start: Vec2,
    last: Vec2,
}

/// Фон нового изображения.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Background {
    White,
    Transparent,
}

/// Открытый диалог.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Dialog {
    NewImage {
        width: u32,
        height: u32,
        background: Background,
    },
    About,
}

/// Команда из меню или с клавиатуры.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Undo,
    Redo,
    NewImage,
    Open,
    Save,
    SaveAs,
    Flatten,
    MergeLayerDown,
    ZoomIn,
    ZoomOut,
    ZoomToWindow,
    ActualSize,
}

/// Действие в панели слоёв.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LayerAction {
    Select(usize),
    SetVisible(usize, bool),
    Add,
    Delete,
    Duplicate,
    MergeDown,
    Move(isize),
}

/// Приложение PaintRUST.
pub struct PaintApp {
    tab: Option<DocumentTab>,
    tool: Tool,
    options: ToolOptions,
    primary: Color32,
    secondary: Color32,
    stroke: Option<ToolStroke>,
    /// Точка нажатия для инструментов, действующих по щелчку.
    press: Option<Vec2>,
    dialog: Option<Dialog>,
    /// Прямоугольник холста в экранных координатах за последний кадр.
    canvas_rect: Rect,
    /// Позиция указателя в координатах холста, когда он над холстом.
    pointer: Option<Pos2>,
    cursor: Option<(i32, i32)>,
    /// В поле ввода находится курсор: клавиши не являются командами.
    text_focus: bool,
    status: String,
}

impl PaintApp {
    /// Создаёт приложение с новым документом.
    pub fn new(cc: &eframe::CreationContext<'_>) -> PaintApp {
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        PaintApp::empty()
    }

    /// Приложение без документа: он создаётся в первом кадре, когда известен размер холста.
    fn empty() -> PaintApp {
        PaintApp {
            tab: None,
            tool: Tool::Pencil,
            options: ToolOptions::default(),
            primary: Color32::BLACK,
            secondary: Color32::WHITE,
            stroke: None,
            press: None,
            dialog: None,
            canvas_rect: Rect::from_min_size(Pos2::ZERO, Vec2::ZERO),
            pointer: None,
            cursor: None,
            text_focus: false,
            status: String::new(),
        }
    }

    fn reset_document(&mut self, document: Document, initial_action: &str, path: Option<PathBuf>) {
        self.tab = Some(DocumentTab::new(document, initial_action, path));
        self.stroke = None;
        self.press = None;
    }

    fn new_image(&mut self, width: u32, height: u32, background: Background) {
        let width = width.clamp(1, MAX_IMAGE_SIZE) as i32;
        let height = height.clamp(1, MAX_IMAGE_SIZE) as i32;
        let mut document = Document::new(width, height);
        if background == Background::Transparent {
            document.layers_mut()[0]
                .surface_mut()
                .clear(ColorBgra::ZERO);
        }
        self.reset_document(document, "New Image", None);
    }

    fn open_file(&mut self) {
        let Some(path) = file_dialog("Open").pick_file() else {
            return;
        };
        match paintrust_formats::open(&path) {
            Ok(document) => self.reset_document(document, "Open Image", Some(path)),
            Err(error) => self.status = format!("Open failed: {error}"),
        }
    }

    fn save_file(&mut self, save_as: bool) {
        let Some(tab) = &self.tab else {
            return;
        };
        let path = if save_as || tab.path.is_none() {
            let Some(path) = file_dialog("Save As")
                .set_file_name(DEFAULT_FILE_NAME)
                .save_file()
            else {
                return;
            };
            // Без известного расширения файл сохраняется в PNG.
            if ImageFormat::from_path(&path).is_none() {
                path.with_extension(ImageFormat::Png.extension())
            } else {
                path
            }
        } else {
            tab.path.clone().unwrap_or_default()
        };
        self.write_file(path);
    }

    fn write_file(&mut self, path: PathBuf) {
        let Some(format) = ImageFormat::from_path(&path) else {
            self.status = format!("Unknown file format: {}", path.display());
            return;
        };
        let Some(tab) = &mut self.tab else {
            return;
        };
        let composed = tab.composed();
        match paintrust_formats::save_flat(&composed, &path, format) {
            Ok(()) => {
                self.status = String::new();
                if let Some(tab) = &mut self.tab {
                    tab.path = Some(path);
                }
            }
            Err(error) => self.status = format!("Save failed: {error}"),
        }
    }
}

fn handle_keys(ctx: &egui::Context, text_focus: bool) -> Vec<Command> {
    let mut commands = Vec::new();
    if text_focus {
        return commands;
    }
    ctx.input(|input| {
        for event in &input.events {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            let command = modifiers.ctrl || modifiers.mac_cmd;
            match key {
                egui::Key::Z if command => commands.push(if modifiers.shift {
                    Command::Redo
                } else {
                    Command::Undo
                }),
                egui::Key::Y if command => commands.push(Command::Redo),
                egui::Key::N if command => commands.push(Command::NewImage),
                egui::Key::O if command => commands.push(Command::Open),
                egui::Key::S if command && !modifiers.shift => commands.push(Command::Save),
                egui::Key::S if command => commands.push(Command::SaveAs),
                egui::Key::Plus | egui::Key::Equals if !command => commands.push(Command::ZoomIn),
                egui::Key::Minus if !command => commands.push(Command::ZoomOut),
                egui::Key::M if command => commands.push(Command::MergeLayerDown),
                _ => {}
            }
        }
    });
    commands
}

impl eframe::App for PaintApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.tab.is_none() {
            let (width, height) = DEFAULT_IMAGE_SIZE;
            self.new_image(width, height, Background::White);
        }
        self.sync_textures(&ctx);

        for command in handle_keys(&ctx, self.text_focus) {
            self.run_command(command);
        }
        self.show_dialogs(&ctx);

        egui::Panel::top("menu-bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.ui_menu(ui));
        });
        egui::Panel::top("tool-bar")
            .resizable(false)
            .show(ui, |ui| self.ui_toolbar(ui));
        egui::Panel::bottom("status-bar")
            .resizable(false)
            .show(ui, |ui| self.ui_status(ui));
        egui::Panel::left("tools")
            .resizable(false)
            .exact_size(168.0)
            .show(ui, |ui| self.ui_tool_list(ui));
        egui::Panel::right("panels")
            .default_size(264.0)
            .min_size(200.0)
            .max_size(480.0)
            .show(ui, |ui| self.ui_right_panels(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(WORKSPACE_BACKGROUND))
            .show(ui, |ui| self.ui_canvas(ui));

        // Только что открытый документ вписывается в холст, когда известен его размер.
        let area = self.canvas_rect.size() - Vec2::splat(2.0 * CANVAS_MARGIN);
        if area.x > 0.0
            && area.y > 0.0
            && let Some(tab) = &mut self.tab
            && tab.needs_fit
        {
            tab.view.fit_to(tab.document.size(), area);
            tab.needs_fit = false;
            ctx.request_repaint();
        }

        if self.tab.as_ref().is_some_and(|tab| tab.texture_dirty) {
            ctx.request_repaint();
        }
    }
}

impl PaintApp {
    fn run_command(&mut self, command: Command) {
        match command {
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::NewImage => {
                let (width, height) = self.tab.as_ref().map_or(DEFAULT_IMAGE_SIZE, |tab| {
                    let (width, height) = tab.document.size();
                    (width as u32, height as u32)
                });
                self.dialog = Some(Dialog::NewImage {
                    width,
                    height,
                    background: Background::White,
                });
            }
            Command::Open => self.open_file(),
            Command::Save => self.save_file(false),
            Command::SaveAs => self.save_file(true),
            Command::Flatten => self.flatten(),
            Command::MergeLayerDown => {
                let merge = self.tab.as_ref().is_some_and(|tab| tab.active_layer > 0);
                if merge {
                    self.apply_layer_action(LayerAction::MergeDown);
                }
            }
            Command::ZoomIn | Command::ZoomOut | Command::ZoomToWindow | Command::ActualSize => {
                self.zoom(command);
            }
        }
    }

    fn show_dialogs(&mut self, ctx: &egui::Context) {
        let mut new_image: Option<(u32, u32, Background)> = None;
        let mut dismissed = false;
        match &mut self.dialog {
            Some(Dialog::NewImage {
                width,
                height,
                background,
            }) => {
                egui::Window::new("New Image")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Width:");
                            ui.add(
                                egui::DragValue::new(width)
                                    .range(1..=MAX_IMAGE_SIZE)
                                    .suffix(" pixels"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Height:");
                            ui.add(
                                egui::DragValue::new(height)
                                    .range(1..=MAX_IMAGE_SIZE)
                                    .suffix(" pixels"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Background:");
                            let mut white = *background == Background::White;
                            let mut transparent = !white;
                            if ui.checkbox(&mut white, "White").changed() {
                                *background = Background::White;
                            }
                            if ui.checkbox(&mut transparent, "Transparent").changed() {
                                *background = Background::Transparent;
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                new_image = Some((*width, *height, *background));
                            }
                            if ui.button("Cancel").clicked() {
                                dismissed = true;
                            }
                        });
                    });
            }
            Some(Dialog::About) => {
                egui::Window::new("About PaintRUST")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.label("PaintRUST 0.0.1");
                        ui.label("A paint.net clone written in Rust.");
                        ui.label("Core algorithms are ported from paint.net 3.36.7 (MIT License).");
                        if ui.button("OK").clicked() {
                            dismissed = true;
                        }
                    });
            }
            None => {}
        }
        if new_image.is_some() || dismissed {
            self.dialog = None;
        }
        if let Some((width, height, background)) = new_image {
            self.new_image(width, height, background);
        }
    }

    fn undo(&mut self) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        if tab.history.undo(&mut tab.document) {
            tab.clamp_active_layer();
            tab.texture_dirty = true;
        }
    }

    fn redo(&mut self) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        if tab.history.redo(&mut tab.document) {
            tab.clamp_active_layer();
            tab.texture_dirty = true;
        }
    }

    fn flatten(&mut self) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        let flattened = tab.document.flattened();
        tab.history
            .push(Memento::document("Flatten", &tab.document));
        tab.document = flattened;
        tab.active_layer = 0;
        tab.texture_dirty = true;
    }

    fn zoom(&mut self, command: Command) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        match command {
            Command::ZoomIn => tab.view.zoom_step_to(1, self.canvas_rect.center()),
            Command::ZoomOut => tab.view.zoom_step_to(-1, self.canvas_rect.center()),
            Command::ZoomToWindow => tab.view.fit_to(
                tab.document.size(),
                self.canvas_rect.size() - Vec2::splat(2.0 * CANVAS_MARGIN),
            ),
            Command::ActualSize => tab.view.zoom_at(1.0, self.canvas_rect.center()),
            _ => {}
        }
    }

    fn zoom_to_step(&mut self, step: usize) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        if let Some(zoom) = canvas::ZOOM_STEPS.get(step) {
            tab.view.zoom_at(*zoom, self.canvas_rect.center());
        }
    }

    /// Загружает изменившиеся пиксели документа в текстуру.
    fn sync_textures(&mut self, ctx: &egui::Context) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        let nearest = tab.view.zoom >= 1.0;
        if !tab.texture_dirty && tab.texture.is_some() && nearest == tab.nearest {
            return;
        }
        let composed = tab.composed();
        let mut rgba = Vec::with_capacity(composed.len() * 4);
        for pixel in composed.pixels() {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [composed.width() as usize, composed.height() as usize],
            &rgba,
        );
        let options = if nearest {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        match &mut tab.texture {
            Some(texture) => texture.set(image, options),
            None => tab.texture = Some(ctx.load_texture("document", image, options)),
        }
        tab.nearest = nearest;
        tab.texture_dirty = false;
    }

    fn ui_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("File", |ui| {
            if ui.button("New...").clicked() {
                ui.close();
                self.run_command(Command::NewImage);
            }
            if ui.button("Open...").clicked() {
                ui.close();
                self.open_file();
            }
            if ui.button("Save...").clicked() {
                ui.close();
                self.save_file(false);
            }
            if ui.button("Save As...").clicked() {
                ui.close();
                self.save_file(true);
            }
            ui.separator();
            if ui.button("Exit").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.menu_button("Edit", |ui| {
            let undo = ui.add_enabled(self.can_undo(), egui::Button::new("Undo"));
            if undo.clicked() {
                ui.close();
                self.undo();
            }
            let redo = ui.add_enabled(self.can_redo(), egui::Button::new("Redo"));
            if redo.clicked() {
                ui.close();
                self.redo();
            }
        });
        ui.menu_button("View", |ui| {
            for command in [
                Command::ZoomIn,
                Command::ZoomOut,
                Command::ZoomToWindow,
                Command::ActualSize,
            ] {
                if ui.button(command.name()).clicked() {
                    ui.close();
                    self.run_command(command);
                }
            }
        });
        ui.menu_button("Image", |ui| {
            if ui.button("Flatten").clicked() {
                ui.close();
                self.run_command(Command::Flatten);
            }
        });
        ui.menu_button("Layers", |ui| {
            let count = self
                .tab
                .as_ref()
                .map_or(0, |tab| tab.document.layers().len());
            let active = self.tab.as_ref().map_or(0, |tab| tab.active_layer);
            let mut action = None;
            if ui.button("Add New Layer").clicked() {
                action = Some(LayerAction::Add);
            }
            if ui
                .add_enabled(count > 1, egui::Button::new("Delete Layer"))
                .clicked()
            {
                action = Some(LayerAction::Delete);
            }
            if ui.button("Duplicate Layer").clicked() {
                action = Some(LayerAction::Duplicate);
            }
            if ui
                .add_enabled(active > 0, egui::Button::new("Merge Layer Down"))
                .clicked()
            {
                action = Some(LayerAction::MergeDown);
            }
            if ui
                .add_enabled(active + 1 < count, egui::Button::new("Move Layer Up"))
                .clicked()
            {
                action = Some(LayerAction::Move(1));
            }
            if ui
                .add_enabled(active > 0, egui::Button::new("Move Layer Down"))
                .clicked()
            {
                action = Some(LayerAction::Move(-1));
            }
            if action.is_some() {
                ui.close();
            }
            if let Some(action) = action {
                self.apply_layer_action(action);
            }
        });
        ui.menu_button("Help", |ui| {
            if ui.button("About PaintRUST...").clicked() {
                ui.close();
                self.dialog = Some(Dialog::About);
            }
        });
    }

    fn can_undo(&self) -> bool {
        self.tab
            .as_ref()
            .is_some_and(|tab| !tab.history.is_initial())
    }

    fn can_redo(&self) -> bool {
        self.tab
            .as_ref()
            .is_some_and(|tab| tab.history.redo_count() > 0)
    }

    fn ui_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("New").clicked() {
                self.run_command(Command::NewImage);
            }
            if ui.button("Open").clicked() {
                self.open_file();
            }
            if ui.button("Save").clicked() {
                self.save_file(false);
            }
            ui.separator();
            if ui
                .add_enabled(self.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(self.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                self.redo();
            }
            ui.separator();
            match self.tool {
                Tool::Pencil | Tool::Eraser => {
                    ui.label("Brush size");
                    ui.add(
                        egui::Slider::new(&mut self.options.brush_size, 1.0..=200.0)
                            .clamping(egui::SliderClamping::Always),
                    );
                }
                Tool::PaintBucket => {
                    ui.label("Tolerance");
                    ui.add(
                        egui::Slider::new(&mut self.options.tolerance, 0.0..=100.0)
                            .clamping(egui::SliderClamping::Always)
                            .integer(),
                    );
                }
                Tool::Rectangle | Tool::Ellipse => {
                    ui.checkbox(&mut self.options.fill_shapes, "Fill shapes");
                }
                _ => {}
            }
        });
    }

    fn ui_tool_list(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        for tool in Tool::ALL {
            let selected = self.tool == tool;
            let clicked = ui
                .add_enabled_ui(tool.implemented(), |ui| {
                    ui.add_sized(
                        [width, 24.0],
                        egui::Button::new(tool.name()).selected(selected),
                    )
                    .clicked()
                })
                .inner;
            if clicked {
                self.tool = tool;
            }
        }
    }

    fn ui_right_panels(&mut self, ui: &mut egui::Ui) {
        self.ui_history(ui);
        ui.separator();
        self.ui_layers(ui);
    }

    fn ui_history(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("History").strong());
        let Some(tab) = &mut self.tab else {
            return;
        };
        egui::ScrollArea::vertical()
            .max_height(140.0)
            .auto_shrink(false)
            .show(ui, |ui| {
                let total = tab.history.undo_count();
                let mut jump_to: Option<usize> = None;
                for (position, name) in tab.history.entries().enumerate() {
                    if ui.selectable_label(position == 0, name).clicked() {
                        jump_to = Some(position);
                    }
                }
                if let Some(position) = jump_to {
                    for _ in 0..total - position {
                        tab.history.undo(&mut tab.document);
                    }
                    tab.clamp_active_layer();
                    tab.texture_dirty = true;
                }
            });
    }

    fn ui_layers(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Layers").strong());
        let Some(tab) = &mut self.tab else {
            return;
        };

        // Список слоёв сверху вниз: верхний слой первым.
        let count = tab.document.layers().len();
        let mut actions = Vec::new();
        for index in (0..count).rev() {
            let layer = &tab.document.layers()[index];
            let mut visible = layer.visible();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut visible, "").changed() {
                    actions.push(LayerAction::SetVisible(index, visible));
                }
                if ui
                    .selectable_label(index == tab.active_layer, layer.name())
                    .clicked()
                {
                    actions.push(LayerAction::Select(index));
                }
            });
        }

        // Свойства активного слоя.
        let index = tab.active_layer;
        let mut mode = tab.document.layers()[index].blend_mode();
        let mut opacity = tab.document.layers()[index].opacity();
        let mut name = tab.document.layers()[index].name().to_owned();
        let mut record = false;

        ui.horizontal(|ui| {
            ui.label("Blend mode");
            egui::ComboBox::from_id_salt("layer-blend-mode")
                .selected_text(blend_mode_name(mode))
                .show_ui(ui, |ui| {
                    for (candidate, label) in BLEND_MODES {
                        ui.selectable_value(&mut mode, candidate, label);
                    }
                });
        });
        let response = ui.add(
            egui::Slider::new(&mut opacity, 0..=255)
                .clamping(egui::SliderClamping::Always)
                .text("Opacity"),
        );
        if response.drag_started() {
            record = true;
        }
        let opacity_changed = response.changed();
        if opacity_changed && !response.dragged() {
            record = true;
        }
        let response = ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0));
        self.text_focus = response.has_focus();
        let rename = response.lost_focus() && name != tab.document.layers()[index].name();
        record = record || rename || mode != tab.document.layers()[index].blend_mode();

        if record {
            tab.history.push(Memento::layer_properties(
                "Layer Properties",
                index,
                &tab.document.layers()[index],
            ));
        }
        if opacity_changed {
            tab.document.layers_mut()[index].set_opacity(opacity);
            tab.texture_dirty = true;
        }
        if rename {
            tab.document.layers_mut()[index].set_name(name);
        }
        tab.document.layers_mut()[index].set_blend_mode(mode);
        tab.texture_dirty = true;

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Add New Layer").clicked() {
                actions.push(LayerAction::Add);
            }
            if ui
                .add_enabled(count > 1, egui::Button::new("Delete Layer"))
                .clicked()
            {
                actions.push(LayerAction::Delete);
            }
            if ui.button("Duplicate Layer").clicked() {
                actions.push(LayerAction::Duplicate);
            }
            if ui
                .add_enabled(index > 0, egui::Button::new("Merge Down"))
                .clicked()
            {
                actions.push(LayerAction::MergeDown);
            }
        });
        ui.horizontal(|ui| {
            let up = ui.add_enabled(index + 1 < count, egui::Button::new("Move Up"));
            if up.clicked() {
                actions.push(LayerAction::Move(1));
            }
            let down = ui.add_enabled(index > 0, egui::Button::new("Move Down"));
            if down.clicked() {
                actions.push(LayerAction::Move(-1));
            }
        });

        for action in actions {
            self.apply_layer_action(action);
        }
    }

    fn apply_layer_action(&mut self, action: LayerAction) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        let index = tab.active_layer;
        let count = tab.document.layers().len();
        match action {
            LayerAction::Select(target) => tab.active_layer = target,
            LayerAction::SetVisible(index, visible) => {
                tab.history.push(Memento::layer_properties(
                    "Layer Properties",
                    index,
                    &tab.document.layers()[index],
                ));
                tab.document.layers_mut()[index].set_visible(visible);
                tab.texture_dirty = true;
            }
            LayerAction::Add => {
                let name = format!("Layer {}", count);
                let (width, height) = tab.document.size();
                tab.document
                    .add_layer(Layer::from_surface(name, SurfaceBgra::new(width, height)));
                tab.history.push(Memento::layer_absent("New Layer", count));
                tab.active_layer = count;
                tab.texture_dirty = true;
            }
            LayerAction::Delete => {
                if count > 1 {
                    if let Some(layer) = tab.document.remove_layer(index) {
                        tab.history
                            .push(Memento::layer_present("Delete Layer", index, layer));
                    }
                    tab.clamp_active_layer();
                    tab.texture_dirty = true;
                }
            }
            LayerAction::Duplicate => {
                let copy = tab.document.layers()[index].clone();
                tab.document.insert_layer(index + 1, copy);
                tab.history
                    .push(Memento::layer_absent("Duplicate Layer", index + 1));
                tab.active_layer = index + 1;
                tab.texture_dirty = true;
            }
            LayerAction::MergeDown => {
                if index > 0 {
                    tab.history
                        .push(Memento::document("Merge Layer Down", &tab.document));
                    tab.document.merge_layer_down(index);
                    tab.active_layer = index - 1;
                    tab.texture_dirty = true;
                }
            }
            LayerAction::Move(offset) => {
                let target = offset + isize::try_from(index).unwrap_or(isize::MAX);
                let Ok(target) = usize::try_from(target) else {
                    return;
                };
                if target < count && tab.document.move_layer(index, target) {
                    tab.history
                        .push(Memento::layer_moved("Move Layer", index, target));
                    tab.active_layer = target;
                    tab.texture_dirty = true;
                }
            }
        }
    }

    fn ui_status(&mut self, ui: &mut egui::Ui) {
        let (zoom_step, zoom_percent, size, cursor) =
            self.tab.as_ref().map_or((0, 100, (0, 0), None), |tab| {
                (
                    tab.view.zoom_step(),
                    tab.view.zoom_percent(),
                    tab.document.size(),
                    self.cursor,
                )
            });
        let mut step = zoom_step;
        ui.horizontal(|ui| {
            ui.label(self.tool.name());
            if !self.status.is_empty() {
                ui.label(egui::RichText::new(self.status.as_str()).weak());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("Image size: {} x {} pixels", size.0, size.1));
                if let Some((x, y)) = cursor {
                    ui.label(format!("Cursor: ({x}, {y})"));
                }
                ui.label(format!("Zoom: {zoom_percent}%"));
                ui.add(
                    egui::Slider::new(&mut step, 0..=canvas::ZOOM_STEPS.len() - 1)
                        .show_value(false),
                );
                // Основной цвет внутри квадрата второго цвета, как в палитре paint.net.
                ui.separator();
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, self.secondary);
                painter.rect_filled(rect.shrink(3.0), 0.0, self.primary);
            });
        });
        if step != zoom_step {
            self.zoom_to_step(step);
        }
    }

    fn ui_canvas(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::drag());
        self.canvas_rect = response.rect;
        let origin = response.rect.min;
        self.handle_canvas_input(&response, origin);

        let Some(tab) = &self.tab else {
            return;
        };
        let image_rect = tab
            .view
            .image_rect(tab.document.size())
            .translate(origin.to_vec2());
        canvas::paint_checkerboard(&painter, image_rect, response.rect);
        if let Some(texture) = &tab.texture {
            painter.image(
                texture.id(),
                image_rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        painter.rect_stroke(
            image_rect,
            0.0,
            Stroke::new(1.0, Color32::BLACK),
            StrokeKind::Outside,
        );

        // Контур кисти под указателем.
        if let Some(pointer) = self.pointer
            && matches!(draw_kind(self.tool), Some(kind) if !kind.is_shape())
        {
            let center = origin + pointer.to_vec2();
            let radius = self.brush_radius() * tab.view.zoom;
            painter.circle_stroke(center, radius, Stroke::new(3.0, Color32::BLACK));
            painter.circle_stroke(center, radius, Stroke::new(1.0, Color32::WHITE));
        }
    }

    /// Колесо мыши, панорамирование и мазки инструментов на холсте.
    fn handle_canvas_input(&mut self, response: &egui::Response, origin: Pos2) {
        let ctx = response.ctx.clone();
        // Смещение колеса, зажат ли Ctrl, зажат ли Shift, единица измерения.
        let wheel: Vec<(f32, bool, bool, MouseWheelUnit)> = ctx.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| {
                    let egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                        ..
                    } = event
                    else {
                        return None;
                    };
                    let zoom = modifiers.ctrl || modifiers.mac_cmd;
                    Some((delta.y, zoom, modifiers.shift, *unit))
                })
                .collect()
        });
        let anchor = response
            .hover_pos()
            .map(|position| position - origin.to_vec2());
        let pointer = anchor.map(|anchor| {
            self.tab
                .as_ref()
                .map_or(Vec2::ZERO, |tab| tab.view.screen_to_image(anchor))
        });
        self.pointer = if response.hovered() { anchor } else { None };
        self.cursor = pointer.and_then(|point| {
            let (width, height) = self.tab.as_ref().map(|tab| tab.document.size())?;
            let (x, y) = (point.x.floor(), point.y.floor());
            let inside = x >= 0.0 && y >= 0.0 && x < width as f32 && y < height as f32;
            inside.then_some((x as i32, y as i32))
        });
        if response.hovered() {
            for (delta_y, zoom, shift, unit) in wheel {
                self.scroll_or_zoom(delta_y, zoom, shift, unit, anchor);
            }
        }

        // Панорамирование: инструмент Pan, пробел с перетаскиванием или средняя кнопка.
        let space_held = ctx.input(|input| input.keys_down.contains(&egui::Key::Space));
        let panning = self.tool == Tool::Pan || space_held;
        let drag = (panning && response.dragged_by(PointerButton::Primary))
            || response.dragged_by(PointerButton::Middle);
        if drag && let Some(tab) = &mut self.tab {
            tab.view.pan += response.drag_delta();
        }
        if panning {
            if response.drag_stopped_by(PointerButton::Primary) {
                self.end_stroke();
            }
            return;
        }

        // Нажатия берутся из событий кадра, а не из флагов перетаскивания: иначе
        // нажатие и отпускание в одном кадре теряются. Позиция берётся на момент нажатия.
        let view = self.tab.as_ref().map(|tab| tab.view);
        let image_position = |position: Pos2| -> Option<Vec2> {
            let view = view?;
            Some(view.screen_to_image(position - origin.to_vec2()))
        };
        let mut pressed_at: Option<Vec2> = None;
        let mut secondary_pressed = false;
        let mut released = false;
        if response.hovered() {
            ctx.input(|input| {
                for event in &input.events {
                    if let egui::Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        ..
                    } = event
                    {
                        match (*button, *pressed) {
                            (PointerButton::Primary, true) => pressed_at = image_position(*pos),
                            (PointerButton::Secondary, true) => secondary_pressed = true,
                            (PointerButton::Primary, false) => released = true,
                            _ => {}
                        }
                    }
                }
            });
        }
        let hovered_position = response.hover_pos().and_then(image_position);

        match self.tool {
            Tool::Pencil | Tool::Eraser | Tool::Rectangle | Tool::Ellipse => {
                if self.stroke.is_none()
                    && let Some(position) = pressed_at
                    && let Some(kind) = draw_kind(self.tool)
                {
                    self.begin_stroke(kind, position);
                }
                if response.dragged_by(PointerButton::Primary)
                    && let Some(position) = hovered_position
                {
                    self.continue_stroke(position);
                }
                if released {
                    self.end_stroke();
                }
            }
            Tool::PaintBucket => {
                if let Some(position) = pressed_at {
                    self.press = Some(position);
                }
                if released && let Some(start) = self.press.take() {
                    self.fill_at(start);
                }
            }
            Tool::ColorPicker => {
                if let Some(position) = pressed_at {
                    self.pick_color(position, true);
                }
                if secondary_pressed && let Some(position) = hovered_position {
                    self.pick_color(position, false);
                }
            }
            _ => {}
        }
    }

    /// Колесо мыши: с Ctrl — масштаб, иначе прокрутка (с Shift — по горизонтали).
    fn scroll_or_zoom(
        &mut self,
        delta_y: f32,
        zoom: bool,
        shift: bool,
        unit: MouseWheelUnit,
        anchor: Option<Pos2>,
    ) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        // Смещение в строках: у Windows шаг колеса — 120 «точек», то есть три строки.
        let lines = match unit {
            MouseWheelUnit::Line => delta_y,
            MouseWheelUnit::Point => delta_y / 40.0,
            MouseWheelUnit::Page => delta_y * 40.0,
        };
        if zoom {
            if let Some(anchor) = anchor {
                tab.view.zoom_step_to(lines.round() as i32, anchor);
            }
        } else {
            let scroll = lines * 60.0;
            tab.view.pan += if shift {
                Vec2::new(scroll, 0.0)
            } else {
                Vec2::new(0.0, scroll)
            };
        }
    }

    /// Радиус мазка в пикселях изображения.
    fn brush_radius(&self) -> f32 {
        self.options.brush_size / 2.0
    }

    fn begin_stroke(&mut self, kind: DrawKind, position: Vec2) {
        let Some(tab) = &mut self.tab else {
            return;
        };
        if !kind.is_shape() {
            let layer = tab.active_layer;
            tab.history.push(Memento::pixels(
                kind.name(),
                layer,
                tab.document.layers()[layer].surface(),
            ));
        }
        self.stroke = Some(ToolStroke {
            kind,
            start: position,
            last: position,
        });
        if kind.is_shape() {
            tab.preview = Some(tab.active_layer().surface().clone());
            self.update_preview();
        } else {
            self.stamp_at(position);
        }
    }

    fn continue_stroke(&mut self, position: Vec2) {
        let Some(stroke) = self.stroke.as_mut() else {
            return;
        };
        let (kind, last) = (stroke.kind, stroke.last);
        stroke.last = position;
        if kind.is_shape() {
            self.update_preview();
        } else {
            let radius = self.brush_radius();
            let Some(surface) = self
                .tab
                .as_mut()
                .map(|tab| tab.active_layer_mut().surface_mut())
            else {
                return;
            };
            for point in tools::stroke_points(last, position, radius) {
                match kind {
                    DrawKind::Eraser => tools::erase(surface, point, radius),
                    _ => tools::stamp(surface, point, radius, to_core_color(self.primary)),
                }
            }
            self.mark_dirty();
        }
    }

    fn end_stroke(&mut self) {
        let Some(stroke) = self.stroke.take() else {
            return;
        };
        if !stroke.kind.is_shape() {
            return;
        }
        // Фигура, которую не потянули, ничего не рисует и в историю не попадает.
        if (stroke.start - stroke.last).length() < 1.0 {
            if let Some(tab) = &mut self.tab {
                tab.preview = None;
            }
            return;
        }
        let Some(tab) = &mut self.tab else {
            return;
        };
        let layer = tab.active_layer;
        tab.history.push(Memento::pixels(
            stroke.kind.name(),
            layer,
            tab.document.layers()[layer].surface(),
        ));
        let Some(tab) = &mut self.tab else {
            return;
        };
        if let Some(preview) = tab.preview.take() {
            *tab.active_layer_mut().surface_mut() = preview;
        }
        tab.texture_dirty = true;
    }

    /// Ставит отпечаток кисти в точке `position` и обновляет текстуру.
    fn stamp_at(&mut self, position: Vec2) {
        let radius = self.brush_radius();
        let color = to_core_color(self.primary);
        let Some(surface) = self
            .tab
            .as_mut()
            .map(|tab| tab.active_layer_mut().surface_mut())
        else {
            return;
        };
        tools::stamp(surface, position, radius, color);
        self.mark_dirty();
    }

    fn mark_dirty(&mut self) {
        if let Some(tab) = &mut self.tab {
            tab.texture_dirty = true;
        }
    }

    /// Обновляет пиксели предварительного просмотра фигуры.
    fn update_preview(&mut self) {
        let (Some(stroke), Some(tab)) = (self.stroke.as_ref(), self.tab.as_mut()) else {
            return;
        };
        let Some(preview) = &mut tab.preview else {
            return;
        };
        let base = tab.document.layers()[tab.active_layer].surface();
        preview.pixels_mut().clone_from_slice(base.pixels());
        let bounds = Rect::from_two_pos(
            pos2(stroke.start.x, stroke.start.y),
            pos2(stroke.last.x, stroke.last.y),
        );
        tools::fill_shape(
            preview,
            bounds,
            stroke.kind == DrawKind::Ellipse,
            to_core_color(self.primary),
            self.options.fill_shapes,
        );
        tab.texture_dirty = true;
    }

    fn fill_at(&mut self, position: Vec2) {
        let (x, y) = (position.x.floor() as i32, position.y.floor() as i32);
        let Some((width, height)) = self.tab.as_ref().map(|tab| tab.document.size()) else {
            return;
        };
        if x < 0 || y < 0 || x >= width || y >= height {
            return;
        }
        let Some(tab) = &mut self.tab else {
            return;
        };
        let layer = tab.active_layer;
        tab.history.push(Memento::pixels(
            Tool::PaintBucket.name(),
            layer,
            tab.document.layers()[layer].surface(),
        ));
        let Some(surface) = self
            .tab
            .as_mut()
            .map(|tab| tab.active_layer_mut().surface_mut())
        else {
            return;
        };
        tools::flood_fill(
            surface,
            (x, y),
            to_core_color(self.primary),
            self.options.tolerance,
        );
        self.mark_dirty();
    }

    /// Берёт цвет изображения в точке: основной при левой кнопке, второй при правой.
    fn pick_color(&mut self, position: Vec2, primary: bool) {
        let (x, y) = (position.x.floor() as i32, position.y.floor() as i32);
        let Some(tab) = &mut self.tab else {
            return;
        };
        // Пипетка видит то, что на холсте, в том числе предварительный просмотр.
        let composed = tab.composed();
        let Some(pixel) = composed.get(x, y) else {
            return;
        };
        // Альфа опускается: рисование пока не работает с прозрачностью цвета.
        let color = Color32::from_rgb(pixel.r, pixel.g, pixel.b);
        if primary {
            self.primary = color;
        } else {
            self.secondary = color;
        }
    }
}

impl Command {
    /// Название команды для меню.
    const fn name(self) -> &'static str {
        match self {
            Command::Undo => "Undo",
            Command::Redo => "Redo",
            Command::NewImage => "New...",
            Command::Open => "Open...",
            Command::Save => "Save...",
            Command::SaveAs => "Save As...",
            Command::Flatten => "Flatten",
            Command::MergeLayerDown => "Merge Layer Down",
            Command::ZoomIn => "Zoom In",
            Command::ZoomOut => "Zoom Out",
            Command::ZoomToWindow => "Zoom to Window",
            Command::ActualSize => "Actual Size",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_modes_follow_the_paint_net_list() {
        assert_eq!(blend_mode_name(BlendMode::Overlay), "Overlay");
        assert_eq!(blend_mode_name(BlendMode::ColorBurn), "Color Burn");
        let mut modes: Vec<BlendMode> = BLEND_MODES.iter().map(|(mode, _)| *mode).collect();
        modes.sort_by_key(|mode| format!("{mode:?}"));
        modes.dedup();
        assert_eq!(modes.len(), BLEND_MODES.len(), "режимы не повторяются");
        assert_eq!(BLEND_MODES.len(), BlendMode::ALL.len());
        for (mode, _) in BLEND_MODES {
            assert_eq!(
                mode.name(),
                blend_mode_name(mode).replace(' ', ""),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn drawing_tools_map_to_kinds() {
        assert_eq!(draw_kind(Tool::Pencil), Some(DrawKind::Pencil));
        assert_eq!(draw_kind(Tool::Eraser), Some(DrawKind::Eraser));
        assert!(draw_kind(Tool::Rectangle).is_some_and(DrawKind::is_shape));
        assert!(draw_kind(Tool::Ellipse).is_some_and(DrawKind::is_shape));
        assert_eq!(draw_kind(Tool::PaintBucket), None);
        assert_eq!(draw_kind(Tool::Pan), None);
        assert_eq!(DrawKind::Eraser.name(), "Eraser");
    }

    #[test]
    fn color_conversion_keeps_channels() {
        // egui хранит цвет с premultiplied альфой, поэтому канал проверяется на непрозрачном.
        let color = Color32::from_rgba_unmultiplied(10, 20, 30, 255);
        let core = to_core_color(color);
        assert_eq!((core.r, core.g, core.b, core.a), (10, 20, 30, 255));
    }

    #[test]
    fn brush_radius_is_half_the_size() {
        let app = PaintApp::empty();
        assert_eq!(app.brush_radius(), 1.0, "карандаш шириной 2 пикселя");
        assert_eq!(app.primary, Color32::BLACK);
        assert_eq!(app.secondary, Color32::WHITE);
    }

    #[test]
    fn file_dialog_lists_every_format_but_pdn() {
        let formats: Vec<ImageFormat> = file_formats().collect();
        assert_eq!(formats.len(), ImageFormat::ALL.len() - 1);
        assert!(!formats.contains(&ImageFormat::Pdn));
        assert_eq!(Command::ZoomToWindow.name(), "Zoom to Window");
    }
}
