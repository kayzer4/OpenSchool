use day::prelude::*;

pub fn init() {
    #[cfg(all(feature = "uikit", debug_assertions))]
    ios::install();
}

pub trait PosLogExt: Decorate + Sized {
    #[cfg(feature = "uikit")]
    fn log_pos(self, tag: &'static str) -> Decorated<Self> {
        use day_uikit::UiKitExt;
        self.uikit(move |view, class, _mtm| {
            let f = view.frame();
            let b = view.bounds();
            crate::ios::nslog::nslog(&format!(
                "[MountPos:{tag}] class={class} frame=({:.1}, {:.1}, {:.1}x{:.1}) bounds=({:.1}x{:.1})",
                f.origin.x, f.origin.y, f.size.width, f.size.height,
                b.size.width, b.size.height
            ));
        })
    }

    #[cfg(not(feature = "uikit"))]
    fn log_pos(self, _tag: &'static str) -> Self {
        self
    }
}

impl<P: Decorate> PosLogExt for P {}

pub fn debug_log_button(open: Signal<bool>) -> impl Piece {
    row((
        spacer().grow(Dimension::Both),
        button(crate::res::str::diagnostics_logs())
            .action(move || {
                crate::app::preferences::haptics::tick();
                open.set(true);
            })
            .padding(Insets {
                top: 4.0,
                leading: 8.0,
                bottom: 4.0,
                trailing: 8.0,
            })
            .background(Color::rgba(0.5, 0.5, 0.5, 0.2))
            .corner_radius(12.0),
    ))
    .padding(Insets {
        top: 8.0,
        leading: 0.0,
        bottom: 0.0,
        trailing: 16.0,
    })
}

pub fn debug_log_overlay(open: Signal<bool>) -> impl Piece {
    let copied = Signal::new(false);

    column((
        row((
            label(diagnostics_title())
                .font(Font::Headline)
                .grow(Dimension::Both),
            button(move || {
                if copied.get() {
                    crate::res::str::diagnostics_copied().format()
                } else {
                    crate::res::str::diagnostics_copy().format()
                }
            })
            .action(move || {
                let txt = exportable_diagnostics();
                day_part_clipboard::set_text(&txt);
                crate::app::preferences::haptics::pop();
                copied.set(true);
            }),
            spacer().width(8.0),
            button(crate::res::str::diagnostics_close()).action(move || {
                crate::app::preferences::haptics::tick();
                open.set(false);
            }),
        ))
        .align(VAlign::Center)
        .padding(Insets {
            top: 12.0,
            leading: 16.0,
            bottom: 8.0,
            trailing: 16.0,
        }),
        scroll(
            label(move || {
                let all = exportable_diagnostics();
                let lines: Vec<&str> = all.lines().rev().take(80).collect();
                let mut reversed = lines;
                reversed.reverse();
                reversed.join("\n")
            })
            .font(Font::Caption2)
            .padding(Insets {
                top: 8.0,
                leading: 12.0,
                bottom: 16.0,
                trailing: 12.0,
            })
            .grow(Dimension::Width),
        )
        .grow(Dimension::Both),
    ))
    .background(move || {
        if day::dark_mode() {
            Color::rgba(0.12, 0.12, 0.14, 0.98)
        } else {
            Color::rgba(0.96, 0.96, 0.98, 0.98)
        }
    })
    .corner_radius(16.0)
    .padding(Insets {
        top: 44.0,
        leading: 8.0,
        bottom: 20.0,
        trailing: 8.0,
    })
    .grow(Dimension::Both)
}

/// Debug builds retain the full layout trace. Release builds may expose this
/// overlay while supporting a user report, so it is restricted to the
/// credential-trait snapshots that `autofill_diagnostics` explicitly filters.
#[cfg(debug_assertions)]
fn exportable_diagnostics() -> String {
    crate::ios::nslog::get_logs()
}

#[cfg(not(debug_assertions))]
fn exportable_diagnostics() -> String {
    crate::ios::nslog::autofill_diagnostics()
}

#[cfg(debug_assertions)]
fn diagnostics_title() -> String {
    crate::res::str::diagnostics_positioning().format()
}

#[cfg(not(debug_assertions))]
fn diagnostics_title() -> String {
    crate::res::str::autofill_diagnostics_title().format()
}

#[cfg(feature = "uikit")]
mod ios {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::NSString;
    use std::sync::atomic::{AtomicBool, Ordering};

    static INSTALLED: AtomicBool = AtomicBool::new(false);
    static ORIG_VIEW_SET_FRAME: std::sync::atomic::AtomicPtr<()> =
        std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
    static ORIG_SCROLL_SET_OFFSET: std::sync::atomic::AtomicPtr<()> =
        std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

    unsafe extern "C-unwind" fn swizzled_view_set_frame(
        this: *mut AnyObject,
        cmd: Sel,
        frame: CGRect,
    ) {
        let orig_ptr = ORIG_VIEW_SET_FRAME.load(Ordering::Acquire);
        if !orig_ptr.is_null() {
            let orig: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, CGRect) =
                unsafe { std::mem::transmute(orig_ptr) };
            unsafe {
                orig(this, cmd, frame);
            }
        }

        if this.is_null() {
            return;
        }

        let cls_name = unsafe { (*this).class().name().to_str().unwrap_or("Unknown") };

        let id_str: Option<String> = unsafe {
            let id: *mut NSString = objc2::msg_send![this, accessibilityIdentifier];
            if !id.is_null() {
                Some((*id).to_string())
            } else {
                None
            }
        };

        let is_tf = cls_name.contains("TextField");
        let is_scroll = cls_name.contains("ScrollView");
        let has_id = id_str.is_some();
        let is_small = (frame.size.width > 0.0 && frame.size.width < 50.0)
            || (frame.size.height > 0.0 && frame.size.height < 50.0);

        if is_tf || is_scroll || has_id || is_small {
            let id_info = id_str.map(|s| format!(" id='{s}'")).unwrap_or_default();
            crate::ios::nslog::nslog(&format!(
                "[Layout:Pos] <{cls_name}: {:p}>{id_info} frame=({:.1}, {:.1}, {:.1}x{:.1})",
                this, frame.origin.x, frame.origin.y, frame.size.width, frame.size.height
            ));
        }
    }

    unsafe extern "C-unwind" fn swizzled_scroll_set_offset(
        this: *mut AnyObject,
        cmd: Sel,
        offset: CGPoint,
    ) {
        let orig_ptr = ORIG_SCROLL_SET_OFFSET.load(Ordering::Acquire);
        if !orig_ptr.is_null() {
            let orig: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, CGPoint) =
                unsafe { std::mem::transmute(orig_ptr) };
            unsafe {
                orig(this, cmd, offset);
            }
        }
        if this.is_null() {
            return;
        }
        let cs: CGSize = unsafe { objc2::msg_send![this, contentSize] };
        crate::ios::nslog::nslog(&format!(
            "[Layout:ScrollOffset] <{:p}> offset=({:.1}, {:.1}) contentSize={:.1}x{:.1}",
            this, offset.x, offset.y, cs.width, cs.height
        ));
    }

    pub fn install() {
        if INSTALLED.swap(true, Ordering::SeqCst) {
            return;
        }

        if let Some(cls) = AnyClass::get(c"UIView") {
            let sel = objc2::sel!(setFrame:);
            if let Some(method) = cls.instance_method(sel) {
                let orig: Imp = method.implementation();
                ORIG_VIEW_SET_FRAME.store(orig as *mut (), Ordering::Release);
                let imp: Imp = unsafe { std::mem::transmute(swizzled_view_set_frame as *const ()) };
                unsafe {
                    method.set_implementation(imp);
                }
                crate::ios::nslog::nslog("[LayoutDiag] Swizzled UIView setFrame:");
            }
        }

        if let Some(cls) = AnyClass::get(c"UIScrollView") {
            let sel = objc2::sel!(setContentOffset:);
            if let Some(method) = cls.instance_method(sel) {
                let orig: Imp = method.implementation();
                ORIG_SCROLL_SET_OFFSET.store(orig as *mut (), Ordering::Release);
                let imp: Imp =
                    unsafe { std::mem::transmute(swizzled_scroll_set_offset as *const ()) };
                unsafe {
                    method.set_implementation(imp);
                }
                crate::ios::nslog::nslog("[LayoutDiag] Swizzled UIScrollView setContentOffset:");
            }
        }
    }
}
