use crate::search::{File, Query};

use my_ui::{Document, UnicodeWidthStr};

use std::fmt::Display;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Index {
    paths: Vec<PathBuf>,
    items: Vec<Item>,
    pub selected: Option<usize>,
}

struct Item {
    start: usize,
    target: usize,
    path: Option<usize>,
    row: Option<u64>,
    numbers: Vec<(usize, String, LineKind)>,
}

enum LineKind {
    Context,
    Matched,
    EmptyMatch,
}

pub(super) enum Movement {
    Next,
    Previous,
    First,
    Last,
}

pub(super) struct Move<'a> {
    pub(super) index: usize,
    pub(super) target: usize,
    pub(super) doc: Document<'a>,
}

impl Index {
    pub(super) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(super) fn location(&self, row: usize) -> Option<(&str, Option<u64>)> {
        let item = self.items.get(self.current(row)?)?;
        let path = self.paths.get(item.path?)?.to_str()?;
        Some((path, item.row))
    }

    pub(super) fn movement(&self, movement: Movement, row: usize) -> Option<Move<'_>> {
        let index = self.destination(movement, row)?;
        let item = self.items.get(index)?;
        let mut doc = Document::default();
        if let Some(old) = self.selected.and_then(|idx| self.items.get(idx)) {
            old.numbers(&mut doc, false);
        }
        item.numbers(&mut doc, true);

        Some(Move {
            index,
            target: item.target,
            doc,
        })
    }

    pub(super) fn initialize<'a>(&'a self, doc: &mut Document<'a>) {
        for (i, item) in self.items.iter().enumerate() {
            item.numbers(doc, i == 0);
        }
    }

    pub(super) fn initial_target(&self) -> Option<usize> {
        if self.selected.is_some() {
            return None;
        }
        self.items.first().map(|item| item.target)
    }

    fn current(&self, row: usize) -> Option<usize> {
        self.items
            .partition_point(|item| item.start < row)
            .checked_sub(1)
    }

    fn destination(&self, movement: Movement, row: usize) -> Option<usize> {
        let idx = match movement {
            Movement::Next => self.items.partition_point(|item| item.start < row),
            Movement::Previous => self.current(row)?.checked_sub(1)?,
            Movement::First => 0,
            Movement::Last => self.items.len().checked_sub(1)?,
        };
        (idx < self.items.len()).then_some(idx)
    }
}

impl Item {
    fn new(doc: &mut Document<'_>, width: usize, path: Option<usize>) -> Self {
        let start = doc.push("");
        doc.text(start, 0, "─".repeat(width), "RgFancySeparator", "inline");
        Self {
            start,
            target: start.saturating_add(2),
            path,
            row: None,
            numbers: Vec::new(),
        }
    }

    fn numbers<'a>(&'a self, doc: &mut Document<'a>, focused: bool) {
        for (line, text, kind) in &self.numbers {
            let group = if focused {
                "RgFancyFocusLineNr"
            } else if matches!(kind, LineKind::Context) {
                "RgFancyLineNr"
            } else {
                "RgFancyCursorLineNr"
            };
            let id = line.saturating_add(1);
            let number = (text.as_str(), group);
            match kind {
                LineKind::Context => doc.prefix(*line, id, [number, ("  ", "RgFancyEmpty")]),
                LineKind::Matched | LineKind::EmptyMatch => {
                    let tick = if matches!(kind, LineKind::EmptyMatch) {
                        ""
                    } else {
                        ""
                    };
                    doc.prefix(
                        *line,
                        id,
                        [number, (" ", "RgFancyEmpty"), (tick, "RgFancyMatchedTick")],
                    );
                }
            }
        }
    }
}

pub fn input() -> Document<'static> {
    let mut doc = Document::default();
    for (value, label) in [(".", "Path"), ("", "Pattern"), ("", "Glob (whitelist)")] {
        let row = doc.push(value);
        doc.text(
            row,
            0,
            format!("  {label:16}  "),
            "RgFancyInputHint",
            "inline",
        );
    }
    doc.below(
        2,
        "      Space separated glob, defaults to !**/.git",
        "RgFancyInputHintNotice",
    );
    doc
}

pub(super) fn initial() -> Document<'static> {
    header(None, 0, 0, 1)
}

pub(super) fn searching(query: &Query) -> Document<'static> {
    const STATUS: &str = "Searching ...";
    header(Some(query), STATUS, STATUS, STATUS.len())
}

fn header(
    query: Option<&Query>,
    matches: impl Display,
    errors: impl Display,
    columns: usize,
) -> Document<'static> {
    let (path, pattern, glob) = query
        .map(|q| (q.path.as_str(), q.pattern.as_str(), q.globs.as_str()))
        .unwrap_or_default();
    let glob = if glob.trim().is_empty() {
        "(default)"
    } else {
        glob
    };
    let width = columns
        .max(path.width())
        .max(pattern.width())
        .max(glob.width())
        .saturating_add(15);

    let mut doc = Document::default();
    for line in [
        String::from(" Grep summary"),
        format!("     #matches  {matches:>columns$}"),
        format!("     #errors   {errors:>columns$}"),
        format!("   {}", "─".repeat(width)),
        format!("    󰍎 Path      {path}"),
        format!("    󰑑 Pattern   {pattern}"),
        format!("     Glob      {glob}"),
    ] {
        doc.push(line);
    }
    doc.highlight_lines(0..doc.lines.len(), "RgFancyHeader");
    doc
}

fn label(doc: &mut Document<'_>, path: &Path, cwd: &Path) -> usize {
    // Preserve the user's leading "./", which Path::strip_prefix() normalizes away.
    let path = path.to_string_lossy();
    let cwd = cwd.to_string_lossy();
    let line = path
        .strip_prefix(cwd.trim_end_matches('/'))
        .and_then(|relative| relative.strip_prefix('/'))
        .unwrap_or(&path)
        .replace('\n', "⏎");
    doc.highlight(doc.lines.len(), 0..line.len(), "RgFancyPath");
    let row = doc.push(line);
    doc.text(row, 0, "  ", "RgFancyPath", "inline");
    row
}

fn matches<'a>(
    doc: &mut Document<'a>,
    index: &mut Index,
    path: usize,
    file: &'a File,
    query: &Query,
    width: usize,
    total: usize,
) {
    for range in &file.matches {
        let Some(first) = file.lines.get(range.start) else {
            continue;
        };
        let Some(last) = file.lines.get(range.end.saturating_sub(1)) else {
            continue;
        };
        let mut item = Item::new(doc, width, Some(path));
        item.row = Some(first.row);
        if let Some(path) = index.paths.get(path) {
            let row = label(doc, path, &query.cwd);
            doc.text(
                row,
                0,
                format!("  󰴈 ({}/{total})", index.items.len().saturating_add(1)),
                "RgFancyCount",
                "eol",
            );
        }
        doc.push("");

        let low = first.row.saturating_sub(query.context as u64);
        let high = last.row.saturating_add(query.context as u64);
        let start = file.lines.partition_point(|line| line.row < low);
        let end = file.lines.partition_point(|line| line.row <= high);
        let digits = file
            .lines
            .get(end.saturating_sub(1))
            .map_or(1, |l| l.row.max(1).ilog10() as usize + 1);
        for (i, line) in file.lines.iter().enumerate().take(end).skip(start) {
            let row = doc.push(line.text.as_str());
            if i == range.start {
                item.target = row.saturating_add(1);
            }
            let (prefix, group, kind) = if !range.contains(&i) {
                ("   ", "RgFancyContext", LineKind::Context)
            } else if line.text.is_empty() {
                ("  ", "RgFancyMatched", LineKind::EmptyMatch)
            } else {
                doc.text(row, line.text.len(), "", "RgFancyMatchedTick", "inline");
                ("  ", "RgFancyMatched", LineKind::Matched)
            };
            let number = format!("{prefix}{:digits$}│", line.row);
            item.numbers.push((row, number, kind));
            doc.highlight(row, 0..line.text.len(), group);
        }
        index.items.push(item);
    }
}

pub(super) fn results<'a>(
    query: &Query,
    paths: Vec<PathBuf>,
    files: &'a [(usize, File)],
    errors: Vec<(Option<usize>, String)>,
    width: usize,
) -> (Document<'a>, Index) {
    let total = files
        .iter()
        .fold(0usize, |n, (_, file)| n.saturating_add(file.matches.len()));
    // The decimal digit count is at most the integer bit width.
    let digits = total.max(errors.len()).max(1).ilog10() as usize + 1;
    let mut doc = header(Some(query), total, errors.len(), digits);
    let mut index = Index {
        paths,
        items: Vec::with_capacity(total.saturating_add(errors.len())),
        selected: None,
    };

    for (path, file) in files {
        matches(&mut doc, &mut index, *path, file, query, width, total);
    }

    for (path, error) in errors {
        let item = Item::new(&mut doc, width, path);
        if let Some(path) = path.and_then(|idx| index.paths.get(idx)) {
            label(&mut doc, path, &query.cwd);
        }
        doc.push("");
        for line in error.lines() {
            let line = format!("  {line}");
            doc.highlight(doc.lines.len(), 0..line.len(), "RgFancyError");
            doc.push(line);
        }
        index.items.push(item);
    }
    (doc, index)
}
