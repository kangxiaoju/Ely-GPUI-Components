#[cfg(test)]
mod canvas_tests;
mod de;
mod en;
mod es;
mod fr;
mod he;
mod ja;
mod ko;
mod vi;
mod zh_cn;
mod zh_tw;

/// Ely's table per locale; en-GB reads the English one.
const TABLES: [(&str, &[(&str, &str)]); 11] = [
    ("en-US", en::TABLE),
    ("en-GB", en::TABLE),
    ("es-ES", es::TABLE),
    ("de-DE", de::TABLE),
    ("fr-FR", fr::TABLE),
    ("ja-JP", ja::TABLE),
    ("ko-KR", ko::TABLE),
    ("vi-VN", vi::TABLE),
    ("zh-CN", zh_cn::TABLE),
    ("zh-TW", zh_tw::TABLE),
    ("he-IL", he::TABLE),
];

/// Ely's message for `key` in `locale`; missing ones fail.
pub(crate) fn builtin(locale: &str, key: &str) -> &'static str {
    (TABLES.iter())
        .filter(|(tag, _)| *tag == locale)
        .flat_map(|(_, table)| table.iter())
        .find_map(|(k, v)| (*k == key).then_some(*v))
        .unwrap_or_else(|| panic!("no builtin message {key:?} in {locale}"))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashSet};

    use super::{TABLES, en};
    use crate::i18n::LOCALES;

    #[test]
    fn every_locale_resolves_email_editor_messages() {
        for locale in LOCALES {
            for key in [
                "email.apply",
                "email.bold",
                "email.body",
                "email.bullet",
                "email.cancel",
                "email.center",
                "email.clear",
                "email.code",
                "email.color",
                "email.column_add",
                "email.column_delete",
                "email.font",
                "email.image",
                "email.image.align",
                "email.image.alt",
                "email.image.delete",
                "email.image.height",
                "email.image.invalid_size",
                "email.image.properties",
                "email.image.replace",
                "email.image.unavailable",
                "email.image.width",
                "email.indent",
                "email.insert",
                "email.invalid_size",
                "email.italic",
                "email.justify",
                "email.left",
                "email.link",
                "email.merge",
                "email.mixed",
                "email.more",
                "email.normal",
                "email.numbered",
                "email.outdent",
                "email.paragraph",
                "email.quote",
                "email.readonly",
                "email.redo",
                "email.reset",
                "email.right",
                "email.row_add",
                "email.row_delete",
                "email.rule",
                "email.size",
                "email.stale",
                "email.strike",
                "email.table",
                "email.task",
                "email.underline",
                "email.undo",
                "email.unmerge",
            ] {
                assert!(!super::builtin(locale.tag, key).is_empty(), "{} {key}", locale.tag);
            }
        }
    }

    #[test]
    fn markdown_picture_states_resolve_in_every_locale() {
        for locale in LOCALES {
            for key in ["markdown.picture.loading", "markdown.picture.web", "markdown.picture.folder"] {
                assert!(!super::builtin(locale.tag, key).is_empty(), "{} {key}", locale.tag);
            }
        }
    }

    fn arguments(message: &str) -> BTreeSet<&str> {
        message
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
            .collect()
    }

    #[test]
    fn every_declared_locale_has_a_table() {
        for locale in LOCALES {
            assert!(
                TABLES.iter().any(|(tag, _)| *tag == locale.tag),
                "no table for {}",
                locale.tag
            );
        }
        assert_eq!(TABLES.len(), LOCALES.len());
    }

    #[test]
    fn every_locale_resolves_calendar_startup_messages() {
        for locale in LOCALES {
            for key in [
                "calendar.title",
                "calendar.monthday",
                "calendar.more",
                "calendar.count",
                "calendar.interval",
                "calendar.repeat",
                "calendar.reminder",
                "calendar.today",
                "calendar.month.previous",
                "calendar.month.next",
                "calendar.year.previous",
                "calendar.year.next",
                "calendar.week.previous",
                "calendar.week.next",
                "calendar.day.previous",
                "calendar.day.next",
            ] {
                assert!(
                    !super::builtin(locale.tag, key).is_empty(),
                    "{} {key}",
                    locale.tag
                );
            }
            for weekday in ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] {
                let key = format!("calendar.weekday.{weekday}");
                assert!(
                    !super::builtin(locale.tag, &key).is_empty(),
                    "{} {key}",
                    locale.tag
                );
            }
            for month in 1..=12 {
                for prefix in ["calendar.month", "calendar.short_month"] {
                    let key = format!("{prefix}.{month}");
                    assert!(
                        !super::builtin(locale.tag, &key).is_empty(),
                        "{} {key}",
                        locale.tag
                    );
                }
            }
        }
    }

    #[test]
    fn every_table_holds_every_key_and_asks_only_given_arguments() {
        let english: HashSet<&str> = en::TABLE.iter().map(|(key, _)| *key).collect();
        assert_eq!(english.len(), en::TABLE.len(), "en repeats a key");
        for (tag, table) in TABLES {
            let keys: HashSet<&str> = table.iter().map(|(key, _)| *key).collect();
            assert_eq!(keys.len(), table.len(), "{tag} repeats a key");
            let mut missing: Vec<_> = english.difference(&keys).collect();
            let mut extra: Vec<_> = keys.difference(&english).collect();
            missing.sort();
            extra.sort();
            assert!(missing.is_empty(), "{tag} misses {missing:?}");
            assert!(extra.is_empty(), "{tag} has {extra:?}, which en lacks");
            for (key, message) in table.iter() {
                let given: BTreeSet<&str> = arguments(super::builtin("en-US", key))
                    .union(&arguments(super::builtin("zh-CN", key)))
                    .copied()
                    .collect();
                let asked = arguments(message);
                assert!(
                    asked.is_subset(&given),
                    "{tag} {key} asks for {asked:?}; callers give {given:?}"
                );
            }
        }
    }
}
