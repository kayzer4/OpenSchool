use crate::app::data::credentials as secure;
use crate::ios::nslog;
use day::prelude::*;
use openschool_api::entities::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnStatus {
    Idle,
    Connecting,
    Connected,
    Offline,
    Error,
}

pub type FinalMarks = std::collections::HashMap<String, std::collections::HashMap<String, String>>;
pub type SubjectMarks = std::collections::HashMap<String, Vec<f64>>;
pub type YearQuarterData = Vec<(String, SubjectMarks)>;

/// `AppState::current_quarter` stores `0..=3` for quarters I..IV and
/// [`YEAR_QUARTER`] for the year-totals period. The sentinel is named so pager
/// and diary code stops comparing against a bare `4`.
pub const FIRST_QUARTER: usize = 0;
pub const LAST_QUARTER: usize = 3;
pub const YEAR_QUARTER: usize = 4;

const TOKEN_KEY: &str = "auth.token";
const FULL_NAME_KEY: &str = "auth.full_name";
const SCHOOL_NAME_KEY: &str = "auth.school_name";

#[derive(Clone, Copy)]
pub struct AppState {
    pub is_authenticated: Signal<bool>,
    pub loading: Signal<bool>,
    pub error_msg: Signal<String>,
    pub remember_me: Signal<bool>,
    pub biometric_ok: Signal<bool>,

    pub pin_lock_active: Signal<bool>,
    pub pin_setup_active: Signal<bool>,
    pub pin_input: Signal<String>,
    pub pin_error: Signal<bool>,

    pub full_name: Signal<String>,
    pub school_name: Signal<String>,
    pub class_label: Signal<String>,
    pub is_graduating: Signal<bool>,
    pub is_parent: Signal<bool>,
    pub parent_children: Signal<Vec<StudentForParent>>,
    pub active_child_index: Signal<usize>,
    pub setup_new_password_active: Signal<bool>,
    pub setup_temp_password_data: Signal<Option<(String, String, String)>>,

    pub accent_color: Signal<u32>,
    pub current_section: Signal<crate::Section>,
    pub settings_tab: Signal<usize>,
    /// Bumps after a full-screen PIN setup so UIKit rebuilds the native tab
    /// bar instead of reusing a stale empty host.
    pub tabs_revision: Signal<u64>,

    pub lessons: Signal<Vec<DaySchedule>>,
    pub lessons_loading: Signal<bool>,
    pub current_week: Signal<String>,
    pub all_weeks: Signal<Vec<WeekActivity>>,
    pub time_activities: Signal<Vec<TimeActivity>>,
    pub week_quarters: Signal<Vec<Option<usize>>>,
    pub current_week_index: Signal<i32>,
    pub week_cache: Signal<std::collections::HashMap<i32, Vec<DaySchedule>>>,
    pub all_marks: Signal<Vec<(String, f64)>>,
    pub loaded_mark_weeks: Signal<std::collections::HashSet<String>>,
    pub current_quarter: Signal<usize>,
    pub quarter_marks: Signal<std::collections::HashMap<String, Vec<f64>>>,
    pub final_marks: Signal<FinalMarks>,
    pub marks_loading: Signal<bool>,
    pub year_quarter_data: Signal<YearQuarterData>,

    pub quarter_all_marks: Signal<Vec<std::collections::HashMap<String, Vec<f64>>>>,

    pub bell_times: Signal<Vec<BellTime>>,
    pub timetable_days: Signal<Vec<TimetableDay>>,
    pub schedule_loading: Signal<bool>,
    pub schedule_day: Signal<u32>,

    pub log_version: Signal<u64>,

    pub subjects_teachers: Signal<Vec<SubjectWithTeacher>>,
    pub teachers_loading: Signal<bool>,

    pub conn_status: Signal<ConnStatus>,
    pub show_network_modal: Signal<Option<String>>,
    pub notice: Signal<Option<crate::components::notice::Notice>>,
    pub notice_route: Signal<Option<String>>,

    pub lesson_notes: Signal<std::collections::HashMap<String, String>>,
    pub lesson_attachments: Signal<
        std::collections::HashMap<String, Vec<crate::pages::diary::attachments::LessonAttachment>>,
    >,
    pub attachments_loading: Signal<std::collections::HashSet<String>>,
    pub downloading_files: Signal<std::collections::HashSet<String>>,
    pub active_lesson_peek: Signal<Option<crate::pages::diary::lesson_peek::LessonDetailTarget>>,

    pub keyboard_height: Signal<f64>,
}

impl Ambient for AppState {
    fn create() -> Self {
        nslog::nslog("[App] AppState::create()");
        let has_token = secure::load(TOKEN_KEY).is_some();
        let _ = crate::pages::login::auth::ensure_account_id();
        crate::app::data::cache::migrate_legacy_notes();

        let remember = secure::load("auth.remember_me")
            .map(|v| v == "true")
            .unwrap_or(false);

        let accent = day::prefs::get("app.accent_color")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(crate::app::preferences::colors::DEFAULT_ACCENT);

        let biometric_lock = has_token
            && crate::pages::pin::biometric::is_available()
            && crate::pages::pin::biometric::is_enabled();

        let pin_lock = has_token && crate::pages::pin::security::is_enabled();
        let lock_active = biometric_lock || pin_lock;

        let state = Self {
            is_authenticated: Signal::new(has_token && !lock_active),
            loading: Signal::new(false),
            error_msg: Signal::new(String::new()),
            remember_me: Signal::new(remember),
            biometric_ok: Signal::new(false),
            pin_lock_active: Signal::new(pin_lock),
            pin_setup_active: Signal::new(false),
            pin_input: Signal::new(String::new()),
            pin_error: Signal::new(false),
            full_name: Signal::new(secure::load(FULL_NAME_KEY).unwrap_or_default()),
            school_name: Signal::new(secure::load(SCHOOL_NAME_KEY).unwrap_or_default()),
            class_label: Signal::new(String::new()),
            is_graduating: Signal::new(false),
            is_parent: Signal::new(false),
            parent_children: Signal::new(Vec::new()),
            active_child_index: Signal::new(0),
            setup_new_password_active: Signal::new(false),
            setup_temp_password_data: Signal::new(None),
            accent_color: Signal::new(accent),
            current_section: Signal::new(crate::Section::Diary),
            settings_tab: Signal::new(0),
            tabs_revision: Signal::new(0),
            lessons: Signal::new(Vec::new()),
            lessons_loading: Signal::new(false),
            current_week: Signal::new(String::new()),
            all_weeks: Signal::new(Vec::new()),
            time_activities: Signal::new(Vec::new()),
            week_quarters: Signal::new(Vec::new()),
            current_week_index: Signal::new(0),
            week_cache: Signal::new(std::collections::HashMap::new()),
            all_marks: Signal::new(Vec::new()),
            loaded_mark_weeks: Signal::new(std::collections::HashSet::new()),
            current_quarter: Signal::new(0),
            quarter_marks: Signal::new(std::collections::HashMap::new()),
            final_marks: Signal::new(FinalMarks::new()),
            marks_loading: Signal::new(false),
            year_quarter_data: Signal::new(Vec::new()),
            quarter_all_marks: Signal::new(Vec::new()),
            bell_times: Signal::new(Vec::new()),
            timetable_days: Signal::new(Vec::new()),
            schedule_loading: Signal::new(false),
            schedule_day: Signal::new(crate::app::format::today_dow()),
            subjects_teachers: Signal::new(Vec::new()),
            teachers_loading: Signal::new(false),
            conn_status: Signal::new(ConnStatus::Idle),
            show_network_modal: Signal::new(None),
            notice: Signal::new(None),
            notice_route: Signal::new(None),
            log_version: Signal::new(0u64),
            lesson_notes: Signal::new(crate::pages::diary::data::load_notes_map()),
            lesson_attachments: Signal::new(std::collections::HashMap::new()),
            attachments_loading: Signal::new(std::collections::HashSet::new()),
            downloading_files: Signal::new(std::collections::HashSet::new()),
            active_lesson_peek: Signal::new(None),
            keyboard_height: Signal::new(0.0),
        };

        state.register_main();

        if biometric_lock {
            nslog::nslog("[App] Biometric lock active, waiting for Face ID");
        } else if pin_lock {
            nslog::nslog("[App] PIN lock active, waiting for PIN");
        }
        state
    }
}

thread_local! {
    static MAIN_APP_STATE: std::cell::Cell<Option<AppState>> = const { std::cell::Cell::new(None) };
}

impl AppState {
    pub fn register_main(self) {
        MAIN_APP_STATE.with(|c| c.set(Some(self)));
    }

    pub fn get_main() -> Option<AppState> {
        MAIN_APP_STATE.with(|c| c.get())
    }
}
