//! Dragging on macOS: files from the Finder, and pictures from other apps
//! (a browser, Photos, Preview, a screenshot's thumbnail), into the window;
//! and a note's pictures out of it ([`start_drag`]), to the Finder, a mail…
//!
//! winit's window only takes drags that carry Finder file names; pictures
//! dragged out of other apps come as their data (PNG, JPEG, TIFF) or as a
//! *file promise*, which the app the picture comes from writes out once it's
//! dropped. So the window takes those too, here: its delegate's dragging
//! methods are replaced by ones that read every kind. What's dropped waits
//! in a queue that the app takes ([`take`]) each frame, with where it was
//! dropped, so it goes into the note there.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use eframe::egui;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, AllocAnyThread, ClassType, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource,
    NSEvent, NSEventModifierFlags, NSEventType, NSFilePromiseReceiver, NSImage, NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL,
    NSPasteboardTypePNG, NSPasteboardTypeTIFF, NSView, NSWindow,
};
use objc2_foundation::{NSArray, NSCopying, NSDictionary, NSError, NSObject, NSOperationQueue, NSPoint, NSRect, NSSize, NSString, NSURL};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// What was dropped.
#[derive(Debug, PartialEq)]
pub enum Dropped {
    /// Files (from the Finder, or written out by the app they came from).
    Files(Vec<PathBuf>),
    /// A picture's bytes (PNG or JPEG).
    Picture(Vec<u8>),
}

/// Something dropped on the window, and where: in the window's points from
/// its top left (egui's, before its zoom), for the first thing of a drop
/// only (the rest follow it).
#[derive(Debug)]
pub struct Drop {
    pub what: Dropped,
    pub at: Option<egui::Pos2>,
}

struct State {
    ctx: egui::Context,
    dropped: Vec<Drop>,
    /// Where a drag is over the window now.
    hover: Option<egui::Pos2>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

thread_local! {
    /// The window's content view, which drags out start from (AppKit's
    /// objects are used on the main thread).
    static VIEW: OnceCell<Retained<NSView>> = const { OnceCell::new() };
    /// The last drag out's source, kept while its drag may go on.
    static SOURCE: std::cell::RefCell<Option<Retained<DragSource>>> = const { std::cell::RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = s.as_mut()?;
    let r = f(s);
    s.ctx.request_repaint();
    Some(r)
}

/// What was dropped since the last call.
pub fn take() -> Vec<Drop> {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.as_mut().map(|s| std::mem::take(&mut s.dropped)).unwrap_or_default()
}

/// Where a drag is over the window now (as for [`Drop::at`]).
pub fn hover() -> Option<egui::Pos2> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.hover)
}

/// JPEG's pasteboard type (AppKit has no constant for it).
const JPEG: &str = "public.jpeg";

/// Takes drags of every kind on the app's window. Call once it's open.
pub fn install(cc: &eframe::CreationContext<'_>) {
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return;
    };
    // SAFETY: the handle is the window's content view, alive while the app
    // is; AppKit is used on the main thread, where the app starts.
    unsafe {
        let view: &NSView = h.ns_view.cast().as_ref();
        VIEW.with(|v| {
            let _ = v.set(view.retain());
        });
        let Some(window) = view.window() else { return };
        let Some(delegate) = window.delegate() else {
            return;
        };
        let delegate: &AnyObject = &*(Retained::as_ptr(&delegate) as *const AnyObject);
        let class = objc2::ffi::object_getClass(delegate) as *mut AnyClass;
        if class.is_null() {
            return;
        }
        *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(State { ctx: cc.egui_ctx.clone(), dropped: Vec::new(), hover: None });

        let replace = |name: Sel, imp: Imp, types: &std::ffi::CStr| {
            objc2::ffi::class_replaceMethod(class, name, imp, types.as_ptr());
        };
        let op = c"Q@:@";
        replace(sel!(draggingEntered:), std::mem::transmute::<DragFn, Imp>(dragging_updated), op);
        replace(sel!(draggingUpdated:), std::mem::transmute::<DragFn, Imp>(dragging_updated), op);
        replace(sel!(performDragOperation:), std::mem::transmute::<PerformFn, Imp>(perform_drag), c"B@:@");
        replace(sel!(draggingExited:), std::mem::transmute::<EndFn, Imp>(dragging_ended), c"v@:@");
        replace(sel!(draggingEnded:), std::mem::transmute::<EndFn, Imp>(dragging_ended), c"v@:@");

        let mut types: Vec<Retained<NSString>> =
            vec![NSPasteboardTypeFileURL.copy(), NSPasteboardTypePNG.copy(), NSPasteboardTypeTIFF.copy(), NSString::from_str(JPEG)];
        types.extend(NSFilePromiseReceiver::readableDraggedTypes().iter());
        let types: Vec<&NSString> = types.iter().map(|t| &**t).collect();
        window.registerForDraggedTypes(&NSArray::from_slice(&types));
    }
}

type DragFn = unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> usize;
type PerformFn = unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> objc2::runtime::Bool;
type EndFn = unsafe extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject);

/// NSDragOperationCopy / None.
const COPY: usize = 1;
const NONE: usize = 0;

/// Runs an AppKit callback's body: a panic mustn't unwind into AppKit, so
/// it's caught (and the drag refused).
fn guarded<R>(refused: R, f: impl FnOnce() -> R) -> R {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(refused)
}

/// `draggingEntered:` and `draggingUpdated:`: a copy if there's something
/// the note can take, shown where it would go.
unsafe extern "C-unwind" fn dragging_updated(_this: &AnyObject, _: Sel, info: &AnyObject) -> usize {
    guarded(NONE, || {
        let pb: Retained<NSPasteboard> = msg_send![info, draggingPasteboard];
        // A picture dragged out of a note isn't taken back (it would be a
        // second copy).
        let source: Option<Retained<AnyObject>> = msg_send![info, draggingSource];
        if source.is_some_and(|s| is_ours(&s)) || !takes(&pb) {
            with_state(|s| s.hover = None);
            return NONE;
        }
        let at = location(info);
        with_state(|s| s.hover = at);
        COPY
    })
}

/// Whether a drag's source is a note's picture dragged out (this app's).
fn is_ours(source: &AnyObject) -> bool {
    unsafe { msg_send![source, isKindOfClass: DragSource::class()] }
}

/// `draggingExited:`, `draggingEnded:`.
unsafe extern "C-unwind" fn dragging_ended(_this: &AnyObject, _: Sel, _info: *mut AnyObject) {
    guarded((), || {
        with_state(|s| s.hover = None);
    })
}

/// `performDragOperation:`: what's dropped, to the queue.
unsafe extern "C-unwind" fn perform_drag(_this: &AnyObject, _: Sel, info: &AnyObject) -> objc2::runtime::Bool {
    objc2::runtime::Bool::new(guarded(false, || {
        let source: Option<Retained<AnyObject>> = msg_send![info, draggingSource];
        if source.is_some_and(|s| is_ours(&s)) {
            return false;
        }
        let pb: Retained<NSPasteboard> = msg_send![info, draggingPasteboard];
        let at = location(info);
        with_state(|s| s.hover = None);
        read_drop(&pb, at)
    }))
}

/// Whether the pasteboard has anything a note can take.
fn takes(pb: &NSPasteboard) -> bool {
    let Some(types) = pb.types() else {
        return false;
    };
    let promises = NSFilePromiseReceiver::readableDraggedTypes();
    // SAFETY: the constants are AppKit's, alive for the app.
    let ours = unsafe { [NSPasteboardTypeFileURL, NSPasteboardTypePNG, NSPasteboardTypeTIFF] };
    types.iter().any(|t| ours.iter().any(|o| **o == *t) || t.to_string() == JPEG || promises.containsObject(&t))
}

/// Where the drag is, in the content view's points from its top left.
unsafe fn location(info: &AnyObject) -> Option<egui::Pos2> {
    let window: Option<Retained<NSWindow>> = msg_send![info, draggingDestinationWindow];
    let view = window?.contentView()?;
    let in_window: NSPoint = msg_send![info, draggingLocation];
    let p = view.convertPoint_fromView(in_window, None);
    let y = if view.isFlipped() { p.y } else { view.bounds().size.height - p.y };
    Some(egui::pos2(p.x as f32, y as f32))
}

/// Reads what's dropped (files, else promised files, else a picture's
/// data) into the queue; promised files get there once written. Whether
/// there was anything.
fn read_drop(pb: &NSPasteboard, at: Option<egui::Pos2>) -> bool {
    let files = file_urls(pb);
    if !files.is_empty() {
        with_state(|s| s.dropped.push(Drop { what: Dropped::Files(files), at }));
        return true;
    }
    let picture = picture_data(pb);
    if receive_promises(pb, at, picture.clone()) {
        return true;
    }
    match picture {
        Some(data) => {
            with_state(|s| s.dropped.push(Drop { what: Dropped::Picture(data), at }));
            true
        }
        None => false,
    }
}

/// Files dropped (from the Finder, the screenshot thumbnail, …).
fn file_urls(pb: &NSPasteboard) -> Vec<PathBuf> {
    let Some(items) = pb.pasteboardItems() else {
        return Vec::new();
    };
    items
        .iter()
        // SAFETY: an AppKit constant.
        .filter_map(|item| item.stringForType(unsafe { NSPasteboardTypeFileURL }))
        .filter_map(|s| NSURL::URLWithString(&s))
        // `file:///.file/id=…` references, made into paths.
        .filter_map(|u| u.filePathURL())
        .filter_map(|u| u.path())
        .map(|p| PathBuf::from(p.to_string()))
        .collect()
}

/// A picture's data dragged out of an app: PNG or JPEG as it is, TIFF
/// (what a browser or Preview often gives) made PNG.
fn picture_data(pb: &NSPasteboard) -> Option<Vec<u8>> {
    // SAFETY: AppKit constants.
    let (png, tiff) = unsafe { (NSPasteboardTypePNG, NSPasteboardTypeTIFF) };
    if let Some(d) = pb.dataForType(png).or_else(|| pb.dataForType(&NSString::from_str(JPEG))) {
        return Some(d.to_vec());
    }
    let tiff = pb.dataForType(tiff)?;
    let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
    // SAFETY: an empty dictionary of properties.
    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}

/// Folders the promised files of each drop are written to.
fn promise_folder() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    promises_root().join(format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

/// Where promised files are written (each drop's in a folder of its own).
fn promises_root() -> PathBuf {
    std::env::temp_dir().join("CleanNotes drops")
}

/// A dropped file the app is done with: a promised one (a copy written for
/// the drop) is deleted, with its drop's folder once that's empty.
pub fn done_with(path: &std::path::Path) {
    if path.starts_with(promises_root()) {
        let _ = std::fs::remove_file(path);
        if let Some(folder) = path.parent() {
            let _ = std::fs::remove_dir(folder);
        }
    }
}

/// One drop's promised files, as they arrive.
struct Promised {
    at: Option<egui::Pos2>,
    /// The picture's data the drag had too: dropped if no file comes.
    fallback: Option<Vec<u8>>,
    left: usize,
    got_any: bool,
}

/// Asks the app the drag came from for its promised files (Photos, a
/// browser, Mail): each goes to the queue once written. Whether there were
/// any promised.
fn receive_promises(pb: &NSPasteboard, at: Option<egui::Pos2>, fallback: Option<Vec<u8>>) -> bool {
    let class: &AnyClass = NSFilePromiseReceiver::class();
    // SAFETY: an array of NSFilePromiseReceiver's class, as AppKit asks.
    let receivers = unsafe { pb.readObjectsForClasses_options(&NSArray::from_slice(&[class]), None) };
    let receivers: Vec<Retained<NSFilePromiseReceiver>> =
        receivers.map(|r| r.iter().filter_map(|o| o.downcast::<NSFilePromiseReceiver>().ok()).collect()).unwrap_or_default();
    if receivers.is_empty() {
        return false;
    }
    let folder = promise_folder();
    if std::fs::create_dir_all(&folder).is_err() {
        return false;
    }
    let Some(dest) = NSURL::from_directory_path(&folder) else {
        return false;
    };
    let queue = NSOperationQueue::new();
    // One at a time, so they go into the note in order.
    queue.setMaxConcurrentOperationCount(1);
    // How many files are promised: their types (their names are only
    // known once they're written; until then AppKit gives none).
    let left = receivers
        .iter()
        .map(|r| {
            let types: Option<Retained<NSArray<NSString>>> = unsafe { msg_send![&**r, fileTypes] };
            types.map_or(1, |t| t.count().max(1))
        })
        .sum();
    let state = Arc::new(Mutex::new(Promised { at, fallback, left, got_any: false }));
    let reader = RcBlock::new(move |url: NonNull<NSURL>, error: *mut NSError| {
        guarded((), || {
            // SAFETY: AppKit passes a URL, alive for the call.
            let url = unsafe { url.as_ref() };
            let mut p = state.lock().unwrap_or_else(|e| e.into_inner());
            p.left = p.left.saturating_sub(1);
            let path = url.to_file_path().filter(|_| error.is_null());
            let drop = match path {
                Some(path) => Some(Dropped::Files(vec![path])),
                None if p.left == 0 && !p.got_any => p.fallback.take().map(Dropped::Picture),
                None => None,
            };
            if let Some(what) = drop {
                let at = if p.got_any { None } else { p.at };
                p.got_any = true;
                with_state(|s| s.dropped.push(Drop { what, at }));
            }
        })
    });
    for r in &receivers {
        // SAFETY: a folder that exists, the queue and block kept by AppKit.
        unsafe { r.receivePromisedFilesAtDestination_options_operationQueue_reader(&dest, &NSDictionary::new(), &queue, &reader) };
    }
    true
}

define_class!(
    /// Where pictures dragged out of a note come from, for AppKit.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "CleanNotesDragSource"]
    struct DragSource;

    unsafe impl NSObjectProtocol for DragSource {}

    unsafe impl NSDraggingSource for DragSource {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy
        }

        /// AppKit keeps the button's release for itself: it's given to
        /// the window, so egui doesn't take the button as still held.
        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, _at: NSPoint, _operation: NSDragOperation) {
            guarded((), || release_button(self.mtm()))
        }
    }
);

impl DragSource {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// A mouse event at the pointer, in the window.
fn mouse_event(kind: NSEventType, window: &NSWindow) -> Option<Retained<NSEvent>> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        window.mouseLocationOutsideOfEventStream(),
        NSEventModifierFlags::empty(),
        0.0,
        window.windowNumber(),
        None,
        0,
        1,
        if kind == NSEventType::LeftMouseUp { 0.0 } else { 1.0 },
    )
}

fn release_button(mtm: MainThreadMarker) {
    let Some(window) = VIEW.with(|v| v.get().and_then(|v| v.window())) else { return };
    if let Some(up) = mouse_event(NSEventType::LeftMouseUp, &window) {
        NSApplication::sharedApplication(mtm).postEvent_atStart(&up, false);
    }
}

/// Drags a file (a note's picture, written out) out of the window, as the
/// Finder drags one: to drop in a folder, a mail, a message… `frame` is
/// where the picture is shown (as for [`Drop::at`]): the drag starts there.
/// Whether it started.
pub fn start_drag(path: &Path, frame: egui::Rect) -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let Some(view) = VIEW.with(|v| v.get().cloned()) else { return false };
    let Some(window) = view.window() else { return false };
    let Some(url) = NSURL::from_file_path(path) else { return false };
    let Some(url_text) = url.absoluteString() else { return false };
    guarded(false, || {
        let item = NSPasteboardItem::new();
        // SAFETY: an AppKit constant.
        if !item.setString_forType(&url_text, unsafe { NSPasteboardTypeFileURL }) {
            return false;
        }
        let dragged = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*item));
        let y = if view.isFlipped() { frame.top() } else { view.bounds().size.height as f32 - frame.bottom() };
        let rect = NSRect::new(NSPoint::new(frame.left() as f64, y as f64), NSSize::new(frame.width() as f64, frame.height() as f64));
        let image = NSImage::initWithContentsOfURL(NSImage::alloc(), &url);
        // SAFETY: the contents are an image, as AppKit asks.
        unsafe { dragged.setDraggingFrame_contents(rect, image.as_deref().map(|i| &**i as &AnyObject)) };
        // The button's event that started the drag, else one like it.
        let current = NSApplication::sharedApplication(mtm).currentEvent();
        let event = current
            .filter(|e| matches!(e.r#type(), NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged))
            .or_else(|| mouse_event(NSEventType::LeftMouseDragged, &window));
        let Some(event) = event else { return false };
        let source = DragSource::new(mtm);
        view.beginDraggingSessionWithItems_event_source(&NSArray::from_retained_slice(&[dragged]), &event, ProtocolObject::from_ref(&*source));
        SOURCE.with(|s| *s.borrow_mut() = Some(source));
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSData;

    /// The queue, without a window (tests share it: one test uses it).
    fn queue() {
        *STATE.lock().unwrap() = Some(State { ctx: egui::Context::default(), dropped: Vec::new(), hover: None });
    }

    fn pasteboard() -> Retained<NSPasteboard> {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        pb.clearContents();
        pb
    }

    fn png() -> Vec<u8> {
        crate::editor::images::png_from_rgba(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]).unwrap()
    }

    #[test]
    fn dropped_pictures_and_files_are_read() {
        queue();
        let at = Some(egui::pos2(10.0, 20.0));

        // A PNG, as it is.
        let pb = pasteboard();
        unsafe { pb.setData_forType(Some(&NSData::with_bytes(&png())), NSPasteboardTypePNG) };
        assert!(takes(&pb));
        assert!(read_drop(&pb, at));
        let d = take();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].what, Dropped::Picture(png()));
        assert_eq!(d[0].at, at);

        // A TIFF (as a browser gives), made PNG: the same pixels.
        let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&png())).unwrap();
        let tiff = rep.TIFFRepresentation().unwrap();
        let pb = pasteboard();
        unsafe { pb.setData_forType(Some(&tiff), NSPasteboardTypeTIFF) };
        assert!(takes(&pb));
        assert!(read_drop(&pb, None));
        let d = take();
        let Dropped::Picture(data) = &d[0].what else { panic!("{d:?}") };
        assert_eq!(cleannotes_core::attachments::image_ext(data), Some("png"));
        let (w, h, rgba) = crate::editor::images::rgba_of(data).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(&rgba[..4], &[255, 0, 0, 255]);

        // Files (from the Finder), before any picture.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a picture.png");
        std::fs::write(&file, png()).unwrap();
        let pb = pasteboard();
        let url = NSURL::from_file_path(&file).unwrap();
        unsafe {
            pb.setString_forType(&url.absoluteString().unwrap(), NSPasteboardTypeFileURL);
            pb.setData_forType(Some(&tiff), NSPasteboardTypeTIFF);
        }
        assert!(read_drop(&pb, None));
        let d = take();
        assert_eq!(d.len(), 1);
        let Dropped::Files(f) = &d[0].what else { panic!("{d:?}") };
        assert_eq!(f.iter().map(|p| p.canonicalize().unwrap()).collect::<Vec<_>>(), [file.canonicalize().unwrap()]);

        // Text alone isn't taken.
        let pb = pasteboard();
        unsafe { pb.setString_forType(&NSString::from_str("words"), objc2_app_kit::NSPasteboardTypeString) };
        assert!(!takes(&pb));
        assert!(!read_drop(&pb, None));
        assert!(take().is_empty());
    }
}
