//! Displaying secrets with GPUI without leaving copies in freed memory.
//!
//! GPUI can only draw text from a `SharedString`, which is an `Arc<str>` and
//! is *not* zeroized on drop. We can't avoid handing GPUI an `Arc<str>`, but we
//! can own one reference to it ourselves: every secret display string is
//! registered here, and [`sweep`] (run periodically and on lock) zeroizes each
//! one in place as soon as we hold the *only* remaining reference, meaning
//! GPUI's element tree and line-layout cache have let go of it. Only then is
//! it freed.
//!
//! Zeroing a `str` to all-NUL bytes keeps it valid UTF-8.
//!
//! Since GPUI 0.3, `SharedString` is a `SmolStr`, which copies strings of up
//! to [`INLINE_CAP`] bytes into itself instead of keeping our `Arc`. GPUI
//! keeps elements in a per-frame arena that is reused but never zeroed or
//! freed, so a `SharedString` child would leave a short secret's bytes there
//! after the frame. Secrets are therefore drawn through [`SecretText`], which
//! keeps the string in its own heap box: the arena holds only a pointer, and
//! the box is zeroed by the allocator (`alloc.rs`) when it is freed. Copies on
//! the stack are overwritten by [`scrub_stack`] on lock.

use std::panic::Location;
use std::sync::{Arc, Mutex};

use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    SharedString, Window,
};

/// Longest string `SharedString` (a `SmolStr`) stores inline, copying it.
pub const INLINE_CAP: usize = 23;

static GRAVEYARD: Mutex<Vec<Arc<str>>> = Mutex::new(Vec::new());

/// Make display text for a secret, registered for wiping.
pub fn display(secret: &str) -> SecretText {
    SecretText(Box::new(shared(secret)))
}

/// A registered display string for a secret, for callers that measure or
/// shape the text themselves. Keep it boxed (as [`SecretText`] does) wherever
/// it outlives a frame.
pub fn shared(secret: &str) -> SharedString {
    let arc: Arc<str> = Arc::from(secret);
    // A poisoned lock must not stop us from tracking secrets.
    GRAVEYARD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(arc.clone());
    SharedString::from(arc)
}

/// Text drawn like a `SharedString` child, but kept out of GPUI's element
/// arena (see the module docs).
pub struct SecretText(Box<SharedString>);

impl SecretText {
    /// Wrap text that is already a display string (e.g. bullets, or one
    /// from [`shared`]).
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self(Box::new(text.into()))
    }
}

impl Element for SecretText {
    type RequestLayoutState = <SharedString as Element>::RequestLayoutState;
    type PrepaintState = <SharedString as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0
            .prepaint(id, inspector_id, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx)
    }
}

/// Overwrite the stack below the caller, where drawing left temporary copies
/// of inline display strings. Run on lock, from a shallow call depth.
#[inline(never)]
pub fn scrub_stack() {
    let mut buf = [0u8; 256 * 1024];
    zeroize::Zeroize::zeroize(&mut buf[..]);
    std::hint::black_box(&buf);
}

/// Zeroize and drop every registered string nobody else references any more.
/// Returns how many are still in use (held by GPUI).
pub fn sweep() -> usize {
    let mut g = GRAVEYARD.lock().unwrap_or_else(|e| e.into_inner());
    g.retain_mut(|arc| match Arc::get_mut(arc) {
        Some(s) => {
            // SAFETY: we are the unique owner (get_mut succeeded); writing NUL
            // bytes keeps the str valid UTF-8.
            unsafe { s.as_bytes_mut() }.fill(0);
            false
        }
        None => true,
    });
    g.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipes_once_unreferenced() {
        // Longer than INLINE_CAP, so GPUI shares our Arc instead of copying.
        let s = shared("hunter2-secret-hunter2-secret");
        let raw: Arc<str> = s.clone().into();
        sweep();
        assert!(GRAVEYARD
            .lock()
            .unwrap()
            .iter()
            .any(|a| Arc::ptr_eq(a, &raw))); // still in use
        drop(s);
        drop(raw);
        // Our registry now holds the last reference; sweep zeroizes + frees it.
        sweep();
        assert!(GRAVEYARD
            .lock()
            .unwrap()
            .iter()
            .all(|a| &**a != "hunter2-secret-hunter2-secret"));
    }

    #[test]
    fn inline_cap_matches_shared_string() {
        // If GPUI changes its string type, the module docs need revisiting.
        let short: Arc<str> = Arc::from("x".repeat(INLINE_CAP));
        let long: Arc<str> = Arc::from("x".repeat(INLINE_CAP + 1));
        let back = |a: &Arc<str>| -> Arc<str> { SharedString::from(a.clone()).into() };
        assert!(
            !Arc::ptr_eq(&short, &back(&short)),
            "short strings are copied"
        );
        assert!(Arc::ptr_eq(&long, &back(&long)), "long strings are shared");
    }

    #[test]
    fn zeroizes_in_place() {
        let mut a: Arc<str> = Arc::from("abc");
        unsafe { Arc::get_mut(&mut a).unwrap().as_bytes_mut() }.fill(0);
        assert_eq!(a.as_bytes(), &[0, 0, 0]);
    }
}
