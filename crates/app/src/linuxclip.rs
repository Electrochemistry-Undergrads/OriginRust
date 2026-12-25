//! Copy Page on Linux: the picture on the system clipboard, with an answer whether it got there; and what Paste on a
//! layout page reads from it (T823).
//!
//! `egui` copies pictures too, but it only logs a failure, and its clipboard reaches pictures through X11 alone: on
//! a Wayland desktop without XWayland nothing was copied while the app said it was
//! (docs/tasks/T740-linux-desktop-app.md). `arboard`'s `wayland-data-control` feature (Cargo.toml) adds the Wayland
//! way, and falls back to X11 where the desktop does not offer it.

use std::borrow::Cow;
use std::sync::Mutex;

/// Kept while the app runs: on Linux the program that copied is the one that hands the picture out.
static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

/// Puts a picture of `width` x `height` RGBA pixels on the clipboard.
pub fn put_image(width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let image = arboard::ImageData { width: width as usize, height: height as usize, bytes: Cow::Borrowed(rgba) };
    with(|clipboard| clipboard.set_image(image))?.map_err(|e| e.to_string())
}

/// Runs `f` on the clipboard, which is opened when it is needed for the first time.
pub fn with<T>(f: impl FnOnce(&mut arboard::Clipboard) -> T) -> Result<T, String> {
    let mut slot = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
    let clipboard = match &mut *slot {
        Some(c) => c,
        none => none.insert(arboard::Clipboard::new().map_err(|e| e.to_string())?),
    };
    Ok(f(clipboard))
}

/// Lets go of the clipboard when the app ends. `arboard` hands what was copied to the desktop's clipboard manager when
/// its last user goes, and that is `egui`'s own clipboard, dropped after this.
pub fn release() {
    CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner()).take();
}
