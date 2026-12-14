//! Search and de-duplication rules for the teachers screen.

use openschool_api::entities::SubjectWithTeacher;
use std::collections::HashSet;

pub(super) fn filter(teachers: &[SubjectWithTeacher], raw_query: &str) -> Vec<SubjectWithTeacher> {
    let query = raw_query.trim().to_lowercase();
    let mut seen = HashSet::new();

    teachers
        .iter()
        .filter(|teacher| matches_query(teacher, &query))
        .filter(|teacher| seen.insert(format!("{}:{}", teacher.subject_title, teacher.teacher)))
        .cloned()
        .collect()
}

fn matches_query(teacher: &SubjectWithTeacher, query: &str) -> bool {
    query.is_empty()
        || teacher.subject_title.to_lowercase().contains(query)
        || teacher.teacher.to_lowercase().contains(query)
        || teacher.level_of_study.to_lowercase().contains(query)
        || teacher
            .group_name
            .as_deref()
            .unwrap_or_default()
            .to_lowercase()
            .contains(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teacher(subject: &str, name: &str, level: &str, group: Option<&str>) -> SubjectWithTeacher {
        SubjectWithTeacher {
            id: format!("subject-{subject}"),
            partition_type: String::new(),
            subject_type: String::new(),
            subject_title: subject.into(),
            level_of_study: level.into(),
            teacher_id: format!("teacher-{name}"),
            teacher: name.into(),
            group_id: String::new(),
            group_name: group.map(str::to_owned),
        }
    }

    #[test]
    fn matches_subject_teacher_level_and_group_without_case_sensitivity() {
        let entries = vec![teacher("Алгебра", "Иванова", "Базовый", Some("10-А"))];
        for query in ["алг", "ИВАН", "баз", "10-а"] {
            assert_eq!(filter(&entries, query).len(), 1, "query: {query}");
        }
        assert!(filter(&entries, "география").is_empty());
    }

    #[test]
    fn trims_queries_and_keeps_one_card_per_subject_and_teacher() {
        let entries = vec![
            teacher("Физика", "Петров", "", None),
            teacher("Физика", "Петров", "", Some("9-Б")),
            teacher("Физика", "Сидоров", "", None),
        ];

        let filtered = filter(&entries, "  физика  ");
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].teacher, "Петров");
        assert_eq!(filtered[1].teacher, "Сидоров");
    }
}
