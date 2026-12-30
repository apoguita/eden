//! OURS: the windows of Python scripts (`crate::python`), over the game's own
//! interface.
//!
//! What they draw is kept with the egui context, so it outlives the map's view.
//! Input goes to them first, as in the DLL: the mouse is theirs over a window,
//! the keys while text is typed in one, and the game keeps the rest.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use eden_python::{Drawing, Input, Screen, Texture};
use egui::mutex::Mutex;
use egui::{Color32, ColorImage, Event, Mesh, PointerButton, Rect, Shape, TextureHandle};

/// How far one step of the wheel goes, in egui's points.
const WHEEL_STEP: f32 = 50.0;

/// What is on the screen.
#[derive(Clone, Default)]
struct Shown(Arc<Mutex<Layer>>);

#[derive(Default)]
struct Layer {
    /// Each texture with a copy of its pixels, for the next renderer.
    textures: BTreeMap<u32, (TextureHandle, ColorImage)>,
    /// Each mesh in pixels, with its clip.
    meshes: Vec<(Rect, Arc<Mesh>)>,
}

/// The layer of `ctx`, if a script ever drew.
fn shown(ctx: &egui::Context) -> Option<Shown> {
    ctx.data(|data| data.get_temp(egui::Id::NULL))
}

/// Draws the windows; to be called inside the egui pass.
pub(crate) fn paint(ctx: &egui::Context) {
    let Some(shown) = shown(ctx) else {
        return;
    };
    let meshes = shown.0.lock().meshes.clone();
    let layer = egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("eden_script_windows"),
    );
    let painter = ctx.layer_painter(layer);
    for (clip, mesh) in meshes {
        painter
            .with_clip_rect(clip)
            .add(Shape::Mesh(Arc::clone(&mesh)));
    }
}

/// Sends every texture whole again: the renderer that had them is gone.
pub(crate) fn resend(ctx: &egui::Context) {
    if let Some(shown) = shown(ctx) {
        for (handle, pixels) in shown.0.lock().textures.values_mut() {
            handle.set(pixels.clone(), egui::TextureOptions::LINEAR);
        }
    }
}

impl Layer {
    fn take_texture(&mut self, ctx: &egui::Context, new: &Texture) {
        let number = |n: u32| usize::try_from(n).unwrap_or(0);
        let [size, at, part] = [new.size, new.at, new.part].map(|pair| pair.map(number));
        if size.contains(&0) {
            self.textures.remove(&new.id);
            return;
        }
        // `Drawing` holds its pixels to the part's size.
        let pixels = ColorImage::from_rgba_unmultiplied(part, &new.pixels);
        if part == size {
            let handle = ctx.load_texture(
                format!("script {}", new.id),
                pixels.clone(),
                egui::TextureOptions::LINEAR,
            );
            self.textures.insert(new.id, (handle, pixels));
        } else if let Some((handle, whole)) = self.textures.get_mut(&new.id) {
            let old_rows = whole.pixels_mut().chunks_exact_mut(size[0]);
            let new_rows = pixels.pixels().chunks_exact(part[0].max(1));
            for (row, new) in old_rows.skip(at[1]).zip(new_rows) {
                if let Some(place) = at[0]
                    .checked_add(part[0])
                    .and_then(|end| row.get_mut(at[0]..end))
                {
                    place.copy_from_slice(new);
                }
            }
            handle.set_partial(at, pixels, egui::TextureOptions::LINEAR);
        }
    }

    #[allow(clippy::arithmetic_side_effects, reason = "screen points")]
    fn take(&mut self, ctx: &egui::Context, drawing: &Drawing) {
        let points = 1.0 / ctx.pixels_per_point();
        let place = |[x, y]: [f32; 2]| egui::pos2(x * points, y * points);
        // A texture that goes was last used the frame before this one.
        for texture in &drawing.textures {
            self.take_texture(ctx, texture);
        }
        self.meshes.clear();
        for mesh in &drawing.meshes {
            let Some((texture, _)) = self.textures.get(&mesh.texture) else {
                continue;
            };
            let [x0, y0, x1, y1] = mesh.clip;
            let vertices = mesh.vertices.iter().map(|vertex| {
                let [r, g, b, a] = vertex.colour;
                egui::epaint::Vertex {
                    pos: place(vertex.at),
                    uv: vertex.uv.into(),
                    color: Color32::from_rgba_unmultiplied(r, g, b, a),
                }
            });
            self.meshes.push((
                Rect::from_min_max(place([x0, y0]), place([x1, y1])),
                Arc::new(Mesh {
                    indices: mesh.indices.clone(),
                    vertices: vertices.collect(),
                    texture_id: texture.id(),
                }),
            ));
        }
    }
}

/// The input between the window and the script.
#[derive(Debug)]
pub(crate) struct WindowInput {
    /// Since the script's last frame.
    waiting: Vec<Input>,
    /// Whose press each button's is, while it is down: the windows' or not.
    pressed: BTreeMap<u8, bool>,
    /// The windows' places in pixels, and what they took last frame.
    areas: Vec<[f32; 4]>,
    takes_mouse: bool,
    takes_keys: bool,
    last: Instant,
}

impl Default for WindowInput {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
            pressed: BTreeMap::new(),
            areas: Vec::new(),
            takes_mouse: false,
            takes_keys: false,
            last: Instant::now(),
        }
    }
}

/// `ImGui`'s number for a button; it has no more than these.
const fn button_number(button: PointerButton) -> u8 {
    match button {
        PointerButton::Primary => 0,
        PointerButton::Secondary => 1,
        PointerButton::Middle => 2,
        PointerButton::Extra1 => 3,
        PointerButton::Extra2 => 4,
    }
}

impl WindowInput {
    /// Notes `input` for the script and takes from it what its windows use.
    /// `scale` is the pixels in a point.
    pub(crate) fn take(&mut self, input: &mut egui::RawInput, scale: f32) {
        input.events = std::mem::take(&mut input.events)
            .into_iter()
            .filter_map(|event| self.event(event, scale))
            .collect();
    }

    /// Whether the game has a button down: the pointer stays its own then.
    fn game_holds(&self) -> bool {
        self.pressed.values().any(|windows| !windows)
    }

    /// `at`: where in pixels, when known.
    fn mouse_is_theirs(&self, at: Option<[f32; 2]>) -> bool {
        let over = |[x, y]: [f32; 2]| {
            self.areas
                .iter()
                .any(|&[x0, y0, x1, y1]| (x0..x1).contains(&x) && (y0..y1).contains(&y))
        };
        self.pressed.values().any(|&windows| windows)
            || (!self.game_holds() && (self.takes_mouse || at.is_some_and(over)))
    }

    /// Notes one event; gives it back when it is the game's too.
    #[allow(clippy::arithmetic_side_effects, reason = "screen points")]
    fn event(&mut self, event: Event, scale: f32) -> Option<Event> {
        match &event {
            Event::PointerMoved(pos) => {
                let at = [pos.x * scale, pos.y * scale];
                self.waiting.push(Input::Pointer(at));
                // The game sees it leave, so that nothing under a window
                // lights up.
                return Some(if self.mouse_is_theirs(Some(at)) {
                    Event::PointerGone
                } else {
                    event
                });
            }
            Event::ModifiersChanged(held) => {
                self.waiting
                    .push(Input::Held([held.ctrl, held.shift, held.alt]));
            }
            Event::PointerGone => self.waiting.push(Input::PointerGone),
            Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                let number = button_number(*button);
                let at = [pos.x * scale, pos.y * scale];
                self.waiting.push(Input::Pointer(at));
                self.waiting.push(Input::Button(number, *pressed));
                // A release goes where its press went.
                let theirs = if *pressed {
                    let theirs = self.mouse_is_theirs(Some(at));
                    self.pressed.insert(number, theirs);
                    theirs
                } else {
                    self.pressed.remove(&number).unwrap_or(false)
                };
                return (!theirs).then_some(event);
            }
            Event::MouseWheel { unit, delta, .. } => {
                let step = match unit {
                    egui::MouseWheelUnit::Point => 1.0 / WHEEL_STEP,
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => 1.0,
                };
                self.waiting
                    .push(Input::Wheel([delta.x * step, delta.y * step]));
                return (!self.mouse_is_theirs(None)).then_some(event);
            }
            Event::Key { key, pressed, .. } => {
                self.waiting.push(Input::Key(format!("{key:?}"), *pressed));
                // A release is the game's as well: its press may have been.
                return (!self.takes_keys || !pressed).then_some(event);
            }
            Event::Text(text) => {
                self.waiting.push(Input::Text(text.clone()));
                return (!self.takes_keys).then_some(event);
            }
            // egui makes these of Ctrl+C, X and V; ImGui reads the keys and
            // the clipboard itself.
            Event::Copy | Event::Cut | Event::Paste(_) => {
                let key = match event {
                    Event::Copy => "C",
                    Event::Cut => "X",
                    _ => "V",
                };
                for down in [true, false] {
                    self.waiting.push(Input::Key(key.to_owned(), down));
                }
                return (!self.takes_keys).then_some(event);
            }
            Event::WindowFocused(focused) => {
                if !focused {
                    self.pressed.clear();
                }
                self.waiting.push(Input::Focus(*focused));
            }
            _ => {}
        }
        Some(event)
    }

    /// A key or text the game's own keyboard route takes: the script sees it
    /// too, as `Py4GW` does.
    pub(crate) fn note_game_key(&mut self, event: &eden_platform::GameKeyboard) {
        match event {
            eden_platform::GameKeyboard::Key {
                key: Some(key),
                pressed,
                modifiers,
                ..
            } => {
                let held = [modifiers.ctrl, modifiers.shift, modifiers.alt];
                self.waiting.push(Input::Held(held));
                self.waiting.push(Input::Key(format!("{key:?}"), *pressed));
            }
            eden_platform::GameKeyboard::Text(text) => self.waiting.push(Input::Text(text.clone())),
            _ => {}
        }
    }

    /// Text is typed in a window: no key is the game's.
    pub(crate) const fn takes_keys(&self) -> bool {
        self.takes_keys
    }

    /// The pointer is a window's.
    pub(crate) const fn takes_mouse(&self) -> bool {
        self.takes_mouse
    }

    /// The window for the script's frame, `size` in pixels.
    pub(crate) fn screen(&mut self, size: eden_platform::SurfaceSize) -> Screen {
        let now = Instant::now();
        let seconds = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        #[allow(clippy::cast_precision_loss, reason = "window pixels")]
        let size = [size.width as f32, size.height as f32];
        Screen {
            size,
            seconds,
            input: std::mem::take(&mut self.waiting),
        }
    }

    /// Takes the frame's drawing.
    pub(crate) fn show(&mut self, ctx: &egui::Context, drawing: &Drawing) {
        self.areas.clone_from(&drawing.areas);
        self.takes_mouse = drawing.takes_mouse;
        self.takes_keys = drawing.takes_keys;
        let layer = match shown(ctx) {
            Some(layer) => layer,
            None if drawing.meshes.is_empty() && drawing.textures.is_empty() => return,
            None => {
                let new = Shown::default();
                ctx.data_mut(|data| data.insert_temp(egui::Id::NULL, new.clone()));
                new
            }
        };
        layer.0.lock().take(ctx, drawing);
    }
}

#[cfg(test)]
mod tests {
    use eden_python::{Drawing, Input, Mesh, Texture, Vertex};
    use egui::{Event, Modifiers, PointerButton, RawInput, pos2};

    use super::WindowInput;

    fn button(pressed: bool) -> Event {
        Event::PointerButton {
            pos: pos2(5.0, 6.0),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// What the game gets of `events`.
    fn left(input: &mut WindowInput, events: Vec<Event>) -> Vec<Event> {
        let mut raw = RawInput {
            events,
            ..RawInput::default()
        };
        input.take(&mut raw, 2.0);
        raw.events
    }

    #[test]
    fn without_a_window_the_game_gets_everything() {
        let mut input = WindowInput::default();
        let events = vec![
            Event::PointerMoved(pos2(5.0, 6.0)),
            button(true),
            button(false),
            Event::Text("a".to_owned()),
        ];
        assert_eq!(left(&mut input, events.clone()), events);
        // The script sees it as well, in pixels.
        assert_eq!(input.waiting[0], Input::Pointer([10.0, 12.0]));
        assert_eq!(input.waiting.len(), 6);
    }

    #[test]
    fn a_press_on_a_window_is_the_windows_until_its_release() {
        let mut input = WindowInput {
            takes_mouse: true,
            ..WindowInput::default()
        };
        assert_eq!(left(&mut input, vec![button(true)]), []);
        input.takes_mouse = false;
        let moved = Event::PointerMoved(pos2(1.0, 1.0));
        assert_eq!(left(&mut input, vec![moved]), [Event::PointerGone]);
        assert_eq!(left(&mut input, vec![button(false)]), []);
    }

    #[test]
    fn a_press_is_judged_by_its_own_place() {
        let mut input = WindowInput {
            areas: vec![[8.0, 8.0, 20.0, 20.0]],
            ..WindowInput::default()
        };
        // At 10, 12 in pixels.
        assert_eq!(left(&mut input, vec![button(true), button(false)]), []);
        input.areas = vec![[0.0, 0.0, 10.0, 20.0]];
        assert_eq!(left(&mut input, vec![button(true)]).len(), 1);
    }

    #[test]
    fn a_drag_of_the_game_stays_the_games_over_a_window() {
        let mut input = WindowInput::default();
        assert_eq!(left(&mut input, vec![button(true)]).len(), 1);
        input.takes_mouse = true;
        let events = vec![Event::PointerMoved(pos2(1.0, 1.0)), button(false)];
        assert_eq!(left(&mut input, events.clone()), events);
    }

    #[test]
    fn keys_are_the_windows_only_while_text_is_typed() {
        let mut input = WindowInput {
            takes_keys: true,
            ..WindowInput::default()
        };
        let text = || vec![Event::Text("a".to_owned()), Event::Copy];
        assert_eq!(left(&mut input, text()), []);
        input.takes_keys = false;
        assert_eq!(left(&mut input, text()), text());
    }

    #[test]
    fn a_drawing_is_painted_and_sent_again() {
        let ctx = egui::Context::default();
        let mut input = WindowInput::default();
        let texture = |at, part, pixels| Texture {
            id: 4,
            size: [2, 1],
            at,
            part,
            pixels,
        };
        let corner = Vertex {
            at: [1.0, 1.0],
            uv: [0.0, 0.0],
            colour: [255; 4],
        };
        let mut drawing = Drawing {
            textures: vec![
                texture([0, 0], [2, 1], vec![255; 8]),
                texture([1, 0], [1, 1], vec![0, 0, 0, 255]),
            ],
            meshes: vec![Mesh {
                clip: [0.0, 0.0, 9.0, 9.0],
                texture: 4,
                vertices: vec![corner],
                indices: vec![0, 0, 0],
            }],
            ..Drawing::default()
        };
        input.show(&ctx, &drawing);
        let mut output = ctx.run_ui(RawInput::default(), |ui| super::paint(ui.ctx()));
        let id = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) => Some(mesh.texture_id),
                _ => None,
            })
            .expect("the mesh");
        output.textures_delta.clear();
        super::resend(&ctx);
        let mut output = ctx.run_ui(RawInput::default(), |ui| super::paint(ui.ctx()));
        let sent = std::mem::take(&mut output.textures_delta.set);
        output.textures_delta.clear();
        let whole = sent.get(&id).and_then(|sent| sent.first()).expect("resent");
        let egui::ImageData::Color(image) = &whole.image;
        assert_eq!(image.pixels(), [egui::Color32::WHITE, egui::Color32::BLACK]);
        // Gone with its last mesh.
        drawing.meshes.clear();
        drawing.textures = vec![Texture {
            id: 4,
            size: [0, 0],
            at: [0, 0],
            part: [0, 0],
            pixels: Vec::new(),
        }];
        input.show(&ctx, &drawing);
        let mut output = ctx.run_ui(RawInput::default(), |ui| super::paint(ui.ctx()));
        let freed = output.textures_delta.free.contains(&id);
        output.textures_delta.clear();
        assert!(freed);
    }
}
