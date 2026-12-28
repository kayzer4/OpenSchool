//! Attachment UI for the lesson detail sheet.

use super::LessonDetailTarget;
use crate::app::AppState;
use crate::res;
use day::prelude::*;

pub(super) fn materials_section(state: AppState, target: LessonDetailTarget) -> impl Piece {
    let attachment_key = if target.lesson_uuid.is_empty() {
        target.key.clone()
    } else {
        target.lesson_uuid.clone()
    };
    let has_attachments = target.has_attachments
        || (!attachment_key.is_empty()
            && state.lesson_attachments.with(|attachments| {
                attachments
                    .get(&attachment_key)
                    .is_some_and(|items| !items.is_empty())
            }));
    let should_show = has_attachments || !target.lesson_uuid.is_empty();

    if should_show && !attachment_key.is_empty() {
        crate::pages::diary::attachments::fetch_attachments_async(state, &attachment_key);
    }

    if !should_show {
        return spacer().height(0.0).any();
    }

    let loading_key = attachment_key.clone();
    let empty_key = attachment_key.clone();
    let list_key = attachment_key;
    column((
        row((
            vector(crate::res::vectors::attachment)
                .frame(14.0, 14.0)
                .tint(move || Color::hex(state.accent_color.get())),
            label(res::str::lesson_materials())
                .font(Font::Caption)
                .weight(FontWeight::Semibold)
                .secondary(),
            spacer().grow(Dimension::Both),
            when(
                move || {
                    state
                        .attachments_loading
                        .with(|loading| loading.contains(&loading_key))
                },
                move || {
                    label(res::str::lesson_loading())
                        .font(Font::Caption2)
                        .secondary()
                },
            ),
        ))
        .spacing(6.0)
        .align(VAlign::Center),
        when(
            move || {
                state.lesson_attachments.with(|attachments| {
                    attachments
                        .get(&empty_key)
                        .is_some_and(|items| items.is_empty())
                }) && !state
                    .attachments_loading
                    .with(|loading| loading.contains(&empty_key))
            },
            move || {
                label(res::str::lesson_materials_empty())
                    .font(Font::Caption)
                    .secondary()
                    .italic()
                    .padding(Insets {
                        top: 2.0,
                        leading: 0.0,
                        bottom: 2.0,
                        trailing: 0.0,
                    })
            },
        ),
        each(
            items(
                move || {
                    state
                        .lesson_attachments
                        .with(|attachments| attachments.get(&list_key).cloned().unwrap_or_default())
                },
                crate::pages::diary::attachments::attachment_identifier,
            ),
            move |slot| attachment_row(state, slot.with(Clone::clone)).any(),
        ),
        divider().padding(Insets {
            top: 10.0,
            leading: 0.0,
            bottom: 10.0,
            trailing: 0.0,
        }),
    ))
    .spacing(6.0)
    .align(HAlign::Leading)
    .any()
}

pub(super) fn attachment_row(
    state: AppState,
    att: crate::pages::diary::attachments::LessonAttachment,
) -> impl Piece {
    let is_link = att.is_link;
    let title_str = att.title.clone();
    let size_str = att.file_size.clone();
    let att_open = att.clone();
    let att_share = att.clone();
    let att_id = crate::pages::diary::attachments::attachment_identifier(&att);

    row((
        if is_link {
            label("🔗").font(Font::Headline).any()
        } else {
            vector(crate::res::vectors::attachment)
                .frame(16.0, 16.0)
                .tint(move || Color::hex(state.accent_color.get()))
                .any()
        },
        column((
            label(title_str)
                .font(Font::Subheadline)
                .weight(FontWeight::Medium)
                .grow(Dimension::Both),
            if let Some(sz) = size_str {
                label(sz).font(Font::Caption2).secondary().any()
            } else if is_link {
                label(res::str::lesson_external_link())
                    .font(Font::Caption2)
                    .secondary()
                    .any()
            } else {
                spacer().height(0.0).any()
            },
        ))
        .spacing(1.0)
        .grow(Dimension::Both),
        if is_link {
            let link_pressed = Signal::new(false);
            let link_setter = link_pressed.setter();
            let link_fn_action = {
                move || {
                    crate::app::preferences::haptics::tick();
                    link_setter.set(true);
                    day::reactive::on_main_delayed(150, move || {
                        link_setter.set(false);
                    });
                    crate::pages::diary::attachments::open_or_preview_attachment(state, &att_open);
                }
            };
            let lp_bg = link_pressed;
            let lp_tint = link_pressed;
            vector(crate::res::vectors::external_link)
                .frame(18.0, 18.0)
                .tint(move || {
                    if lp_tint.get() {
                        Color::hex(state.accent_color.get())
                    } else {
                        Color::hex(state.accent_color.get()).with_alpha(0.85)
                    }
                })
                .padding(6.0)
                .background(move || {
                    if lp_bg.get() {
                        Color::hex(state.accent_color.get()).with_alpha(0.20)
                    } else {
                        Color::rgba(0.0, 0.0, 0.0, 0.0)
                    }
                })
                .corner_radius(6.0)
                .on_tap(link_fn_action)
                .any()
        } else {
            let id_check = att_id.clone();
            let view_pressed = Signal::new(false);
            let view_setter = view_pressed.setter();
            let open_fn_action = {
                move || {
                    crate::app::preferences::haptics::tick();
                    view_setter.set(true);
                    day::reactive::on_main_delayed(150, move || {
                        view_setter.set(false);
                    });
                    crate::pages::diary::attachments::open_or_preview_attachment(state, &att_open);
                }
            };
            let vp_bg = view_pressed;
            let vp_tint = view_pressed;

            let share_pressed = Signal::new(false);
            let share_setter = share_pressed.setter();
            let share_fn_action = {
                move || {
                    crate::app::preferences::haptics::tick();
                    share_setter.set(true);
                    day::reactive::on_main_delayed(150, move || {
                        share_setter.set(false);
                    });
                    crate::pages::diary::attachments::share_attachment(state, &att_share);
                }
            };
            let sp_bg = share_pressed;
            let sp_tint = share_pressed;

            column((
                zstack((when(
                    move || state.downloading_files.with(|s| s.contains(&id_check)),
                    move || crate::components::spinner::render(state, 16.0).any(),
                )
                .otherwise(move || {
                    let tint_p = vp_tint;
                    vector(crate::res::vectors::eye)
                        .frame(18.0, 18.0)
                        .tint(move || {
                            if tint_p.get() {
                                Color::hex(state.accent_color.get())
                            } else {
                                Color::hex(state.accent_color.get()).with_alpha(0.85)
                            }
                        })
                        .any()
                }),))
                .padding(Insets {
                    top: 4.0,
                    leading: 6.0,
                    bottom: 2.0,
                    trailing: 6.0,
                })
                .background(move || {
                    if vp_bg.get() {
                        Color::hex(state.accent_color.get()).with_alpha(0.20)
                    } else {
                        Color::rgba(0.0, 0.0, 0.0, 0.0)
                    }
                })
                .corner_radius(6.0)
                .on_tap(open_fn_action),
                vector(crate::res::vectors::download)
                    .frame(18.0, 18.0)
                    .tint(move || {
                        if sp_tint.get() {
                            Color::hex(state.accent_color.get())
                        } else {
                            Color::hex(state.accent_color.get()).with_alpha(0.85)
                        }
                    })
                    .padding(Insets {
                        top: 2.0,
                        leading: 6.0,
                        bottom: 4.0,
                        trailing: 6.0,
                    })
                    .background(move || {
                        if sp_bg.get() {
                            Color::hex(state.accent_color.get()).with_alpha(0.20)
                        } else {
                            Color::rgba(0.0, 0.0, 0.0, 0.0)
                        }
                    })
                    .corner_radius(6.0)
                    .on_tap(share_fn_action),
            ))
            .spacing(0.0)
            .align(HAlign::Center)
            .any()
        },
    ))
    .spacing(10.0)
    .align(VAlign::Center)
    .padding(Insets {
        top: 6.0,
        leading: 8.0,
        bottom: 6.0,
        trailing: 8.0,
    })
    .background(move || {
        if crate::app::preferences::colors::app_dark_theme() {
            Color::rgba(1.0, 1.0, 1.0, 0.05)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.03)
        }
    })
    .corner_radius(8.0)
}
