//! A full-row, native UIKit menu used by Settings choice rows.
//!
//! Day's stock picker is intentionally a compact trailing button. Settings
//! choices need the Telegram-like behaviour instead: the entire row, icon
//! included, is the menu's target while the selected value remains ordinary
//! row content.

use day::prelude::*;

pub fn attach(piece: impl Piece, selected: Signal<usize>, options: Vec<String>) -> AnyPiece {
    use day_uikit::UiKitExt;

    piece
        .uikit(move |view, _class, mtm| native::install(view, mtm, selected, options))
        .any()
}

mod native {
    use super::*;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSString};
    use objc2_ui_kit::{
        UIButton, UIButtonType, UIControlState, UIMenu, UIMenuElement, UIMenuElementState,
        UIView, UIViewAutoresizing,
    };

    pub fn install(view: &UIView, mtm: objc2::MainThreadMarker, selected: Signal<usize>, options: Vec<String>) {
        let button = UIButton::buttonWithType(UIButtonType::System, mtm);
        // `rows::custom` puts the Day view into a UITableViewCell content
        // view. Explicitly opting both levels into interaction prevents the
        // table cell's passive custom-content configuration from swallowing
        // the button's primary-menu touch.
        view.setUserInteractionEnabled(true);
        button.setUserInteractionEnabled(true);
        button.setEnabled(true);
        button.setFrame(view.bounds());
        button.setAutoresizingMask(
            UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
        );
        button.setShowsMenuAsPrimaryAction(true);
        button.setTitle_forState(None, UIControlState::Normal);

        button.setMenu(Some(&menu(mtm, selected, &options)));
        view.addSubview(&button);
        view.bringSubviewToFront(&button);

        // A UIMenu is a snapshot. Refresh only that snapshot when the choice
        // changes; rebuilding the entire Day row caused its icon and title to
        // jump during menu dismissal.
        let menu_button = objc2::rc::Weak::new(&*button);
        day::reactive::watch(
            move || selected.get(),
            move |_choice, old| {
                if old.is_some() && let Some(button) = menu_button.load() {
                    button.setMenu(Some(&menu(mtm, selected, &options)));
                }
            },
        );
    }

    fn menu(
        mtm: objc2::MainThreadMarker,
        selected: Signal<usize>,
        options: &[String],
    ) -> Retained<UIMenu> {
        let mut entries = Vec::with_capacity(options.len());
        for (index, title) in options.iter().enumerate() {
            let selection = selected;
            let handler = RcBlock::new(move |_action: core::ptr::NonNull<objc2_ui_kit::UIAction>| {
                selection.set(index);
            });
            let action = unsafe {
                objc2_ui_kit::UIAction::actionWithTitle_image_identifier_handler(
                    &NSString::from_str(title),
                    None,
                    None,
                    RcBlock::as_ptr(&handler),
                    mtm,
                )
            };
            if index == selected.get_untracked() {
                action.setState(UIMenuElementState::On);
            }
            entries.push(Retained::from(
                <objc2_ui_kit::UIAction as AsRef<UIMenuElement>>::as_ref(&action),
            ));
        }
        let entries = NSArray::from_retained_slice(&entries);
        UIMenu::menuWithTitle_children(&NSString::from_str(""), &entries, mtm)
    }
}
