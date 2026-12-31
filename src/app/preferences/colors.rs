use day::prelude::Color;
use std::sync::atomic::{AtomicU32, Ordering};

static ACCENT_HEX: AtomicU32 = AtomicU32::new(0x3B82F6);

pub fn init_accent() {
    let hex = day::prefs::get("app.accent_color")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0x3B82F6);
    ACCENT_HEX.store(hex, Ordering::Relaxed);
}

pub fn set_accent(hex: u32) {
    ACCENT_HEX.store(hex, Ordering::Relaxed);
}

/// Applies the saved accent through the active platform's native controls.
/// Shared UI calls this without knowing which toolkit is active.
#[cfg(feature = "uikit")]
pub fn apply_platform_tint(hex: u32) {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return;
    };
    let r = ((hex >> 16) & 0xFF) as f64 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f64 / 255.0;
    let b = (hex & 0xFF) as f64 / 255.0;
    unsafe {
        let color = objc2_ui_kit::UIColor::colorWithRed_green_blue_alpha(
            r as objc2_core_foundation::CGFloat,
            g as objc2_core_foundation::CGFloat,
            b as objc2_core_foundation::CGFloat,
            1.0 as objc2_core_foundation::CGFloat,
        );
        let clear = objc2_ui_kit::UIColor::clearColor();
        let blur_class = objc2::class!(UIBlurEffect);
        let blur: objc2::rc::Retained<objc2::runtime::AnyObject> =
            objc2::msg_send![blur_class, effectWithStyle: 6isize];

        let tab_appearance_class = objc2::class!(UITabBarAppearance);
        let tab_app: objc2::rc::Retained<objc2::runtime::AnyObject> =
            objc2::msg_send![tab_appearance_class, new];
        let _: () = objc2::msg_send![&*tab_app, configureWithTransparentBackground];
        let _: () = objc2::msg_send![&*tab_app, setBackgroundEffect: Some(&*blur)];
        let _: () = objc2::msg_send![&*tab_app, setBackgroundColor: &*clear];
        let _: () = objc2::msg_send![&*tab_app, setShadowColor: &*clear];

        let tab_appearance: objc2::rc::Retained<objc2::runtime::AnyObject> =
            objc2::msg_send![objc2::class!(UITabBar), appearance];
        let _: () = objc2::msg_send![&*tab_appearance, setTintColor: &*color];
        let _: () = objc2::msg_send![&*tab_appearance, setStandardAppearance: &*tab_app];
        let _: () = objc2::msg_send![&*tab_appearance, setScrollEdgeAppearance: &*tab_app];

        let switch_appearance: objc2::rc::Retained<objc2::runtime::AnyObject> =
            objc2::msg_send![objc2::class!(UISwitch), appearance];
        let _: () = objc2::msg_send![&*switch_appearance, setOnTintColor: &*color];
        let bar_btn_appearance: objc2::rc::Retained<objc2::runtime::AnyObject> =
            objc2::msg_send![objc2::class!(UIBarButtonItem), appearance];
        let _: () = objc2::msg_send![&*bar_btn_appearance, setTintColor: &*color];

        let app: objc2::rc::Retained<objc2::runtime::AnyObject> =
            objc2::msg_send![objc2::class!(UIApplication), sharedApplication];
        let scenes: Option<
            objc2::rc::Retained<objc2_foundation::NSArray<objc2::runtime::AnyObject>>,
        > = objc2::msg_send![&*app, connectedScenes];
        if let Some(scene_arr) = scenes {
            for sc in scene_arr.iter() {
                let windows: Option<
                    objc2::rc::Retained<objc2_foundation::NSArray<objc2::runtime::AnyObject>>,
                > = objc2::msg_send![&*sc, windows];
                if let Some(win_arr) = windows {
                    for win in win_arr.iter() {
                        // Native controls mounted later inherit the accent.
                        let _: () = objc2::msg_send![&*win, setTintColor: &*color];
                        if let Some(view) = win.downcast_ref::<objc2_ui_kit::UIView>() {
                            retint_existing(view, &color, mtm);
                        }
                    }
                }
            }
        }
        #[allow(deprecated)]
        let windows: Option<
            objc2::rc::Retained<objc2_foundation::NSArray<objc2::runtime::AnyObject>>,
        > = objc2::msg_send![&*app, windows];
        if let Some(win_arr) = windows {
            for win in win_arr.iter() {
                let _: () = objc2::msg_send![&*win, setTintColor: &*color];
                if let Some(view) = win.downcast_ref::<objc2_ui_kit::UIView>() {
                    retint_existing(view, &color, mtm);
                }
            }
        }
        #[allow(deprecated)]
        if let Some(win) = objc2_ui_kit::UIApplication::sharedApplication(mtm).keyWindow() {
            retint_existing(&win, &color, mtm);
        }
    }
}

#[cfg(feature = "uikit")]
unsafe fn retint_existing(
    view: &objc2_ui_kit::UIView,
    color: &objc2_ui_kit::UIColor,
    mtm: objc2::MainThreadMarker,
) {
    let clear = objc2_ui_kit::UIColor::clearColor();
    let obj: &objc2::runtime::AnyObject = view.as_ref();
    sync_auth_container_background(view);
    // Apply accent to native controls themselves, never to the window. This
    // prevents UIKit blue defaults without allowing tint to affect fills.
    let class_name = view.class().name().to_str().unwrap_or("");
    if matches!(
        class_name,
        "UIButton"
            | "UISegmentedControl"
            | "UISlider"
            | "UITextField"
            | "UITextView"
            | "UIDatePicker"
            | "UIPageControl"
            | "UIStepper"
            | "UIActivityIndicatorView"
    ) {
        unsafe { view.setTintColor(Some(color)) };
    }

    if let Some(bar) = obj.downcast_ref::<objc2_ui_kit::UITabBar>() {
        unsafe {
            bar.setTintColor(Some(color));
            bar.setTranslucent(true);
            bar.setBackgroundColor(Some(&clear));

            let tab_appearance_class = objc2::class!(UITabBarAppearance);
            let tab_app: objc2::rc::Retained<objc2::runtime::AnyObject> =
                objc2::msg_send![tab_appearance_class, new];
            let _: () = objc2::msg_send![&*tab_app, configureWithTransparentBackground];
            let _: () = objc2::msg_send![&*tab_app, setBackgroundEffect: None::<&objc2::runtime::AnyObject>];
            let _: () = objc2::msg_send![&*tab_app, setBackgroundColor: &*clear];
            let _: () = objc2::msg_send![&*tab_app, setShadowColor: &*clear];

            let _: () = objc2::msg_send![bar, setStandardAppearance: &*tab_app];
            let _: () = objc2::msg_send![bar, setScrollEdgeAppearance: &*tab_app];
        };
    } else if let Some(bar) = obj.downcast_ref::<objc2_ui_kit::UINavigationBar>() {
        unsafe {
            // Keep native navigation actions in the selected app accent while
            // leaving the window and content backgrounds untouched.
            bar.setTintColor(Some(color));
            let diary_title = crate::res::str::diary_title().format();
            let is_diary = bar.topItem().is_some_and(|item| {
                item.title()
                    .is_some_and(|title| title.to_string() == diary_title)
                    || item.titleView().is_some_and(|view| {
                        view.tag() == 8_417_268
                            || view
                                .downcast_ref::<objc2_ui_kit::UILabel>()
                                .and_then(|label| label.text())
                                .is_some_and(|title| title.to_string() == diary_title)
                    })
            });
            if !is_diary {
                bar.setTranslucent(false);
                let nav_appearance_class = objc2::class!(UINavigationBarAppearance);
                let nav_app: objc2::rc::Retained<objc2::runtime::AnyObject> =
                    objc2::msg_send![nav_appearance_class, new];
                let _: () = objc2::msg_send![&*nav_app, configureWithOpaqueBackground];

                let _: () = objc2::msg_send![bar, setStandardAppearance: &*nav_app];
                let _: () = objc2::msg_send![bar, setScrollEdgeAppearance: &*nav_app];
                let _: () = objc2::msg_send![bar, setCompactAppearance: &*nav_app];
                let _: () = objc2::msg_send![bar, setCompactScrollEdgeAppearance: &*nav_app];
            }
        };
    } else if let Some(sw) = obj.downcast_ref::<objc2_ui_kit::UISwitch>() {
        sw.setOnTintColor(Some(color));
    }

    for sub in view.subviews().iter() {
        unsafe { retint_existing(&sub, color, mtm) };
    }
}

/// Day 0.7.1 gives its root holder and navigation pages a grouped gray
/// background. Authentication content is inset inside those views, so their
/// own color is visible above the navigation bar and below the home indicator.
#[cfg(feature = "uikit")]
pub(crate) fn sync_auth_container_background(view: &objc2_ui_kit::UIView) {
    let Some(state) = crate::app::AppState::get_main() else {
        return;
    };
    let class_name = view.class().name().to_str().unwrap_or("");
    let is_holder = class_name == "DayHolderView";
    let is_page = class_name == "DayNavPageView"
        && view.nextResponder().is_some_and(|responder| {
            responder.class().name().to_bytes() == b"DayPageVC"
        });
    if !is_holder && !is_page {
        return;
    }
    let showing_auth = !state.is_authenticated.get_untracked()
        && !state.pin_lock_active.get_untracked()
        && !state.pin_setup_active.get_untracked();
    let background = if showing_auth {
        if app_dark_theme() {
            objc2_ui_kit::UIColor::blackColor()
        } else {
            objc2_ui_kit::UIColor::whiteColor()
        }
    } else {
        objc2_ui_kit::UIColor::systemGroupedBackgroundColor()
    };
    view.setBackgroundColor(Some(&background));
}

#[cfg(not(feature = "uikit"))]
pub fn apply_platform_tint(_hex: u32) {}

pub fn accent_hex() -> u32 {
    ACCENT_HEX.load(Ordering::Relaxed)
}

/// Effective app theme, honoring an explicit light/dark preference before
/// falling back to the system appearance.
pub fn app_dark_theme() -> bool {
    match day::prefs::get(crate::THEME_KEY).as_deref() {
        Some("light") => false,
        Some("dark") => true,
        _ => day::dark_mode(),
    }
}

pub fn saved_appearance() -> Option<bool> {
    match day::prefs::get(crate::THEME_KEY).as_deref() {
        Some("light") => Some(false),
        Some("dark") => Some(true),
        _ => None,
    }
}

pub fn reapply_saved_appearance() {
    day::set_appearance(saved_appearance());
    apply_platform_tint(accent_hex());
}

pub fn primary() -> Color {
    Color::hex(ACCENT_HEX.load(Ordering::Relaxed))
}

pub const DEFAULT_ACCENT: u32 = 0x3B82F6;

pub const BLUE: u32 = 0x3B82F6;
pub const GREEN: u32 = 0x10B981;
pub const PURPLE: u32 = 0x8B5CF6;
pub const ORANGE: u32 = 0xF97316;
pub const RED: u32 = 0xEF4444;

pub const SECONDARY: Color = Color::hex(0x6B7280);
pub const ACCENT: Color = Color::hex(0xF59E0B);
pub const BG: Color = Color::hex(0xF8FAFC);
pub const CARD: Color = Color::hex(0xFFFFFF);
pub const BORDER: Color = Color::hex(0xE2E8F0);

pub const SUCCESS: Color = Color::hex(0x10B981);
pub const ERROR: Color = Color::hex(0xEF4444);
pub const WARNING: Color = Color::hex(0xF59E0B);
pub const INFO: Color = Color::hex(0x3B82F6);

pub const GRAY_100: Color = Color::hex(0xF1F5F9);
pub const GRAY_200: Color = Color::hex(0xE2E8F0);
pub const GRAY_300: Color = Color::hex(0xCBD5E1);
pub const GRAY_400: Color = Color::hex(0x94A3B8);
pub const GRAY_500: Color = Color::hex(0x64748B);
pub const GRAY_600: Color = Color::hex(0x475569);
pub const GRAY_700: Color = Color::hex(0x334155);
pub const GRAY_800: Color = Color::hex(0x1E293B);
pub const GRAY_900: Color = Color::hex(0x0F172A);
pub const WHITE: Color = Color::hex(0xFFFFFF);

pub const GRADE_EXCELLENT: Color = Color::hex(0x10B981);
pub const GRADE_GOOD: Color = Color::hex(0x3B82F6);
pub const GRADE_SATISFACTORY: Color = Color::hex(0xF59E0B);
pub const GRADE_POOR: Color = Color::hex(0xF97316);
pub const GRADE_FAILING: Color = Color::hex(0xEF4444);

pub const NAV_DIARY: Color = Color::hex(0x3B82F6);
pub const NAV_SCHEDULE: Color = Color::hex(0x10B981);
pub const NAV_TEACHERS: Color = Color::hex(0xF59E0B);
pub const NAV_SETTINGS: Color = Color::hex(0x6B7280);

pub const PRIMARY: Color = Color::hex(0x3B82F6);
