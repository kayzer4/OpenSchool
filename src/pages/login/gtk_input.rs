use day::reactive::Signal;
use gtk4::prelude::*;
use gtk4::{Entry, EntryIconPosition};

fn entry(node: day::RNode, configure: impl FnOnce(&Entry)) {
    let _ = day_toolkit_gtk::with_native(node, |widget, _| {
        if let Some(entry) = widget.downcast_ref::<Entry>() {
            configure(entry);
        }
    });
}

pub(super) fn username(node: day::RNode) {
    entry(node, |field| {
        field.set_size_request(-1, 44);
        field.set_icon_from_icon_name(EntryIconPosition::Primary, Some("avatar-default-symbolic"));
        field.set_icon_activatable(EntryIconPosition::Primary, false);
    });
}

pub(super) fn password(node: day::RNode, show_password: Signal<bool>) {
    entry(node, move |field| {
        field.set_size_request(-1, 44);
        field.set_icon_from_icon_name(EntryIconPosition::Primary, Some("dialog-password-symbolic"));
        field.set_icon_activatable(EntryIconPosition::Primary, false);
        field.set_icon_from_icon_name(EntryIconPosition::Secondary, Some("view-reveal-symbolic"));
        field.connect_icon_press(move |field, position| {
            if position == EntryIconPosition::Secondary {
                let visible = !show_password.get_untracked();
                show_password.set(visible);
                field.set_icon_from_icon_name(
                    EntryIconPosition::Secondary,
                    Some(if visible {
                        "view-conceal-symbolic"
                    } else {
                        "view-reveal-symbolic"
                    }),
                );
            }
        });
    });
}
