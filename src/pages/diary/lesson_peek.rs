use crate::app::AppState;
use crate::app::format;
use crate::res;
use day::prelude::*;

mod attachments;
mod note;
mod overview;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LessonDetailTarget {
    pub key: String,
    #[serde(default)]
    pub lesson_uuid: String,
    pub subject_title: String,
    pub lesson_number: u32,
    #[serde(default)]
    pub date_str: Option<String>,
    pub start_time: String,
    pub end_time: Option<String>,
    pub topic: Option<String>,
    pub homework: Option<String>,
    pub teacher: Option<String>,
    pub comment: Option<String>,
    pub mark: Option<String>,
    #[serde(default)]
    pub has_attachments: bool,
    #[serde(default)]
    pub is_substitution: bool,
    #[serde(default)]
    pub start_editing_note: bool,
}

impl Route for LessonDetailTarget {
    fn key(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| self.key.clone())
    }
    fn from_key(key: &str) -> Option<Self> {
        serde_json::from_str(key).ok()
    }
}

pub fn open_peek(state: AppState, target: LessonDetailTarget) {
    crate::ios::nslog::nslog("[LessonPeek] open_peek");
    crate::app::preferences::haptics::pop();
    state.active_lesson_peek.set(Some(target));
}

pub fn close_peek(state: AppState) {
    crate::ios::nslog::nslog("[LessonPeek] close_peek");
    crate::ios::keyboard::dismiss();
    state.active_lesson_peek.set(None);
}

pub fn modal(state: AppState) -> impl Piece {
    let min_h = (crate::ios::viewport::get_screen_height() * 0.50).min(460.0);
    crate::components::modal::modal_window(state.active_lesson_peek, min_h, move |target| {
        crate::ios::nslog::nslog("[LessonPeek] build_card");
        build_card(state, target.clone())
    })
}

fn build_card(state: AppState, target: LessonDetailTarget) -> impl Piece {
    let key = target.key.clone();
    let is_editing = Signal::new(target.start_editing_note);
    let edit_text =
        Signal::new(crate::pages::diary::data::get_note(state, &key).unwrap_or_default());

    let time_str = overview::time_range(&target.start_time, target.end_time.as_deref());

    let subject_title = target.subject_title.clone();
    let lesson_num_str = overview::number_label(target.lesson_number);
    let date_display = target.date_str.clone();

    let t_teacher = target.teacher.clone();
    let t_topic = target.topic.clone().filter(|t| !t.trim().is_empty());
    let t_homework = target.homework.clone().filter(|h| !h.trim().is_empty());
    let t_comment = target.comment.clone().filter(|c| !c.trim().is_empty());
    let t_mark = target.mark.clone().filter(|m| !m.trim().is_empty());
    let is_substitution = target.is_substitution;

    column((
        column((
            row((
                column((
                    if is_substitution {
                        row((
                            vector(crate::res::vectors::substitution)
                                .frame(12.0, 12.0)
                                .tint(move || Color::hex(state.accent_color.get())),
                            label(res::str::lesson_substitution())
                                .font(Font::Caption2)
                                .weight(FontWeight::Medium)
                                .color(move || Color::hex(state.accent_color.get())),
                        ))
                        .spacing(4.0)
                        .align(VAlign::Center)
                        .padding(Insets {
                            top: 2.0,
                            leading: 6.0,
                            bottom: 2.0,
                            trailing: 6.0,
                        })
                        .background(move || Color::hex(state.accent_color.get()).with_alpha(0.12))
                        .corner_radius(6.0)
                        .any()
                    } else {
                        spacer().height(0.0).any()
                    },
                    label(subject_title)
                        .font(Font::Title)
                        .bold()
                        .align(TextAlign::Leading),
                    if let Some(ref t_name) = t_teacher.filter(|t| !t.trim().is_empty()) {
                        label(t_name.clone())
                            .font(Font::Subheadline)
                            .weight(FontWeight::Medium)
                            .secondary()
                            .align(TextAlign::Leading)
                            .any()
                    } else {
                        spacer().height(0.0).any()
                    },
                ))
                .spacing(2.0)
                .grow(Dimension::Both),
                if let Some(ref m_val) = t_mark {
                    let m_col = format::grade_color(m_val);
                    column((
                        label(m_val.clone())
                            .font(Font::LargeTitle)
                            .bold()
                            .color(m_col),
                        if let Some(ref c) = t_comment {
                            label(c.clone())
                                .font(Font::Caption2)
                                .secondary()
                                .italic()
                                .any()
                        } else {
                            spacer().height(0.0).any()
                        },
                    ))
                    .spacing(1.0)
                    .align(HAlign::Trailing)
                    .any()
                } else {
                    spacer().width(0.0).any()
                },
            ))
            .align(VAlign::Top),
            row((
                if let Some(ref d_str) = date_display {
                    row((
                        label(d_str.clone()).font(Font::Subheadline).secondary(),
                        label("•").font(Font::Subheadline).secondary(),
                    ))
                    .spacing(5.0)
                    .any()
                } else {
                    spacer().width(0.0).any()
                },
                label(format!("{lesson_num_str} ({time_str})"))
                    .font(Font::Subheadline)
                    .secondary(),
            ))
            .spacing(5.0)
            .align(VAlign::Center),
        ))
        .spacing(6.0)
        .align(HAlign::Leading),
        divider().padding(Insets {
            top: 12.0,
            leading: 0.0,
            bottom: 12.0,
            trailing: 0.0,
        }),
        column((
            column((
                label(res::str::lesson_topic())
                    .font(Font::Caption)
                    .weight(FontWeight::Semibold)
                    .secondary(),
                if let Some(ref top) = t_topic {
                    label(top.clone()).font(Font::Body).any()
                } else {
                    label(res::str::lesson_topic_empty())
                        .font(Font::Body)
                        .secondary()
                        .italic()
                        .any()
                },
            ))
            .spacing(3.0)
            .align(HAlign::Leading),
            column((
                label(res::str::lesson_homework())
                    .font(Font::Caption)
                    .weight(FontWeight::Semibold)
                    .color(move || Color::hex(state.accent_color.get())),
                if let Some(ref hw) = t_homework {
                    label(hw.clone())
                        .font(Font::Body)
                        .weight(FontWeight::Medium)
                        .any()
                } else {
                    label(res::str::lesson_homework_empty())
                        .font(Font::Body)
                        .secondary()
                        .italic()
                        .any()
                },
            ))
            .spacing(3.0)
            .align(HAlign::Leading),
        ))
        .spacing(12.0)
        .align(HAlign::Leading),
        divider().padding(Insets {
            top: 12.0,
            leading: 0.0,
            bottom: 12.0,
            trailing: 0.0,
        }),
        column((
            attachments::materials_section(state, target),
            note::section(state, key, is_editing, edit_text),
        ))
        .spacing(6.0)
        .align(HAlign::Leading),
    ))
    .spacing(0.0)
    .align(HAlign::Leading)
    .padding(Insets {
        top: 8.0,
        leading: 20.0,
        bottom: 24.0,
        trailing: 20.0,
    })
}
