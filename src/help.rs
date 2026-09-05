//! The keybinding cheat sheet and its live filter.
//!
//! Structured data rather than a formatted block, so it can be searched and a
//! test can walk it to prove every key the app handles is documented.

/// (section, [(keys, what it does)]). An empty key makes the line prose, which
/// is how a pane gets a sentence of explanation before its keys.
pub const SECTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "GLOBAL",
        &[
            ("?", "this cheat sheet"),
            ("r", "refresh every location now"),
            ("u", "units: metric / imperial"),
            ("q / ctrl+c", "quit"),
        ],
    ),
    (
        "PANES",
        &[
            ("", "Locations, Hourly and Days take focus in turn;"),
            ("", "in Hourly, j and k scroll along the hours."),
            ("tab / shift-tab", "next / previous pane"),
            ("h / l / ← / →", "previous / next pane"),
            ("j / k / ↓ / ↑", "move in the focused pane"),
            ("t / home", "today and the current hour"),
        ],
    ),
    (
        "LOCATIONS",
        &[
            ("", "The main pane, with a compare pane beside it."),
            ("s", "next main location, the old one becomes compare"),
            ("x", "change the compare location"),
            ("g", "go to a location"),
            ("a", "add a location"),
            ("d", "delete the current location"),
        ],
    ),
    (
        "GO TO A LOCATION  (g)",
        &[
            ("j / k / ↓ / ↑", "move"),
            ("enter", "switch to it"),
            ("esc / q", "close"),
        ],
    ),
    (
        "ADD A LOCATION  (a)",
        &[
            ("", "Type a place name, Enter searches for it."),
            ("enter", "search, then add the match"),
            ("j / k / ↓ / ↑", "pick a match"),
            ("backspace", "edit the query"),
            ("esc", "cancel"),
        ],
    ),
    (
        "DELETE A LOCATION  (d)",
        &[
            ("", "Only offered while more than one is configured."),
            ("y / d / enter", "confirm"),
            ("esc", "cancel, as does any other key"),
        ],
    ),
    (
        "THIS SHEET  (?)",
        &[
            ("", "One character looks up a key, more searches text."),
            ("↓ / ↑", "scroll"),
            ("pgdn / pgup", "scroll a page"),
            ("backspace", "delete a character"),
            ("esc", "close"),
        ],
    ),
];

/// One rendered line of the sheet. The keys are already padded.
pub enum Row {
    Section(&'static str),
    Entry { keys: String, desc: &'static str },
    Note(String),
    Blank,
}

/// The individual keys a key string names.
///
/// A separator only counts as one when it stands alone, so "j / k" is two keys
/// while a bare "/" is a key in its own right and "ctrl+c" is one chord.
pub fn key_tokens(keys: &str) -> impl Iterator<Item = &str> {
    let lone = keys.split_whitespace().count() == 1;
    keys.split_whitespace()
        .filter(move |t| lone || !(*t == "/" || *t == "+" || *t == "·"))
}

/// Whether an entry survives the filter.
///
/// One character is a key lookup, so `u` finds the units binding rather than
/// every description with a u in it. Two or more is a plain substring search
/// across the keys and the description.
pub fn matches(query: &str, keys: &str, desc: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    if q.chars().count() == 1 {
        return key_tokens(keys).any(|t| t.to_lowercase() == q);
    }
    keys.to_lowercase().contains(&q) || desc.to_lowercase().contains(&q)
}

/// The sheet, filtered to what matches the query.
pub fn sheet(query: &str) -> Vec<Row> {
    let filtering = !query.trim().is_empty();
    let mut rows = Vec::new();

    for (title, entries) in SECTIONS {
        let kept: Vec<_> = entries
            .iter()
            .filter(|(keys, desc)| keys.is_empty() || matches(query, keys, desc))
            .collect();
        // Prose has no key to match on, so a section left with nothing but its
        // prose belongs only in the unfiltered sheet.
        if filtering && !kept.iter().any(|(keys, _)| !keys.is_empty()) {
            continue;
        }
        // Width per section: one long entry would otherwise indent every
        // binding in the sheet halfway across the dialog.
        let width = kept
            .iter()
            .map(|(keys, _)| keys.chars().count())
            .max()
            .unwrap_or(0);

        if !rows.is_empty() {
            rows.push(Row::Blank);
        }
        rows.push(Row::Section(title));
        for (keys, desc) in kept {
            if keys.is_empty() {
                rows.push(Row::Note((*desc).to_string()));
            } else {
                rows.push(Row::Entry {
                    keys: format!("{keys:<width$}"),
                    desc,
                });
            }
        }
    }

    if rows.is_empty() {
        rows.push(Row::Note(format!("nothing matches \"{}\"", query.trim())));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(rows: &[Row]) -> String {
        rows.iter()
            .map(|row| match row {
                Row::Section(t) => format!("{t}\n"),
                Row::Entry { keys, desc } => format!("{keys}  {desc}\n"),
                Row::Note(t) => format!("{t}\n"),
                Row::Blank => "\n".into(),
            })
            .collect()
    }

    #[test]
    fn spaced_separators_split_but_a_bare_one_does_not() {
        assert_eq!(key_tokens("j / k").collect::<Vec<_>>(), ["j", "k"]);
        assert_eq!(key_tokens("/").collect::<Vec<_>>(), ["/"]);
        assert_eq!(key_tokens("ctrl+c").collect::<Vec<_>>(), ["ctrl+c"]);
        assert_eq!(
            key_tokens("j / k / ↓ / ↑").collect::<Vec<_>>(),
            ["j", "k", "↓", "↑"]
        );
    }

    #[test]
    fn a_single_character_looks_up_a_key() {
        let rows = sheet("u");
        let out = text(&rows);
        assert!(out.contains("units: metric / imperial"), "{out}");
        // 'u' appears in "today and the current hour" but that is not the key.
        assert!(!out.contains("today and the current hour"), "{out}");
    }

    #[test]
    fn a_longer_search_matches_words_too() {
        let out = text(&sheet("compare"));
        assert!(out.contains("change the compare location"), "{out}");
        assert!(!out.contains("this cheat sheet"), "{out}");
    }

    #[test]
    fn an_unfiltered_sheet_keeps_every_section_and_its_prose() {
        let out = text(&sheet(""));
        for (title, _) in SECTIONS {
            assert!(out.contains(title), "missing section {title}");
        }
        assert!(out.contains("The main pane, with a compare pane beside it."));
    }

    #[test]
    fn a_search_with_no_hits_says_so() {
        let rows = sheet("zzzz");
        assert_eq!(rows.len(), 1);
        assert!(text(&rows).contains("nothing matches \"zzzz\""));
    }

    #[test]
    fn a_section_with_no_hits_disappears() {
        let out = text(&sheet("refresh"));
        assert!(out.contains("GLOBAL"), "{out}");
        assert!(!out.contains("PANES"), "{out}");
    }

    #[test]
    fn keys_are_padded_per_section_not_across_the_sheet() {
        let rows = sheet("");
        let global = rows
            .iter()
            .find_map(|row| match row {
                Row::Entry { keys, desc } if *desc == "this cheat sheet" => Some(keys),
                _ => None,
            })
            .expect("the ? binding");
        let panes = rows
            .iter()
            .find_map(|row| match row {
                Row::Entry { keys, desc } if *desc == "next / previous pane" => Some(keys),
                _ => None,
            })
            .expect("the tab binding");
        assert_eq!(global.chars().count(), "q / ctrl+c".chars().count());
        assert_eq!(panes.chars().count(), "tab / shift-tab".chars().count());
    }

    /// Every key the app actually handles has to appear in the sheet. An
    /// undocumented key is a key nobody finds.
    #[test]
    fn every_handled_key_is_documented() {
        let documented: Vec<String> = SECTIONS
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .flat_map(|(keys, _)| key_tokens(keys))
            .map(str::to_lowercase)
            .collect();
        let documents = |key: &str| {
            documented
                .iter()
                .any(|t| t == key || t.rsplit('+').next() == Some(key))
        };

        let missing: Vec<String> = handled_keys(include_str!("app.rs"))
            .into_iter()
            .filter(|k| !documents(k))
            .collect();
        assert!(missing.is_empty(), "undocumented keys: {missing:?}");
    }

    /// Pull every `KeyCode` the source matches on out of app.rs. Rust has no
    /// binding table to walk, so the match arms are the declaration.
    fn handled_keys(src: &str) -> Vec<String> {
        // The tests below press keys too; only the real handlers count.
        let src = src.split("#[cfg(test)]").next().unwrap_or(src);
        let mut keys = Vec::new();
        for tail in src.split("KeyCode::").skip(1) {
            let name: String = tail
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let arg = tail[name.len()..].trim_start();
            let key = match name.as_str() {
                // Char(c) binds anything typed; only literals are bindings.
                "Char" => match arg.strip_prefix("('") {
                    Some(rest) => rest.chars().next().map(String::from),
                    None => None,
                },
                "Tab" => Some("tab".into()),
                "BackTab" => Some("shift-tab".into()),
                "Esc" => Some("esc".into()),
                "Enter" => Some("enter".into()),
                "Backspace" => Some("backspace".into()),
                "Left" => Some("←".into()),
                "Right" => Some("→".into()),
                "Up" => Some("↑".into()),
                "Down" => Some("↓".into()),
                "Home" => Some("home".into()),
                "PageUp" => Some("pgup".into()),
                "PageDown" => Some("pgdn".into()),
                _ => None,
            };
            if let Some(k) = key
                && !keys.contains(&k)
            {
                keys.push(k);
            }
        }
        assert!(keys.len() > 10, "the scan found almost nothing: {keys:?}");
        keys
    }
}
