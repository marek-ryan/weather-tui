//! The keybinding cheat sheet: the bindings themselves, the live filter over
//! them, and the arithmetic that lays them out as cards in balanced columns.
//!
//! Structured data rather than a formatted block, so it can be searched, a
//! test can walk it to prove every key the app handles is documented, and the
//! whole sheet fits a normal terminal without scrolling.

/// (keys, what it does). An empty key makes the line prose, which is how a
/// card gets a sentence of explanation before its keys. Prose is stored whole
/// so the card wraps it to whatever width its column ends up with.
pub type Entry = (&'static str, &'static str);

/// A card: a title and the entries under it.
pub type Section = (&'static str, Vec<Entry>);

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
            (
                "",
                "Locations, Hourly and Days take focus in turn; in Hourly, j and k \
                 scroll along the hours.",
            ),
            ("tab / shift-tab", "next / previous pane"),
            ("h / l / \u{2190} / \u{2192}", "previous / next pane"),
            ("j / k / \u{2193} / \u{2191}", "move in the focused pane"),
            ("t / home", "today and the current hour"),
        ],
    ),
    (
        "LOCATIONS",
        &[
            ("", "The main pane, with a compare pane alongside."),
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
            ("j / k / \u{2193} / \u{2191}", "move"),
            ("enter", "switch to it"),
            ("esc / q", "close"),
        ],
    ),
    (
        "ADD A LOCATION  (a)",
        &[
            ("", "Type a place name, Enter searches for it."),
            ("enter", "search, then add the match"),
            ("j / k / \u{2193} / \u{2191}", "pick a match"),
            ("backspace", "edit the query"),
            ("esc", "cancel"),
        ],
    ),
    (
        "DELETE A LOCATION  (d)",
        &[
            (
                "",
                "Only offered while more than one location is configured.",
            ),
            ("y / d / enter", "confirm"),
            ("esc", "cancel, as does any other key"),
        ],
    ),
    (
        "THIS SHEET  (?)",
        &[
            (
                "",
                "One character looks up that exact key; two or more search the text.",
            ),
            ("backspace", "delete a character"),
            ("? / esc", "close"),
        ],
    ),
];

/// Narrowest a card can get before descriptions start wrapping badly.
const CARD_WIDTH: u16 = 46;
const MAX_COLUMNS: usize = 4;

/// Separators that join several keys into one binding.
const SEPARATORS: [&str; 3] = ["/", "+", "\u{b7}"];

/// One laid-out line of a card. Keys are padded to the card's widest.
pub enum CardLine {
    /// A sentence of explanation: no chip, dim.
    Prose(String),
    /// A binding: the key as a raised block, then what it does.
    Binding { chip: String, desc: String },
    /// A description carried onto the next line, already indented under
    /// itself so it never falls back to the left edge.
    Continued(String),
}

/// The individual keys a key string names.
///
/// A separator only splits when it is spaced, so "j / k" is two keys while a
/// bare "/" is a key in its own right and "ctrl+c" is one chord. Splitting on
/// the bare characters made the filter key document itself out of existence.
pub fn key_tokens(keys: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    for part in keys.split(' ') {
        let start = at;
        at += part.len() + 1;
        if part.is_empty() {
            continue;
        }
        let spaced = start > 0 && start + part.len() < keys.len();
        if spaced && SEPARATORS.contains(&part) {
            continue;
        }
        out.push(part);
    }
    out
}

/// Whether a keyed entry survives the filter.
///
/// One character is a key lookup, and a case sensitive one: g and G are
/// different keys, and a case blind lookup showed both whichever you pressed.
/// Two or more is a substring search across the keys and the description.
pub fn matches(query: &str, keys: &str, desc: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    if q.chars().count() == 1 {
        return key_tokens(keys).contains(&q);
    }
    let q = q.to_lowercase();
    keys.to_lowercase().contains(&q) || desc.to_lowercase().contains(&q)
}

/// Whether a prose line survives the filter. Prose has no key to look up, so
/// a single character never keeps it.
pub fn matches_prose(query: &str, text: &str) -> bool {
    let q = query.trim();
    q.chars().count() > 1 && text.to_lowercase().contains(&q.to_lowercase())
}

/// The sections and entries that survive the query, in reading order.
pub fn filtered(query: &str) -> Vec<Section> {
    let query = query.trim();
    let mut kept_sections = Vec::new();
    for (title, entries) in SECTIONS {
        // Naming a section keeps all of it: "panes" should show the card, not
        // the two lines that happen to say the word.
        if query.chars().count() > 1 && title.to_lowercase().contains(&query.to_lowercase()) {
            kept_sections.push((*title, entries.to_vec()));
            continue;
        }
        let kept: Vec<Entry> = entries
            .iter()
            .copied()
            .filter(|(keys, desc)| {
                if keys.is_empty() {
                    query.is_empty() || matches_prose(query, desc)
                } else {
                    matches(query, keys, desc)
                }
            })
            .collect();
        if !kept.is_empty() {
            kept_sections.push((*title, kept));
        }
    }
    kept_sections
}

/// How many keys the sheet documents, or how many the query keeps.
pub fn binding_count(query: &str) -> usize {
    filtered(query)
        .iter()
        .flat_map(|(_, entries)| entries.iter())
        .filter(|(keys, _)| !keys.is_empty())
        .count()
}

/// What to show when the filter matches nothing.
pub fn empty_lines(query: &str) -> Vec<String> {
    let query = query.trim();
    let mut lines = vec![format!("nothing matches \"{query}\"")];
    if query.chars().count() == 1 {
        lines.push(
            "a single character is looked up as a key; type a word to search what keys do".into(),
        );
    }
    lines
}

/// How many card columns fit across a terminal this wide.
pub fn columns_for(width: u16) -> usize {
    ((width / CARD_WIDTH) as usize).clamp(1, MAX_COLUMNS)
}

/// Roughly how tall a card is: its entries plus border, title and margin.
/// Used to balance the deal, before any column has a width to wrap against.
fn weight(entries: &[Entry]) -> usize {
    entries.len() + 3
}

/// Deal the cards into columns, tallest first, each into the shortest column
/// so far, then put every column back into reading order.
///
/// Keeps the columns level, which is what removes the scrolling: dealing in
/// section order instead leaves whichever column drew the long cards
/// overflowing while its neighbour sits half empty.
pub fn distribute(sections: &[Section], count: usize) -> Vec<Vec<Section>> {
    let count = count.max(1);
    let mut columns: Vec<Vec<(usize, Section)>> = vec![Vec::new(); count];
    let mut heights = vec![0usize; count];

    let mut order: Vec<(usize, &Section)> = sections.iter().enumerate().collect();
    order.sort_by_key(|(_, (_, entries))| std::cmp::Reverse(weight(entries)));

    for (index, section) in order {
        let shortest = heights
            .iter()
            .enumerate()
            .min_by_key(|(i, h)| (**h, *i))
            .map(|(i, _)| i)
            .unwrap_or(0);
        heights[shortest] += weight(&section.1);
        columns[shortest].push((index, section.clone()));
    }

    // Columns come back in section order too, so the first card stays top
    // left however the dealing worked out. Empty columns are kept: they hold
    // their width, so filtering down to one card leaves it the size it was
    // rather than stretching it across the screen.
    for column in &mut columns {
        column.sort_by_key(|(index, _)| *index);
    }
    columns.sort_by_key(|column| column.first().map_or(sections.len(), |(i, _)| *i));
    columns
        .into_iter()
        .map(|column| column.into_iter().map(|(_, s)| s).collect())
        .collect()
}

/// One card's body, wrapped to the width it actually got.
///
/// Wrapped here rather than left to `Paragraph`, which cannot hang-indent: a
/// description too long for the column has to continue under itself instead
/// of falling back to the left edge and colliding with the next key.
pub fn card_lines(entries: &[Entry], width: usize) -> Vec<CardLine> {
    // Keys align per card, not across the sheet: one long binding would
    // otherwise indent every other key halfway across the screen.
    let keys_width = entries
        .iter()
        .filter(|(keys, _)| !keys.is_empty())
        .map(|(keys, _)| keys.chars().count())
        .max()
        .unwrap_or(0);
    let indent = keys_width + 4;
    let width = width.max(8);

    let mut lines = Vec::new();
    for (keys, desc) in entries {
        if keys.is_empty() {
            lines.extend(wrap(desc, width).into_iter().map(CardLine::Prose));
            continue;
        }
        let body = wrap(desc, width.saturating_sub(indent).max(8));
        let mut body = body.into_iter();
        lines.push(CardLine::Binding {
            chip: format!(" {keys:<keys_width$} "),
            desc: body.next().unwrap_or_default(),
        });
        lines.extend(body.map(|line| CardLine::Continued(format!("{:indent$}{line}", ""))));
    }
    lines
}

/// How tall a card renders at this width, border included.
pub fn card_height(entries: &[Entry], width: usize) -> u16 {
    card_lines(entries, width).len() as u16 + 2
}

/// Greedy word wrap on character count. Words longer than the width keep
/// their own line rather than being cut in half.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut len = 0;
    for word in text.split_whitespace() {
        let w = word.chars().count();
        if len > 0 && len + 1 + w > width {
            lines.push(std::mem::take(&mut line));
            len = 0;
        }
        if len > 0 {
            line.push(' ');
            len += 1;
        }
        line.push_str(word);
        len += w;
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cards the sheet must show, by name. Walking `SECTIONS` instead
    /// would compare the constant against itself and a deleted card would
    /// slip through green.
    const EXPECTED_CARDS: [&str; 7] = [
        "GLOBAL",
        "PANES",
        "LOCATIONS",
        "GO TO A LOCATION  (g)",
        "ADD A LOCATION  (a)",
        "DELETE A LOCATION  (d)",
        "THIS SHEET  (?)",
    ];

    fn titles(sections: &[Section]) -> Vec<&'static str> {
        sections.iter().map(|(t, _)| *t).collect()
    }

    fn descriptions(sections: &[Section]) -> String {
        sections
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .map(|(keys, desc)| format!("{keys}\t{desc}\n"))
            .collect()
    }

    fn body(entries: &[Entry], width: usize) -> Vec<String> {
        card_lines(entries, width)
            .into_iter()
            .map(|line| match line {
                CardLine::Prose(t) | CardLine::Continued(t) => t,
                CardLine::Binding { chip, desc } => format!("{chip}  {desc}"),
            })
            .collect()
    }

    #[test]
    fn spaced_separators_split_but_a_bare_one_does_not() {
        assert_eq!(key_tokens("j / k"), ["j", "k"]);
        assert_eq!(key_tokens("/"), ["/"]);
        assert_eq!(key_tokens("ctrl+c"), ["ctrl+c"]);
        assert_eq!(key_tokens("? / esc"), ["?", "esc"]);
        assert_eq!(
            key_tokens("j / k / \u{2193} / \u{2191}"),
            ["j", "k", "\u{2193}", "\u{2191}"]
        );
        // Only a separator between two spaces is a separator; leading and
        // trailing ones are keys.
        assert_eq!(key_tokens("/ or ?"), ["/", "or", "?"]);
    }

    #[test]
    fn the_sheet_shows_every_card_it_is_supposed_to() {
        assert_eq!(titles(&filtered("")), EXPECTED_CARDS);
    }

    #[test]
    fn a_single_character_looks_up_a_key() {
        let out = descriptions(&filtered("u"));
        assert!(out.contains("units: metric / imperial"), "{out}");
        // 'u' appears in "today and the current hour" but that is not the key.
        assert!(!out.contains("today and the current hour"), "{out}");
    }

    /// g and G are different keys. A case blind lookup returned both whichever
    /// one you pressed.
    #[test]
    fn a_single_character_lookup_is_case_sensitive() {
        assert!(matches("g", "g", "go to a location"));
        assert!(!matches("G", "g", "go to a location"));
        assert!(descriptions(&filtered("g")).contains("go to a location"));
        assert!(filtered("G").is_empty());
    }

    #[test]
    fn a_longer_search_matches_words_too() {
        let out = descriptions(&filtered("compare"));
        assert!(out.contains("change the compare location"), "{out}");
        assert!(!out.contains("this cheat sheet"), "{out}");
    }

    /// Prose carries half the explanation, so it has to be searchable on its
    /// own even when no key in the card matches.
    #[test]
    fn prose_is_searchable() {
        let hits = filtered("configured");
        assert_eq!(titles(&hits), ["DELETE A LOCATION  (d)"]);
        assert_eq!(hits[0].1.len(), 1);
        assert_eq!(hits[0].1[0].0, "");
        assert_eq!(binding_count("configured"), 0);
    }

    /// Naming a card keeps all of it, not just the lines that say the word.
    #[test]
    fn a_section_title_keeps_its_whole_card() {
        let hits = filtered("panes");
        assert_eq!(titles(&hits), ["PANES"]);
        assert_eq!(hits[0].1.len(), 5);
    }

    #[test]
    fn a_section_with_no_hits_disappears() {
        assert_eq!(titles(&filtered("refresh")), ["GLOBAL"]);
    }

    #[test]
    fn the_count_follows_the_filter() {
        let total = binding_count("");
        assert_eq!(total, 24);
        assert_eq!(binding_count("u"), 1);
        assert_eq!(binding_count("compare"), 2);
        assert_eq!(binding_count("zzzz"), 0);
    }

    #[test]
    fn a_search_with_no_hits_says_so() {
        assert!(filtered("zzzz").is_empty());
        assert_eq!(empty_lines("zzzz"), ["nothing matches \"zzzz\""]);
        // One character is a key lookup, so say so rather than leave the
        // reader thinking the word is missing.
        let single = empty_lines("G");
        assert_eq!(single.len(), 2);
        assert!(single[1].contains("looked up as a key"), "{single:?}");
    }

    #[test]
    fn a_column_is_added_every_card_width_up_to_four() {
        assert_eq!(columns_for(0), 1);
        assert_eq!(columns_for(45), 1);
        assert_eq!(columns_for(46), 1);
        assert_eq!(columns_for(91), 1);
        assert_eq!(columns_for(92), 2);
        assert_eq!(columns_for(100), 2);
        assert_eq!(columns_for(138), 3);
        assert_eq!(columns_for(184), 4);
        assert_eq!(columns_for(200), 4);
        assert_eq!(columns_for(1000), 4);
    }

    #[test]
    fn the_deal_keeps_the_columns_level_and_loses_nothing() {
        let sections = filtered("");
        let tallest = sections
            .iter()
            .map(|(_, e)| weight(e))
            .max()
            .expect("cards to deal");
        for count in 1..=MAX_COLUMNS {
            let columns = distribute(&sections, count);
            assert_eq!(columns.len(), count);

            let mut dealt: Vec<&str> = columns.iter().flatten().map(|(t, _)| *t).collect();
            dealt.sort_unstable();
            let mut expected = EXPECTED_CARDS.to_vec();
            expected.sort_unstable();
            assert_eq!(dealt, expected, "at {count} columns");

            let loads: Vec<usize> = columns
                .iter()
                .map(|c| c.iter().map(|(_, e)| weight(e)).sum())
                .collect();
            let spread = loads.iter().max().unwrap() - loads.iter().min().unwrap();
            assert!(spread <= tallest, "columns {loads:?} at {count} wide apart");
        }
    }

    /// However the dealing works out, reading starts where the eye does.
    #[test]
    fn the_first_card_is_top_left_at_every_column_count() {
        for count in 1..=MAX_COLUMNS {
            let columns = distribute(&filtered(""), count);
            assert_eq!(columns[0][0].0, EXPECTED_CARDS[0], "at {count} columns");
        }
    }

    /// One match must not stretch across the screen, so the empty columns
    /// stay in the layout and hold their width.
    #[test]
    fn filtering_to_one_card_keeps_the_empty_columns() {
        let columns = distribute(&filtered("refresh"), 4);
        assert_eq!(columns.len(), 4);
        assert_eq!(columns[0].len(), 1);
        assert!(columns[1..].iter().all(Vec::is_empty));
    }

    #[test]
    fn a_long_description_continues_under_itself() {
        let entries: Vec<Entry> = vec![
            ("s", "next main location, the old one becomes compare"),
            ("x", "short"),
        ];
        let lines = body(&entries, 30);
        // " s " padded to the widest key, then two spaces.
        let indent = 1 + 1 + 1 + 2;
        assert!(lines.len() > 2, "{lines:?}");
        for line in &lines[1..lines.len() - 1] {
            assert!(
                line.starts_with(&" ".repeat(indent)),
                "continuation fell back to the left edge: {line:?}"
            );
            assert!(!line[indent..].starts_with(' '), "{line:?}");
        }
        assert!(lines.iter().all(|l| l.chars().count() <= 30), "{lines:?}");
    }

    #[test]
    fn prose_wraps_to_the_full_width_with_no_chip() {
        let entries: Vec<Entry> = vec![("", "The main pane, with a compare pane beside it.")];
        let wide = card_lines(&entries, 60);
        assert_eq!(wide.len(), 1);
        assert!(matches!(wide[0], CardLine::Prose(_)));
        assert_eq!(card_lines(&entries, 24).len(), 2);
    }

    #[test]
    fn a_card_is_as_tall_as_its_body_plus_its_border() {
        let (_, entries) = &filtered("")[0];
        assert_eq!(card_height(entries, 40), entries.len() as u16 + 2);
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
                "Left" => Some("\u{2190}".into()),
                "Right" => Some("\u{2192}".into()),
                "Up" => Some("\u{2191}".into()),
                "Down" => Some("\u{2193}".into()),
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
