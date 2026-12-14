//! Domain aliases shared by diary loading and mark aggregation.

use std::collections::HashMap;

use openschool_api::entities::DaySchedule;

pub(super) type WeekCache = HashMap<i32, Vec<DaySchedule>>;
pub(super) type Marks = HashMap<String, Vec<f64>>;
