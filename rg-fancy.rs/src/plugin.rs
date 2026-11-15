use crate::rg::{RgErr, RgResult};
use crate::search::{self, SearchResponse};

use nvim_router::prelude::{
    Array as ParamsArray, ArrayIter, Bin, DecodeError, EncodeArray as Array, FromParams,
    IntoResponse, MapIter, Neovim, NeovimHandler as Handler, NeovimWriter, Nil, Object, Untagged,
};

use std::convert::Infallible;
use std::path::Path;
use std::vec::IntoIter;

#[derive(Clone)]
pub struct NeovimHandler<const CONTEXT_LENGTH: usize>;

impl<W: NeovimWriter, const CONTEXT_LENGTH: usize> Handler<W> for NeovimHandler<CONTEXT_LENGTH> {
    type Request = Result<Grep, DecodeError>;
    type Notification = ();
    type Response = SearchResponse<CONTEXT_LENGTH>;

    fn new() -> Self {
        Self
    }

    async fn handle_request(
        &self,
        name: &str,
        params: Self::Request,
        _neovim: Neovim<W>,
    ) -> SearchResponse<CONTEXT_LENGTH> {
        if name != "grep" {
            return SearchResponse::default();
        }
        let Ok(args) = params else {
            return SearchResponse::default();
        };
        let path = Path::new(args.cwd.as_ref()).join(args.path.as_ref());
        search::search::<CONTEXT_LENGTH>(&path, args.pattern.as_ref(), args.glob)
    }
}

pub struct Grep {
    cwd: Text,
    path: Text,
    pattern: Text,
    glob: Globs,
}

impl FromParams for Grep {
    fn from_params(params: ParamsArray) -> Result<Self, DecodeError> {
        let (cwd, path, pattern, glob) = <(Bin, Bin, Bin, ParamsArray)>::from_params(params)?;
        Ok(Self {
            cwd: cwd.try_into()?,
            path: path.try_into()?,
            pattern: pattern.try_into()?,
            glob: Globs(glob),
        })
    }
}

struct Text(Bin);

impl TryFrom<Bin> for Text {
    type Error = DecodeError;

    fn try_from(value: Bin) -> Result<Self, DecodeError> {
        value.as_str().map_err(DecodeError::InvalidUtf8)?;
        Ok(Self(value))
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        self.0.as_str().expect("text contains validated UTF-8")
    }
}

struct Globs(ParamsArray);

impl Iterator for Globs {
    type Item = Text;

    fn next(&mut self) -> Option<Text> {
        self.0.find_map(|value| {
            let Object::Str(value) = value else {
                return None;
            };
            Text::try_from(value).ok()
        })
    }
}

type ContextLines<const N: usize> = Array<[Untagged<String, Nil>; N]>;
type Field<const N: usize> =
    Untagged<String, Untagged<u64, Untagged<ContextLines<N>, Array<Vec<String>>>>>;
type Entry<const N: usize> = Untagged<
    MapIter<Fields<N>>,
    MapIter<std::iter::Take<std::array::IntoIter<(&'static str, String), 2>>>,
>;

impl<const N: usize> IntoResponse for SearchResponse<N> {
    type Value = Untagged<ArrayIter<Rows<N>>, Nil>;
    type Error = Infallible;

    fn into_response(self) -> Result<Self::Value, Infallible> {
        Ok(match self.0 {
            Some(results) => Untagged::Left(ArrayIter(Rows {
                files: results.files.into_iter(),
                errors: results.errors.into_iter(),
                path: String::new(),
                rows: Vec::new().into_iter(),
                len: results.len,
            })),
            None => Untagged::Right(Nil),
        })
    }
}

pub struct Rows<const N: usize> {
    files: IntoIter<(String, Vec<RgResult<N>>)>,
    errors: IntoIter<(Option<String>, RgErr)>,
    path: String,
    rows: IntoIter<RgResult<N>>,
    len: usize,
}

impl<const N: usize> Iterator for Rows<N> {
    type Item = Entry<N>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(result) = self.rows.next() {
                let path = if self.rows.len() == 0 {
                    std::mem::take(&mut self.path)
                } else {
                    self.path.clone()
                };
                self.len -= 1;
                return Some(Untagged::Left(result_value(result, path)));
            }
            let Some((path, rows)) = self.files.next() else {
                break;
            };
            self.path = path;
            self.rows = rows.into_iter();
        }
        let (path, e) = self.errors.next()?;
        let len = 1 + usize::from(path.is_some());
        self.len -= 1;
        Some(Untagged::Right(MapIter(
            [("error", e.msg), ("path", path.unwrap_or_default())]
                .into_iter()
                .take(len),
        )))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }
}

impl<const N: usize> ExactSizeIterator for Rows<N> {}

pub struct Fields<const N: usize> {
    inner: std::array::IntoIter<Option<(&'static str, Field<N>)>, 5>,
    len: usize,
}

impl<const N: usize> Iterator for Fields<N> {
    type Item = (&'static str, Field<N>);

    fn next(&mut self) -> Option<Self::Item> {
        let field = self.inner.find_map(std::convert::identity)?;
        self.len -= 1;
        Some(field)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }
}

impl<const N: usize> ExactSizeIterator for Fields<N> {}

fn result_value<const N: usize>(result: RgResult<N>, path: String) -> MapIter<Fields<N>> {
    use Untagged::{Left, Right};

    let context = |lines: [Option<String>; N]| {
        Array(lines.map(|line| match line {
            Some(line) => Left(line),
            None => Right(Nil),
        }))
    };
    let fields = [
        Some(("path", Left(path))),
        result.line_idx.map(|n| ("line_idx", Right(Left(n)))),
        Some(("before", Right(Right(Left(context(result.before)))))),
        Some(("after", Right(Right(Left(context(result.after)))))),
        result
            .matched
            .map(|lines| ("matched", Right(Right(Right(Array(lines)))))),
    ];
    let len = fields.iter().filter(|field| field.is_some()).count();
    MapIter(Fields {
        inner: fields.into_iter(),
        len,
    })
}
