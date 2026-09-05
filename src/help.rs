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
