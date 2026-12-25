#[cfg(feature = "uikit")]
pub mod ios_impl {
    use crate::ios::nslog;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSObjectProtocol, NSString};
    use objc2_ui_kit::{
        UIImage, UILabel, UINavigationBar, UINavigationController, UITabBar, UITabBarController,
        UITableView, UIView, UIViewController, UIWindowScene,
    };

    pub fn install_auth_menu_icons() {
        use std::sync::{Once, atomic::Ordering};
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            let class = objc2::class!(UIMenu);
            let Some(method) = class.class_method(objc2::sel!(menuWithTitle:children:)) else {
                return;
            };
            AUTH_MENU_ORIGINAL.store(method.implementation() as *mut (), Ordering::Release);
            unsafe {
                method.set_implementation(std::mem::transmute(auth_menu as *const ()));
            }
        });
    }

    static AUTH_MENU_ORIGINAL: std::sync::atomic::AtomicPtr<()> =
        std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

    unsafe extern "C-unwind" fn auth_menu(
        class: *const objc2::runtime::AnyClass,
        selector: objc2::runtime::Sel,
        title: &NSString,
        children: &NSArray<objc2_ui_kit::UIMenuElement>,
    ) -> *mut objc2_ui_kit::UIMenu {
        use objc2_ui_kit::{UIMenu, UIMenuOptions};
        let label = title.to_string();
        let language = matches!(label.as_str(), "Language" | "Язык" | "Мова")
            && children
                .firstObject()
                .is_some_and(|child| child.title().to_string() == "RU · Русский");
        let appearance = matches!(label.as_str(), "Appearance" | "Оформление" | "Афармленне")
            && children.len() == 3
            && children.iter().all(|child| child.image().is_some());
        if (language || appearance)
            && let Some(mtm) = MainThreadMarker::new()
        {
            let icon = if language {
                "globe"
            } else {
                "circle.lefthalf.filled"
            };
            let image = UIImage::systemImageNamed(&NSString::from_str(icon));
            let menu = UIMenu::menuWithTitle_image_identifier_options_children(
                title,
                image.as_deref(),
                None,
                UIMenuOptions::empty(),
                children,
                mtm,
            );
            return Retained::autorelease_return(menu);
        }
        let original: unsafe extern "C-unwind" fn(
            *const objc2::runtime::AnyClass,
            objc2::runtime::Sel,
            &NSString,
            &NSArray<objc2_ui_kit::UIMenuElement>,
        ) -> *mut UIMenu = unsafe {
            std::mem::transmute(AUTH_MENU_ORIGINAL.load(std::sync::atomic::Ordering::Acquire))
        };
        unsafe { original(class, selector, title, children) }
    }

    pub fn bind_settings_page_title(view: &UIView, title: fn() -> String) {
        let weak = objc2::rc::Weak::new(view);
        let update = move || {
            let Some(view) = weak.load() else { return };
            let mut responder = view.nextResponder();
            while let Some(current) = responder {
                if let Some(vc) = current.downcast_ref::<UIViewController>() {
                    let value = NSString::from_str(&title());
                    vc.setTitle(Some(&value));
                    vc.navigationItem().setTitle(Some(&value));
                    break;
                }
                responder = current.nextResponder();
            }
            refresh_settings_tables(&view);
        };
        update();
        day::reactive::watch(move || day::locale().get(), move |_, _| update());
    }

    pub fn bind_auth_page_title(view: &UIView, title: fn() -> String) {
        let weak = objc2::rc::Weak::new(view);
        day::reactive::watch(
            move || day::locale().get(),
            move |_, _| {
                let Some(view) = weak.load() else { return };
                let mut responder = view.nextResponder();
                while let Some(current) = responder {
                    if let Some(vc) = current.downcast_ref::<UIViewController>() {
                        let value = NSString::from_str(&title());
                        vc.setTitle(Some(&value));
                        vc.navigationItem().setTitle(Some(&value));
                        break;
                    }
                    responder = current.nextResponder();
                }
            },
        );
    }

    fn refresh_settings_tables(view: &UIView) {
        if let Some(table) = view.downcast_ref::<objc2_ui_kit::UITableView>() {
            table.reloadData();
        }
        for child in view.subviews().iter() {
            refresh_settings_tables(&child);
        }
    }

    /// Refresh the native shell owned by day-piece-settings.  The piece keeps
    /// its own navigation controller, so the view passed to `uikit` is not
    /// necessarily the view that owns the visible title bar.
    pub fn refresh_settings_navigation() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = objc2_ui_kit::UIApplication::sharedApplication(mtm);
        let scenes = app.connectedScenes();
        let mut scene_count = 0usize;
        let mut window_count = 0usize;
        for scene in scenes.iter() {
            let Some(scene) = scene.downcast_ref::<UIWindowScene>() else {
                continue;
            };
            scene_count += 1;
            let windows = scene.windows();
            for window in windows.iter() {
                window_count += 1;
                refresh_settings_view(&window);
                if let Some(root) = window.rootViewController() {
                    refresh_settings_controller(&root);
                }
            }
        }
        nslog::nslog(&format!(
            "[Locale] UIKit settings refresh: scenes={scene_count} windows={window_count} locale={}",
            day::locale().get_untracked()
        ));
    }

    fn refresh_settings_view(view: &UIView) {
        if let Some(table) = view.downcast_ref::<UITableView>() {
            // The Settings tab is not always embedded in a navigation bar.
            // Reload the native table itself so section header text is asked
            // from the updated localized data source.
            table.reloadData();
            refresh_settings_labels(view);
        }
        if let Some(tab_bar) = view.downcast_ref::<UITabBar>() {
            // Day's tab controller keeps these native items alive when the
            // declarative tree is rebuilt. Update the Settings item itself.
            let items: objc2::rc::Retained<objc2_foundation::NSArray<objc2_ui_kit::UITabBarItem>> =
                unsafe { objc2::msg_send![tab_bar, items] };
            if let Some(item) = items.iter().nth(3) {
                let title = NSString::from_str(&crate::res::str::nav_settings().format());
                item.setTitle(Some(&title));
            }
        }
        if let Some(bar) = view.downcast_ref::<UINavigationBar>() {
            // The visible title belongs to the navigation bar's current item.
            // In a tab-hosted merged stack that item can outlive both the Day
            // page node and the tab controller title, so update it directly.
            if let Some(item) = bar.topItem() {
                let owns_settings_title = item
                    .title()
                    .is_some_and(|t| is_settings_title(&t.to_string()));
                if owns_settings_title {
                    let title = NSString::from_str(&crate::components::header::settings_title());
                    // UIKit may retain the width measured for the previous,
                    // shorter localized title. Clear the item first so the
                    // bar discards that cached measurement, then install the
                    // new title and force a layout pass.
                    item.setTitle(None);
                    item.setTitle(Some(&title));
                    bar.setNeedsLayout();
                    bar.layoutIfNeeded();
                    nslog::nslog(&format!(
                        "[Locale] Updated UINavigationBar.topItem title to {}",
                        title.to_string()
                    ));
                }
                if let Some(title_view) = item.titleView() {
                    refresh_settings_labels(&title_view);
                }
            }
            // UIKit may already have copied the item's title into a private
            // UILabel. Refresh only labels carrying one of our known Settings
            // translations; other page titles are left untouched.
            refresh_settings_labels(bar);

            let mut responder = bar.nextResponder();
            while let Some(current) = responder {
                if let Some(nav) = current.downcast_ref::<UINavigationController>() {
                    if let Some(controller) = nav.topViewController()
                        && (controller
                            .title()
                            .as_deref()
                            .is_some_and(|t| is_settings_title(&t.to_string()))
                            || nav
                                .topViewController()
                                .and_then(|vc| vc.navigationItem().title())
                                .is_some_and(|t| is_settings_title(&t.to_string())))
                    {
                        let title = NSString::from_str(&crate::components::header::settings_title());
                        controller.setTitle(Some(&title));
                        controller.navigationItem().setTitle(Some(&title));
                        if let Some(item) = bar.topItem() {
                            item.setTitle(Some(&title));
                        }
                        if let Some(controller_view) = controller.view() {
                            refresh_settings_tables(&controller_view);
                        }
                    }
                    break;
                }
                responder = current.nextResponder();
            }
        }
        for child in view.subviews().iter() {
            refresh_settings_view(&child);
        }
    }

    /// Walk the controller tree as well as the view tree.  A `UITabBarController`
    /// is a UIViewController, so it is never discoverable by recursively visiting
    /// `UIWindow.subviews()`.  This is the path used by iOS 18's `UITab` API.
    fn refresh_settings_controller(controller: &UIViewController) {
        if let Some(tab_controller) = controller.downcast_ref::<UITabBarController>() {
            refresh_modern_tabs(tab_controller);
        }

        if let Some(view) = controller.view() {
            let current_title = controller.title().map(|t| t.to_string());
            // The Settings page can be a Day navigation shell whose visible
            // content is not a UITableView at this level. Identify it by its
            // existing localized title as well, then retitle both UIKit title
            // slots directly.
            if current_title.as_deref().is_some_and(is_settings_title) {
                let title = NSString::from_str(&crate::components::header::settings_title());
                controller.setTitle(Some(&title));
                controller.navigationItem().setTitle(Some(&title));
            }
            refresh_settings_view(&view);
        }

        for child in controller.childViewControllers().iter() {
            refresh_settings_controller(&child);
        }
        if let Some(presented) = controller.presentedViewController() {
            refresh_settings_controller(&presented);
        }
    }

    fn is_settings_title(value: &str) -> bool {
        matches!(value, "Settings" | "Настройки" | "Налады")
    }

    fn refresh_modern_tabs(controller: &UITabBarController) {
        if !controller.respondsToSelector(objc2::sel!(tabs)) {
            return;
        }
        let tabs = controller.tabs();
        for (index, tab) in tabs.iter().enumerate() {
            let title = tab.title().to_string();
            // OpenSchool's Settings item is the fourth tab. On iOS 18 a
            // provider-backed UITab may not have a view controller yet, and
            // its old title can already be localized, so title-based
            // detection alone misses the real tab. Keep the semantic fallback
            // for future ordering changes, but use the stable declared index.
            let is_settings = index == 4
                || matches!(title.as_str(), "Settings" | "Настройки" | "Налады")
                || tab.viewController().as_ref().is_some_and(|vc| {
                    vc.title().is_some_and(|value| {
                        matches!(
                            value.to_string().as_str(),
                            "Settings" | "Настройки" | "Налады"
                        )
                    }) || vc.view().is_some_and(|view| has_table(&view))
                });
            if !is_settings {
                continue;
            }
            let localized = NSString::from_str(&crate::res::str::nav_settings().format());
            tab.setTitle(&localized);
            if let Some(vc) = tab.viewController() {
                vc.setTitle(Some(&localized));
                vc.navigationItem().setTitle(Some(&localized));
            }
            nslog::nslog(&format!(
                "[Locale] Updated modern UITab title to {}",
                localized.to_string()
            ));
        }
    }

    fn refresh_settings_labels(view: &UIView) {
        if let Some(label) = view.downcast_ref::<UILabel>()
            && let Some(text) = label.text()
        {
            let key = match text.to_string().as_str() {
                "Settings" | "Настройки" | "Налады" => Some("title"),
                "General" | "Основные" | "Асноўныя" => Some("general"),
                "Security" | "Безопасность" | "Бяспека" => Some("security"),
                _ => None,
            };
            if let Some(key) = key {
                let value = match key {
                    "title" => crate::components::header::settings_title(),
                    "general" => crate::res::str::settings_general().format(),
                    "security" => crate::res::str::settings_security().format(),
                    _ => return,
                };
                let value = NSString::from_str(&value);
                label.setText(Some(&value));
                label.invalidateIntrinsicContentSize();
                label.sizeToFit();
                label.setNeedsLayout();
                if let Some(parent) = label.superview() {
                    parent.setNeedsLayout();
                    parent.layoutIfNeeded();
                }
            }
        }
        for child in view.subviews().iter() {
            refresh_settings_labels(&child);
        }
    }

    fn has_table(view: &UIView) -> bool {
        if view.downcast_ref::<UITableView>().is_some() {
            return true;
        }
        view.subviews().iter().any(|child| has_table(&child))
    }
}
