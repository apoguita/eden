//! What the caller sees: the window handle seam, the size, and the callbacks.
//!
//! Eden-original; no reference-project provenance.
//!
//! Nothing in this module names `vulkano` or `eden-render`, and nothing the
//! caller receives names `winit`. [`WindowTarget`] is the whole seam: it
//! implements `raw-window-handle`'s [`HasWindowHandle`] and
//! [`HasDisplayHandle`], which is exactly what
//! `vulkano::swapchain::Surface::from_window` consumes, so the two sides agree
//! on a type owned by neither.

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use std::sync::Arc;
use std::time::Duration;

/// How the window is opened.
///
/// Plain data, so a caller can build one in a test and so this crate never
/// reads a config file.
#[derive(Clone, Debug)]
pub struct WindowConfig {
    /// The window title.
    pub title: String,
    /// Requested width, in *logical* pixels — the window system scales it.
    pub width: u32,
    /// Requested height, in *logical* pixels.
    pub height: u32,
    /// Open without the OS title bar and border.
    ///
    /// The caller then draws its own minimise, maximise and close buttons
    /// and sends [`WindowCommand`]s; [`crate::frame_hit`] says where a press
    /// moves or resizes the window. Default `false`: a decorated window.
    pub borderless: bool,
    /// With [`Self::borderless`]: open covering the whole monitor the window
    /// lands on (windowed full screen), its normal rect kept for leaving it.
    /// Default `false`.
    pub cover_monitor: bool,
    /// Bring the window to the foreground when it opens (default `true`;
    /// GWToolbox's `focus_window_on_launch`,
    /// default on, may turn it off).
    pub focus_on_launch: bool,
    /// The last run's window ([`OsWindowState`], so Eden remembers its last
    /// window size): opened at its normal rect,
    /// maximised again if it was, when that rect lies on a present monitor
    /// ([`OsWindowState::fit`]); else at `width` × `height`.
    pub restore: Option<OsWindowState>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Eden".to_owned(),
            width: 1024,
            height: 768,
            borderless: false,
            cover_monitor: false,
            focus_on_launch: true,
            restore: None,
        }
    }
}

/// The OS window's last normal (not maximised) rect, physical pixels (its
/// outer position, its inner size), and whether it was maximised: what the
/// caller keeps between runs ([`SurfaceHandler::window_state`],
/// [`WindowConfig::restore`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OsWindowState {
    /// The outer top-left, physical pixels.
    pub position: [i32; 2],
    /// The inner size, physical pixels.
    pub size: [u32; 2],
    /// Maximised (or, borderless, covering its monitor).
    pub maximised: bool,
}

impl OsWindowState {
    /// The smallest side kept: a smaller saved size is not restored.
    pub const MIN_SIDE: u32 = 200;

    /// `x,y,width,height,maximised` (the last `0` or `1`).
    #[must_use]
    pub fn encode(&self) -> String {
        let [x, y] = self.position;
        let [w, h] = self.size;
        format!("{x},{y},{w},{h},{}", u8::from(self.maximised))
    }

    /// [`Self::encode`]'s text; `None` when malformed or a side is under
    /// [`Self::MIN_SIDE`].
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        let mut fields = text.trim().split(',').map(str::trim);
        let left = fields.next()?.parse().ok()?;
        let top = fields.next()?.parse().ok()?;
        let width: u32 = fields.next()?.parse().ok()?;
        let height: u32 = fields.next()?.parse().ok()?;
        let maximised = match fields.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        if fields.next().is_some() || width < Self::MIN_SIDE || height < Self::MIN_SIDE {
            return None;
        }
        Some(Self {
            position: [left, top],
            size: [width, height],
            maximised,
        })
    }

    /// This rect on the present `monitors` (each its top-left and size,
    /// physical pixels): `None` unless the monitor holding the window's
    /// top-left corner (a little inside it, where the caption is) exists;
    /// then the size is cut to that monitor and the rect moved inside it.
    #[must_use]
    pub fn fit(self, monitors: &[([i32; 2], [u32; 2])]) -> Option<Self> {
        /// How far inside the corner the caption is looked for.
        const CAPTION: i64 = 16;
        // One axis: the monitor span `(start, len)` holds `pos + CAPTION`.
        let covers = |start: i32, len: u32, pos: i32| {
            let (start, pos) = (i64::from(start), i64::from(pos));
            (start..start.saturating_add(i64::from(len))).contains(&pos.saturating_add(CAPTION))
        };
        let [left, top] = self.position;
        let &(at, size) = monitors.iter().find(|(at, size)| {
            let ([mx, my], [mw, mh]) = (*at, *size);
            covers(mx, mw, left) && covers(my, mh, top)
        })?;
        // One axis: the window's length cut to the monitor's and its start
        // moved inside it.
        let fit_axis = |pos: i32, len: u32, start: i32, room_len: u32| {
            let fitted = len.min(room_len);
            let room = i64::from(room_len.saturating_sub(fitted));
            let from = i64::from(pos).saturating_sub(i64::from(start));
            let kept = from.clamp(0, room).saturating_add(i64::from(start));
            (i32::try_from(kept).unwrap_or(start), fitted)
        };
        let ([mx, my], [mw, mh]) = (at, size);
        let [width, height] = self.size;
        let (new_left, new_width) = fit_axis(left, width, mx, mw);
        let (new_top, new_height) = fit_axis(top, height, my, mh);
        Some(Self {
            position: [new_left, new_top],
            size: [new_width, new_height],
            maximised: self.maximised,
        })
    }
}

/// An edge or corner of the window, for [`WindowCommand::DragResize`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeEdge {
    /// The top edge.
    North,
    /// The bottom edge.
    South,
    /// The right edge.
    East,
    /// The left edge.
    West,
    /// The top-right corner.
    NorthEast,
    /// The top-left corner.
    NorthWest,
    /// The bottom-right corner.
    SouthEast,
    /// The bottom-left corner.
    SouthWest,
}

/// Something a frame asks of the window itself ([`FrameOutput::window`]):
/// what a borderless window's own caption buttons and frame do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowCommand {
    /// Minimise (iconify) the window.
    Minimise,
    /// Maximise it, or restore it when it is maximised.
    ToggleMaximise,
    /// The in-app close button. Goes through [`SurfaceHandler::close_requested`]
    /// exactly as the OS close does, so its answer decides.
    Close,
    /// Move the window with the held mouse button (the OS drags it).
    DragMove,
    /// Resize the window from this edge with the held mouse button. Ignored
    /// while the window is maximised.
    DragResize(ResizeEdge),
    /// The window mode changed while the window is open, applied at once:
    /// `borderless` drops or gives back the OS frame
    /// (a maximised window stays maximised the way its new mode maximises: a
    /// borderless one covers its monitor); `cover_monitor` (windowed full
    /// screen, borderless implied) makes the window cover its whole monitor,
    /// and leaving it gives back the windowed rect.
    SetWindowMode {
        /// No OS frame.
        borderless: bool,
        /// Cover the whole monitor (the monitor's rect, not the work area).
        cover_monitor: bool,
    },
}

/// The size of the window's drawable area, in **physical** pixels.
///
/// Physical and not logical because this is the number a swapchain is built
/// from. This crate does not know what a swapchain is; it knows that the
/// consumer of a resize needs pixels rather than points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceSize {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

impl SurfaceSize {
    /// Whether either dimension is zero.
    ///
    /// **A minimised window on Windows reports 0 x 0.** Not an assumption:
    /// `ShowWindow(hwnd, SW_MINIMIZE)` on a live `eden-platform` window
    /// delivered `Resized(0, 0)` and `SW_RESTORE` delivered the original size
    /// back (`winit 0.30.13`, `x86_64-pc-windows-msvc`). The behaviour on X11 and
    /// on macOS is untested. A resize to that size is reported to the caller
    /// like any other rather than swallowed here. Swallowing it would be this crate deciding what a graphics API
    /// can do with a zero extent, which is precisely the knowledge kept
    /// on the other side of the seam. The caller asks this question.
    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// The window, exposed as the two `raw-window-handle` traits and nothing else.
///
/// The caller receives this inside an [`Arc`] so it can be handed to a
/// surface constructor that wants ownership. It is `Send + Sync` because
/// `winit::window::Window` is.
#[derive(Debug)]
pub struct WindowTarget {
    window: winit::window::Window,
}

impl WindowTarget {
    pub(crate) fn new(window: winit::window::Window) -> Self {
        Self { window }
    }

    pub(crate) fn winit(&self) -> &winit::window::Window {
        &self.window
    }

    /// OURS: the window's `HWND`, for scripts (`eden-python`).
    #[cfg(windows)]
    pub fn win32_handle(&self) -> Option<isize> {
        match self.window.window_handle().ok()?.as_raw() {
            raw_window_handle::RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        }
    }

    /// The drawable area, in physical pixels.
    pub fn size(&self) -> SurfaceSize {
        let size = self.window.inner_size();
        SurfaceSize {
            width: size.width,
            height: size.height,
        }
    }

    /// Asks the window system for one more frame.
    ///
    /// Safe to call from any thread; `winit::window::Window` is `Send + Sync`.
    /// This is how work finishing off the loop's thread — a portal response,
    /// a decoded texture — gets itself drawn.
    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// Sets the window's title (GWToolbox's character-name title,
    /// `SetWindowTextW`; `winit` 0.30.13 `Window::set_title` is that call on
    /// Windows).
    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    /// Flashes the taskbar button five times and leaves it lit until the
    /// window is brought forward; does nothing while it is the active window
    /// (GWToolbox's `GuiUtils::FlashWindow`). `winit` 0.30.13's own call asks
    /// for no count, and Windows then flashes without an end.
    pub fn request_attention(&self) {
        #[cfg(windows)]
        if let Ok(handle) = self.window.window_handle()
            && let raw_window_handle::RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            flash::taskbar(handle.hwnd.get());
        }
        #[cfg(not(windows))]
        self.window
            .request_user_attention(Some(winit::window::UserAttentionType::Informational));
    }

    /// Brings the window to the foreground, restoring it when minimised
    /// (GWToolbox's `GuiUtils::FocusWindow`, `SetForegroundWindow`
    /// and `ShowWindow(SW_RESTORE)`). `winit` 0.30.13's `focus_window` does
    /// nothing to a minimised window, so it is restored first; a maximised
    /// one stays maximised (`SW_RESTORE` would un-maximise it).
    pub fn focus(&self) {
        if self.window.is_minimized() == Some(true) {
            self.window.set_minimized(false);
        }
        self.window.focus_window();
    }

    /// GWToolbox's `/resize w h` (`ChatCommands.cpp` `CmdResize`:
    /// `MoveWindow(hwnd, left, top, w, h)`, the OUTER size at the same
    /// place). `winit` 0.30.13 sets the inner size only, so the frame's
    /// current border (outer minus inner) is taken off first; each side is
    /// at least 1 (`MoveWindow` takes what it is given).
    pub fn resize(&self, width: i32, height: i32) {
        let outer = self.window.outer_size();
        let inner = self.window.inner_size();
        let border_w = outer.width.saturating_sub(inner.width);
        let border_h = outer.height.saturating_sub(inner.height);
        let side =
            |v: i32, border: u32| u32::try_from(v).unwrap_or(0).saturating_sub(border).max(1);
        let _granted = self
            .window
            .request_inner_size(winit::dpi::PhysicalSize::new(
                side(width, border_w),
                side(height, border_h),
            ));
    }

    /// `(focused, minimised)` (GWToolbox's `GetActiveWindow` and
    /// `IsIconic` tests; `winit` 0.30.13's `has_focus` / `is_minimized`, the
    /// latter unknown on some platforms and read as not minimised).
    pub fn focus_state(&self) -> (bool, bool) {
        (
            self.window.has_focus(),
            self.window.is_minimized().unwrap_or(false),
        )
    }
}

/// The taskbar button's flash.
#[cfg(windows)]
mod flash {
    use winsafe::{self as w, co};

    /// How often the button flashes before it stays lit.
    pub(super) const TIMES: u32 = 5;

    /// The flash asked for the window `hwnd` (an address winit reported).
    pub(super) fn info(hwnd: isize) -> w::FLASHWINFO {
        let mut info = w::FLASHWINFO::default();
        #[allow(
            clippy::as_conversions,
            reason = "an HWND is the window's address as winit reports it"
        )]
        let ptr = hwnd as *mut std::ffi::c_void;
        // SAFETY: `ptr` is the live window winit created for this process;
        // the HWND is only passed to `FlashWindowEx`, which neither owns nor
        // closes it.
        info.hwnd = unsafe { w::HWND::from_ptr(ptr) };
        info.dwFlags = co::FLASHW::TRAY | co::FLASHW::TIMERNOFG;
        info.uCount = TIMES;
        info
    }

    /// Flashes the button of the window `hwnd` unless it is the active one.
    pub(super) fn taskbar(hwnd: isize) {
        let info = info(hwnd);
        if w::HWND::GetActiveWindow().is_none_or(|active| active != info.hwnd) {
            w::FlashWindowEx(&info);
        }
    }

    #[cfg(test)]
    mod tests {
        /// Without a count Windows flashes the button until the window comes
        /// forward. Catches the endless flash.
        #[test]
        fn the_taskbar_flash_ends() {
            let info = super::info(0);
            assert_eq!(info.uCount, 5);
            assert_eq!(info.dwFlags.raw(), 0xe);
        }
    }
}

impl HasWindowHandle for WindowTarget {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.window.window_handle()
    }
}

impl HasDisplayHandle for WindowTarget {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.window.display_handle()
    }
}

/// What one frame produced, handed back so the platform can act on it.
///
/// The caller gets an [`egui::RawInput`], runs its own `egui::Context`, and
/// returns the half of `egui::FullOutput` that is the *platform's* business —
/// cursor shape, IME rectangle, clipboard commands. The other half (the
/// meshes and the texture deltas) never passes through this crate, because
/// this crate does not draw.
pub struct FrameOutput {
    /// `egui::FullOutput::platform_output`, verbatim.
    pub platform_output: egui::PlatformOutput,
    /// How long egui wants before the next frame.
    ///
    /// `egui::FullOutput::viewport_output[ViewportId::ROOT].repaint_delay`.
    /// `Duration::ZERO` means *paint again now* (an animation is running);
    /// `Duration::MAX` means *nothing is moving, sleep until an event*.
    pub repaint_after: Duration,
    /// Stop the loop after this frame.
    ///
    /// The in-app quit: a "Exit" button in the surface, or a session that has
    /// decided to end. [`crate::run`] returns `Ok(())`, exactly as it does
    /// when the window is closed from the title bar, and
    /// [`SurfaceHandler::exiting`] is still called. It is not an error path.
    pub exit: bool,
    /// Capture the pointer for a relative-motion gesture (a mouse-look).
    ///
    /// While `true` the cursor is hidden and kept inside the window, and raw
    /// device motion reaches the next frame as `egui::Event::MouseMoved` —
    /// motion that keeps arriving when the cursor is at a screen edge, which
    /// `PointerMoved` does not. When it returns to `false` the cursor is shown
    /// again where the capture began. Raw motion is forwarded **only** while
    /// captured, so a sleeping window does not queue every desktop mouse move.
    pub capture_pointer: bool,
    /// Something to do to the window after this frame: a caption button's
    /// click or a press on a borderless window's frame. `None` for nothing.
    ///
    /// The frame's input carries whether the window is maximised, in
    /// `egui::RawInput::viewport().maximized`.
    pub window: Option<WindowCommand>,
}

// `egui::PlatformOutput` is not `Debug` (egui 0.33.3 derives only `Default`,
// `Clone`, `PartialEq`), so this is written out rather than derived. The
// workspace denies undebuggable public types and the field is not worth
// printing anyway.
impl std::fmt::Debug for FrameOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameOutput")
            .field("platform_output", &"..")
            .field("repaint_after", &self.repaint_after)
            .field("exit", &self.exit)
            .field("capture_pointer", &self.capture_pointer)
            .field("window", &self.window)
            .finish()
    }
}

/// What to do about a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseDecision {
    /// Stop the loop. `run` returns.
    Exit,
    /// Ignore the request and keep running — the caller has put something on
    /// screen instead.
    KeepRunning,
}

/// A keyboard or IME event that bypassed egui because the game holds keyboard
/// focus ([`SurfaceHandler::keyboard_captured`]).
///
/// Typed text in a game edit control must never reach the egui dev-tools layer,
/// so while the handler holds focus
/// this crate translates these events itself and hands them over here instead
/// of to `egui-winit`. `Debug` prints no text: a typed string is not a log
/// line.
#[derive(Clone, PartialEq)]
pub enum GameKeyboard {
    /// A key went down or up. `key` is `None` for a key egui has no name for;
    /// its text, if any, still arrives as [`GameKeyboard::Text`].
    Key {
        /// The key, in egui's naming (which this crate already speaks).
        key: Option<egui::Key>,
        /// The game's key code for the key's position
        /// ([`crate::keys`]): what key bindings are indexed by.
        ui_key: u8,
        /// Down (`true`) or up.
        pressed: bool,
        /// An OS auto-repeat.
        repeat: bool,
        /// Modifiers held at the time.
        modifiers: egui::Modifiers,
    },
    /// Text a key press produced (after the keyboard layout).
    Text(String),
    /// IME committed text.
    ImeCommit(String),
    /// IME composition in progress (empty when it ends).
    ImePreedit(String),
}

impl std::fmt::Debug for GameKeyboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // `ui_key` is a position, as telling as the key: not printed.
            Self::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ui_key: _,
            } => {
                // A run of letter keys is the typed string: only named,
                // non-text keys (Enter, Tab, F5, ...) are printed.
                let shown: &dyn std::fmt::Debug = match key {
                    Some(named) if !is_text_key(*named) => named,
                    Some(_) => &"[redacted]",
                    None => &"None",
                };
                f.debug_struct("Key")
                    .field("key", shown)
                    .field("pressed", pressed)
                    .field("repeat", repeat)
                    .field("modifiers", modifiers)
                    .finish()
            }
            Self::Text(_) => f.write_str("Text([redacted])"),
            Self::ImeCommit(_) => f.write_str("ImeCommit([redacted])"),
            Self::ImePreedit(_) => f.write_str("ImePreedit([redacted])"),
        }
    }
}

/// A key that types a character: a letter or a digit (egui names it with the
/// character), punctuation (egui gives it a symbol other than its name; the
/// arrows are the only non-text keys that have one), or space.
fn is_text_key(key: egui::Key) -> bool {
    use egui::Key as K;
    let arrow = matches!(
        key,
        K::ArrowDown | K::ArrowLeft | K::ArrowRight | K::ArrowUp
    );
    key == K::Space
        || key.name().chars().count() == 1
        || (!arrow && key.symbol_or_name() != key.name())
}

/// The callbacks the composition root implements.
///
/// The loop is entered by [`crate::run`], which **blocks the calling thread
/// and does not return until the window closes**. There is no `spawn` form and
/// there will not be one: `winit`'s macOS backend panics if the event loop is
/// built off the main thread, and the `any_thread` escape exists only on
/// Windows and Wayland.
pub trait SurfaceHandler {
    /// The window exists. Called once, before any frame.
    ///
    /// This is where a renderer builds its surface and swapchain from
    /// `window`, which is why the size is passed alongside: the first
    /// `Resized` event is not guaranteed to arrive before the first frame.
    fn surface_ready(&mut self, window: Arc<WindowTarget>, size: SurfaceSize);

    /// The native window went away (Android: the app left the foreground).
    /// No frame is asked for until [`Self::surface_restored`].
    fn surface_suspended(&mut self) {}

    /// Whether a login or game session is live. On Android, while one is and
    /// the app is away (suspended, or out of focus), a short foreground
    /// service keeps the process running so a quick switch away keeps the
    /// session; asked at those moments (the focus lost or back, the suspend,
    /// the return) and after each frame.
    fn session_live(&self) -> bool {
        false
    }

    /// A new native window behind the same `window` (Android: the app is
    /// back): a renderer rebuilds its surface and swapchain from it.
    fn surface_restored(&mut self, window: Arc<WindowTarget>, size: SurfaceSize) {
        let _ = (window, size);
    }

    /// The drawable area changed size, so a swapchain built from the old one
    /// is stale. May report an empty size — see [`SurfaceSize::is_empty`].
    fn surface_resized(&mut self, size: SurfaceSize);

    /// Draw one frame from translated input.
    fn frame(&mut self, input: egui::RawInput) -> FrameOutput;

    /// The window cannot be drawn (minimised, or the app suspended): the
    /// draw-free work a frame would have done, with no input and no GPU.
    /// Returns when the next tick is due; `Duration::MAX` (the default) asks
    /// for none until the next frame.
    fn tick(&mut self) -> std::time::Duration {
        std::time::Duration::MAX
    }

    /// The user asked to close the window. Defaults to [`CloseDecision::Exit`].
    fn close_requested(&mut self) -> CloseDecision {
        CloseDecision::Exit
    }

    /// The loop is stopping. Last call; the window is dropped after it.
    fn exiting(&mut self) {}

    /// The window's last normal rect and state as the loop stops, just
    /// before [`Self::exiting`]: the caller may keep it for the next run's
    /// [`WindowConfig::restore`].
    fn window_state(&mut self, _state: OsWindowState) {}

    /// Whether the game holds keyboard focus (a focused game control).
    ///
    /// Asked for every keyboard and IME event. While `true`, those events are
    /// **not** given to `egui-winit`; they go to [`Self::game_keyboard`]
    /// instead, so typed text never enters egui's input. Pointer and every other event are routed as before. Defaults
    /// to `false`: a handler with no game layer sees no change.
    fn keyboard_captured(&self) -> bool {
        false
    }

    /// A keyboard or IME event withheld from egui because
    /// [`Self::keyboard_captured`] was `true`. A redraw is requested after it.
    fn game_keyboard(&mut self, _event: GameKeyboard) {}

    /// What the pads did since the last frame, in event order
    /// (`crate::gamepad::Pads::update`), handed over
    /// just before [`Self::frame`]; never called with nothing. Polled only
    /// on painted frames while the window has the focus (any painted frame
    /// with `crate::gamepad::set_focus_rule` off). Defaults to
    /// ignoring them.
    fn gamepad(&mut self, _events: &[crate::gamepad::PadEvent]) {}

    /// Android: whether a finger coming down at `pos` (window pixels) is the
    /// on-screen movement stick (the pad's left stick) rather than a press.
    fn touch_stick_at(&self, _pos: [f32; 2], _size: SurfaceSize) -> bool {
        false
    }

    /// Android: whether a finger coming down at `pos` is held as a possible
    /// camera drag (right-button look once it moves; a tap if it does not).
    fn touch_camera_at(&self, _pos: [f32; 2], _size: SurfaceSize) -> bool {
        false
    }

    /// Whether a press of `button` where the pointer is now starts a camera
    /// gesture (the 3D view is under it). Asked on the press: `true`
    /// captures the pointer at once, with no frame of delay. Raw motion then
    /// drives the gesture until that button's release, which restores the
    /// cursor where it was pressed. Defaults to `false`.
    fn camera_press(&self, _button: egui::PointerButton) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::SurfaceSize;

    #[test]
    fn a_zero_dimension_is_empty_and_a_normal_size_is_not() {
        assert!(
            SurfaceSize {
                width: 0,
                height: 720
            }
            .is_empty()
        );
        assert!(
            SurfaceSize {
                width: 1280,
                height: 0
            }
            .is_empty()
        );
        assert!(
            !SurfaceSize {
                width: 1280,
                height: 720
            }
            .is_empty()
        );
    }

    /// A run of letter keys is the typed string, so Debug
    /// names only the keys that type nothing.
    #[test]
    fn game_keyboard_debug_names_no_text_key() {
        let key = |key| super::GameKeyboard::Key {
            key: Some(key),
            ui_key: crate::keys::UNIDENTIFIED,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for text in [
            egui::Key::H,
            egui::Key::Num7,
            egui::Key::Minus,
            egui::Key::Comma,
            egui::Key::Space,
        ] {
            let shown = format!("{:?}", key(text));
            assert!(shown.contains("[redacted]"), "{shown}");
        }
        for named in [egui::Key::Enter, egui::Key::F5, egui::Key::ArrowLeft] {
            let shown = format!("{:?}", key(named));
            assert!(shown.contains(&format!("{named:?}")), "{shown}");
        }
        let text = super::GameKeyboard::Text("SENTINEL".to_owned());
        assert!(!format!("{text:?}").contains("SENTINEL"));
    }
}
