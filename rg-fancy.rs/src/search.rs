use crate::rg::{self, RgErr, RgResult, RgResults};

use std::path::Path;

#[derive(Default)]
pub struct SearchResponse<const N: usize>(pub(crate) Option<Results<N>>);

pub(crate) struct Results<const N: usize> {
    pub(crate) files: Vec<(String, Vec<RgResult<N>>)>,
    pub(crate) errors: Vec<(Option<String>, RgErr)>,
    pub(crate) len: usize,
}

pub(crate) fn search<const N: usize>(
    dir: &Path,
    pattern: &str,
    glob: impl Iterator<Item = impl AsRef<str>>,
) -> SearchResponse<N> {
    let Some(results) = rg::search_dir::<N>(dir, pattern, glob) else {
        return SearchResponse::default();
    };
    collect_results(results)
}

fn collect_results<const N: usize>(
    search_results: impl Iterator<Item = Result<(RgResults<N>, Option<RgErr>), RgErr>>,
) -> SearchResponse<N> {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    let mut len = 0;
    for result in search_results {
        match result {
            Ok((results, e)) => {
                let (path, results) = results.into_raw();
                if !results.is_empty() {
                    len += results.len();
                    let error_path = e.as_ref().map(|_| path.clone());
                    files.push((path, results));
                    if let Some(e) = e {
                        errors.push((error_path, e));
                    }
                } else if let Some(e) = e {
                    errors.push((Some(path), e));
                }
            }
            Err(e) => errors.push((None, e)),
        }
    }
    len += errors.len();
    SearchResponse(Some(Results { files, errors, len }))
}
