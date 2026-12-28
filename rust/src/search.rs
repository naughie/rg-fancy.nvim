use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
use ignore::WalkBuilder;
use ignore::overrides::{Override, OverrideBuilder};

use std::io;
use std::iter;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Query {
    pub cwd: PathBuf,
    pub path: String,
    pub pattern: String,
    pub globs: String,
    pub context: usize,
}

pub struct Line {
    pub row: u64,
    pub text: String,
}

#[derive(Default)]
pub struct File {
    pub lines: Vec<Line>,
    pub matches: Vec<Range<usize>>,
}

#[derive(Default)]
pub struct Results {
    pub paths: Vec<PathBuf>,
    pub files: Vec<(usize, File)>,
    pub errors: Vec<(Option<usize>, String)>,
}

struct Collector<'a> {
    file: File,
    cancelled: &'a AtomicBool,
}

impl Collector<'_> {
    fn append(&mut self, row: u64, bytes: &[u8]) {
        self.file.lines.push(Line {
            row,
            text: String::from_utf8_lossy(bytes.trim_ascii_end()).into_owned(),
        });
    }
}

impl Sink for Collector<'_> {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, mat: &SinkMatch<'_>) -> io::Result<bool> {
        let start = self.file.lines.len();
        let row = mat
            .line_number()
            .ok_or_else(|| io::Error::other("Missing match line number"))?;
        for (i, line) in mat.lines().enumerate() {
            self.append(row.saturating_add(i as u64), line);
        }
        self.file.matches.push(start..self.file.lines.len());
        Ok(!self.cancelled.load(Ordering::Relaxed))
    }

    fn context(&mut self, _: &Searcher, ctx: &SinkContext<'_>) -> io::Result<bool> {
        let row = ctx
            .line_number()
            .ok_or_else(|| io::Error::other("Missing context line number"))?;
        self.append(row, ctx.bytes());
        Ok(!self.cancelled.load(Ordering::Relaxed))
    }
}

fn compile(query: &Query, root: &Path) -> Result<(RegexMatcher, Override), String> {
    let matcher = RegexMatcherBuilder::new()
        .case_smart(true)
        .multi_line(true)
        .swap_greed(true)
        .line_terminator(Some(b'\n'))
        .dot_matches_new_line(false)
        .build(&query.pattern)
        .map_err(|e| e.to_string())?;

    let mut overrides = OverrideBuilder::new(root);
    for glob in iter::once("!**/.git").chain(query.globs.split_whitespace()) {
        overrides.add(glob).map_err(|e| e.to_string())?;
    }
    let overrides = overrides.build().map_err(|e| e.to_string())?;
    Ok((matcher, overrides))
}

pub fn run(query: &Query, cancelled: &AtomicBool) -> Results {
    let mut out = Results::default();
    let root = query.cwd.join(&query.path);
    let (matcher, overrides) = match compile(query, &root) {
        Ok(settings) => settings,
        Err(error) => {
            out.errors.push((None, error));
            return out;
        }
    };

    let mut searcher = SearcherBuilder::new()
        .line_number(true)
        .before_context(query.context)
        .after_context(query.context)
        .multi_line(true)
        .build();

    let walker = WalkBuilder::new(&root)
        .follow_links(true)
        .hidden(false)
        .max_filesize(Some(1_000_000_000))
        .overrides(overrides)
        .build();

    for item in walker {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let entry = match item {
            Err(e) => {
                out.errors.push((None, e.to_string()));
                continue;
            }
            Ok(entry) if entry.file_type().is_some_and(|ft| ft.is_file()) => entry,
            _ => continue,
        };
        let mut collector = Collector {
            file: File::default(),
            cancelled,
        };
        let result = searcher.search_path(&matcher, entry.path(), &mut collector);
        if result.is_ok() && collector.file.matches.is_empty() {
            continue;
        }

        // A file can produce both matches and an error. Keep its path once.
        let idx = out.paths.len();
        out.paths.push(entry.into_path());
        if let Err(e) = result {
            out.errors.push((Some(idx), e.to_string()));
        }
        if !collector.file.matches.is_empty() {
            out.files.push((idx, collector.file));
        }
    }
    out
}
