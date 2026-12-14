//! Private lesson-note editing and display for the lesson detail sheet.

use crate::app::AppState;
use crate::res;
use day::prelude::*;

pub(super) fn section(
    state: AppState,
    key: String,
    is_editing: Signal<bool>,
    edit_text: Signal<String>,
) -> impl Piece {
    let save_key = key.clone();
    let save_text = edit_text;
    let save_editing = is_editing;
    let on_save = move || {
        crate::pages::diary::data::save_note(state, &save_key, &save_text.get());
        save_editing.set(false);
        crate::ios::keyboard::dismiss();
    };

    let cancel_key = key.clone();
    let cancel_text = edit_text;
    let cancel_editing = is_editing;
    let on_cancel = move || {
        cancel_text.set(load_note(state, &cancel_key));
        cancel_editing.set(false);
        crate::ios::keyboard::dismiss();
    };

    let delete_edit_key = key.clone();
    let delete_edit_text = edit_text;
    let delete_editing = is_editing;
    let on_delete_edit = move || {
        delete_note(state, &delete_edit_key);
        delete_edit_text.set(String::new());
        delete_editing.set(false);
        crate::ios::keyboard::dismiss();
    };

    let delete_view_key = key.clone();
    let delete_view_text = edit_text;
    let on_delete_view = move || {
        delete_note(state, &delete_view_key);
        delete_view_text.set(String::new());
    };

    let edit_key = key.clone();
    let edit_text_on_start = edit_text;
    let edit_editing = is_editing;
    let on_start_edit = move || {
        edit_text_on_start.set(load_note(state, &edit_key));
        edit_editing.set(true);
    };

    let add_text = edit_text;
    let add_editing = is_editing;
    let on_add = move || {
        add_text.set(String::new());
        add_editing.set(true);
    };

    let has_saved_note = key.clone();
    let note_label_key = key.clone();
    let has_no_note = key.clone();

    column((
        when(
            move || is_editing.get(),
            move || {
                edit_form(
                    state,
                    key.clone(),
                    edit_text,
                    on_save.clone(),
                    on_cancel.clone(),
                    on_delete_edit.clone(),
                )
            },
        ),
        when(
            move || !is_editing.get() && has_note(state, &has_saved_note),
            move || {
                saved_note(
                    state,
                    note_label_key.clone(),
                    on_start_edit.clone(),
                    on_delete_view.clone(),
                )
            },
        ),
        when(
            move || !is_editing.get() && !has_note(state, &has_no_note),
            move || empty_note(state, on_add),
        ),
    ))
    .spacing(6.0)
    .align(HAlign::Leading)
}

fn edit_form(
    state: AppState,
    key: String,
    edit_text: Signal<String>,
    on_save: impl Fn() + Clone + 'static,
    on_cancel: impl Fn() + Clone + 'static,
    on_delete: impl Fn() + Clone + 'static,
) -> impl Piece {
    column((
        note_header(state, res::str::lesson_note(), true),
        text_field(edit_text)
            .placeholder(res::str::lesson_note_placeholder())
            .on_submit(on_save.clone())
            .padding(Insets {
                top: 6.0,
                leading: 0.0,
                bottom: 6.0,
                trailing: 0.0,
            }),
        row((
            button(res::str::lesson_cancel()).action(on_cancel),
            spacer().grow(Dimension::Both),
            when(
                move || has_note(state, &key),
                move || button(res::str::lesson_delete()).action(on_delete.clone()),
            ),
            button(res::str::lesson_save()).prominent().action(on_save),
        ))
        .spacing(8.0)
        .align(VAlign::Center),
    ))
    .spacing(8.0)
    .align(HAlign::Leading)
}

fn saved_note(
    state: AppState,
    key: String,
    on_edit: impl Fn() + Clone + 'static,
    on_delete: impl Fn() + Clone + 'static,
) -> impl Piece {
    column((
        note_header(state, res::str::lesson_your_note(), false),
        label(move || load_note(state, &key)).font(Font::Body),
        row((
            button(res::str::lesson_edit()).action(on_edit),
            button(res::str::lesson_delete()).action(on_delete),
        ))
        .spacing(12.0),
    ))
    .spacing(6.0)
    .align(HAlign::Leading)
}

fn empty_note(state: AppState, on_add: impl Fn() + Clone + 'static) -> impl Piece {
    column((
        note_header(state, res::str::lesson_note(), false),
        button(move || format!("+ {}", res::str::lesson_add_note().format())).action(on_add),
    ))
    .spacing(6.0)
    .align(HAlign::Leading)
}

fn note_header<M>(state: AppState, title: impl IntoText<M>, accent_title: bool) -> impl Piece {
    row((
        vector(crate::res::vectors::kind_note)
            .frame(14.0, 14.0)
            .tint(move || Color::hex(state.accent_color.get())),
        label(title)
            .font(Font::Caption)
            .weight(FontWeight::Semibold)
            .color(move || {
                if accent_title {
                    Color::hex(state.accent_color.get())
                } else {
                    crate::app::preferences::colors::SECONDARY
                }
            }),
        spacer().grow(Dimension::Both),
        label(res::str::lesson_note_private())
            .font(Font::Caption2)
            .secondary(),
    ))
    .spacing(6.0)
    .align(VAlign::Center)
}

fn load_note(state: AppState, key: &str) -> String {
    crate::pages::diary::data::get_note(state, key).unwrap_or_default()
}

fn delete_note(state: AppState, key: &str) {
    crate::pages::diary::data::delete_note(state, key);
}

fn has_note(state: AppState, key: &str) -> bool {
    state
        .lesson_notes
        .with(|notes| notes.get(key).is_some_and(|note| note_has_content(note)))
}

fn note_has_content(note: &str) -> bool {
    !note.trim().is_empty()
}

#[cfg(test)]
mod tests {
    #[test]
    fn whitespace_note_is_treated_as_empty() {
        assert!(!super::note_has_content(" \n\t "));
        assert!(super::note_has_content("remember this"));
    }
}
