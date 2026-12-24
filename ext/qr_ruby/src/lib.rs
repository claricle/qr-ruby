//! Ruby bindings for `eikomatrix-qr`: QR Code (ISO/IEC 18004) encoding, matrix
//! access, and SVG / PNG projections.
//!
//! The Ruby surface is the `Qr` module:
//!
//! ```ruby
//! require "eikomatrix/qr"
//!
//! code = Eikomatrix::Qr.make("HELLO WORLD", error: "m")
//! code.width   # => 21
//! code.matrix  # => array of rows of booleans (true = dark)
//! code.svg     # => "<svg ..."
//! code.png     # => PNG bytes (ASCII-8BIT)
//! ```
//!
//! Errors from `eikomatrix-qr` are raised as `Eikomatrix::Qr::Error`; malformed option values
//! raise `TypeError` / `ArgumentError` in the usual Ruby way.

use std::borrow::Cow;

use eikomatrix::{FromMatrix, Matrix};
use eikomatrix_qr::{
    encode_micro_segments, encode_micro_with, encode_rmqr_segments, encode_rmqr_with,
    encode_segments, encode_structured, encode_with, to_png, to_svg, ApplicationIndicator,
    DecodedSegment, EcLevel, EncodeOptions, Fnc1, MicroOptions, ModuleShape, PngOptions, QrMatrix,
    RmqrOptions, RmqrSize, Segment as CoreSegment, SvgOptions, SymbolKind,
};
use magnus::value::{Qfalse, Qtrue};
use magnus::{
    function, method,
    prelude::*,
    scan_args::{get_kwargs, scan_args},
    typed_data::Obj,
    Error, ExceptionClass, Integer, RArray, RHash, RString, Ruby, Symbol, Value,
};

/// A QR Code symbol: the module grid plus its metadata, returned by `Eikomatrix::Qr.make`
/// or `Eikomatrix::Qr.make_micro`.
///
/// The grid is the raw module matrix (row-major, `true` = dark); the quiet
/// zone is metadata that the SVG and PNG projections apply.
#[magnus::wrap(class = "Eikomatrix::Qr::Code", free_immediately, size)]
struct Code {
    matrix: QrMatrix,
}

// ---------------------------------------------------------------------------
// Error helpers
// ---------------------------------------------------------------------------

/// The `Eikomatrix::Qr::Error` class, or `RuntimeError` if someone removed the constant.
fn error_class(ruby: &Ruby) -> ExceptionClass {
    ruby.define_module("Eikomatrix")
        .and_then(|module| module.define_module("Qr"))
        .and_then(|module| module.const_get::<_, ExceptionClass>("Error"))
        .unwrap_or_else(|_| ruby.exception_runtime_error())
}

/// An error from `eikomatrix-qr`, raised as `Eikomatrix::Qr::Error`.
fn qr_error(ruby: &Ruby, message: impl Into<Cow<'static, str>>) -> Error {
    Error::new(error_class(ruby), message)
}

fn type_error(ruby: &Ruby, message: impl Into<Cow<'static, str>>) -> Error {
    Error::new(ruby.exception_type_error(), message)
}

fn arg_error(ruby: &Ruby, message: impl Into<Cow<'static, str>>) -> Error {
    Error::new(ruby.exception_arg_error(), message)
}

// ---------------------------------------------------------------------------
// Option coercion
// ---------------------------------------------------------------------------

fn coerce_string(ruby: &Ruby, value: Value, name: &str) -> Result<String, Error> {
    if let Some(s) = RString::from_value(value) {
        return s.to_string();
    }
    if let Some(sym) = Symbol::from_value(value) {
        return Ok(sym.name()?.into_owned());
    }
    Err(type_error(
        ruby,
        format!("{name} must be a String or Symbol"),
    ))
}

/// `None` for an omitted or `nil` keyword value.
fn non_nil(value: Option<Value>) -> Option<Value> {
    value.filter(|v| !v.is_nil())
}

fn float_arg(ruby: &Ruby, value: Value, name: &str) -> Result<f64, Error> {
    f64::try_convert(value).map_err(|_| type_error(ruby, format!("{name} must be a Numeric")))
}

fn integer_arg(ruby: &Ruby, value: Value, name: &str) -> Result<Integer, Error> {
    Integer::try_convert(value).map_err(|_| type_error(ruby, format!("{name} must be an Integer")))
}

/// Error-correction level: `"l"`, `"m"`, `"q"`, `"h"` (case-insensitive) or
/// the equivalent Symbol. `nil` means "not given".
fn opt_ec_level(ruby: &Ruby, value: Option<Value>) -> Result<Option<EcLevel>, Error> {
    match non_nil(value) {
        None => Ok(None),
        Some(v) => {
            let text = coerce_string(ruby, v, "error")?;
            text.parse::<EcLevel>()
                .map(Some)
                .map_err(|e| qr_error(ruby, e.to_string()))
        }
    }
}

/// An optional integer, with the eikomatrix-qr style `invalid <name> <n>` message
/// when it does not fit the target width.
fn opt_int<T>(ruby: &Ruby, value: Option<Value>, name: &str) -> Result<Option<T>, Error>
where
    T: TryFrom<i64>,
{
    let Some(v) = non_nil(value) else {
        return Ok(None);
    };
    let n = integer_arg(ruby, v, name)?
        .to_i64()
        .map_err(|_| qr_error(ruby, format!("invalid {name} (out of range)")))?;
    T::try_from(n)
        .map(Some)
        .map_err(|_| qr_error(ruby, format!("invalid {name} {n}")))
}

fn opt_u8(ruby: &Ruby, value: Option<Value>, name: &str) -> Result<Option<u8>, Error> {
    opt_int::<u8>(ruby, value, name)
}

fn opt_u32(ruby: &Ruby, value: Option<Value>, name: &str) -> Result<Option<u32>, Error> {
    opt_int::<u32>(ruby, value, name)
}

fn opt_usize(ruby: &Ruby, value: Option<Value>, name: &str) -> Result<Option<usize>, Error> {
    let Some(v) = non_nil(value) else {
        return Ok(None);
    };
    let n = integer_arg(ruby, v, name)?.to_i64()?;
    usize::try_from(n)
        .map(Some)
        .map_err(|_| arg_error(ruby, format!("{name} must be a non-negative Integer")))
}

fn opt_shape(ruby: &Ruby, value: Option<Value>) -> Result<ModuleShape, Error> {
    match non_nil(value) {
        None => Ok(ModuleShape::Square),
        Some(v) => {
            let text = coerce_string(ruby, v, "shape")?;
            match text.to_ascii_lowercase().as_str() {
                "square" => Ok(ModuleShape::Square),
                "rounded" => Ok(ModuleShape::Rounded),
                "dot" => Ok(ModuleShape::Dot),
                other => Err(arg_error(
                    ruby,
                    format!("unknown module shape {other:?} (expected :square, :rounded or :dot)"),
                )),
            }
        }
    }
}

fn parse_hex_color(ruby: &Ruby, text: &str, name: &str) -> Result<[u8; 4], Error> {
    let invalid = || {
        arg_error(
            ruby,
            format!(
                "{name} must be an Array of 3 or 4 Integers (0..255) \
                 or a #RRGGBB / #RRGGBBAA hex String"
            ),
        )
    };
    let hex = text.strip_prefix('#').unwrap_or(text);
    if (hex.len() != 6 && hex.len() != 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let component =
        |i: usize| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| invalid());
    let mut out = [0u8, 0, 0, 255];
    for (i, slot) in out.iter_mut().take(3).enumerate() {
        *slot = component(i)?;
    }
    if hex.len() == 8 {
        out[3] = component(3)?;
    }
    Ok(out)
}

/// An RGBA colour: `[r, g, b]` or `[r, g, b, a]` (0..255 each) or a
/// `#RRGGBB` / `#RRGGBBAA` String. A 3-component Array is opaque.
fn opt_rgba(ruby: &Ruby, value: Option<Value>, name: &str) -> Result<Option<[u8; 4]>, Error> {
    let Some(v) = non_nil(value) else {
        return Ok(None);
    };
    if let Some(ary) = RArray::from_value(v) {
        let len = ary.len();
        if len != 3 && len != 4 {
            return Err(arg_error(
                ruby,
                format!("{name} must have 3 or 4 components (RGB or RGBA)"),
            ));
        }
        let mut out = [0u8, 0, 0, 255];
        for (i, slot) in out.iter_mut().take(len).enumerate() {
            let item: Value = ary.entry(i as isize)?;
            let channel = integer_arg(ruby, item, name)?
                .to_i64()
                .ok()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| {
                    arg_error(
                        ruby,
                        format!("{name} components must be Integers in 0..255"),
                    )
                })?;
            *slot = channel;
        }
        Ok(Some(out))
    } else if let Some(s) = RString::from_value(v) {
        Ok(Some(parse_hex_color(ruby, &s.to_string()?, name)?))
    } else {
        Err(type_error(
            ruby,
            format!(
                "{name} must be an Array of 3 or 4 Integers (0..255) \
                 or a #RRGGBB / #RRGGBBAA hex String"
            ),
        ))
    }
}

/// FNC1 mode: `:first` for FNC1 in first position, or a two-digit number
/// (`"01"`..`"99"`) or a single ASCII letter for FNC1 in second position with
/// that Application Indicator. `nil` means "not given".
fn opt_fnc1(ruby: &Ruby, value: Option<Value>) -> Result<Option<Fnc1>, Error> {
    let Some(v) = non_nil(value) else {
        return Ok(None);
    };
    let text = coerce_string(ruby, v, "fnc1")?;
    if text == "first" {
        return Ok(Some(Fnc1::FirstPosition));
    }
    if text.len() == 2 && text.bytes().all(|b| b.is_ascii_digit()) {
        let digits: u8 = text
            .parse()
            .map_err(|_| arg_error(ruby, format!("invalid fnc1 application indicator {text:?}")))?;
        return Ok(Some(Fnc1::SecondPosition(ApplicationIndicator::Digits(
            digits,
        ))));
    }
    let mut chars = text.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() {
            return Ok(Some(Fnc1::SecondPosition(ApplicationIndicator::Letter(c))));
        }
    }
    Err(arg_error(
        ruby,
        format!(
            "fnc1 must be :first, a two-digit application indicator (00-99) or a single letter, got {text:?}"
        ),
    ))
}

/// An rMQR symbol size: its name (`"R7x43"`) or `[height, width]`. `nil`
/// means "not given" (the smallest fitting size is chosen).
fn opt_rmqr_size(ruby: &Ruby, value: Option<Value>) -> Result<Option<RmqrSize>, Error> {
    let Some(v) = non_nil(value) else {
        return Ok(None);
    };
    if let Some(ary) = RArray::from_value(v) {
        if ary.len() != 2 {
            return Err(arg_error(ruby, "size must be [height, width]"));
        }
        let height = integer_arg(ruby, ary.entry(0)?, "size")?.to_i64()?;
        let width = integer_arg(ruby, ary.entry(1)?, "size")?.to_i64()?;
        let (Ok(height), Ok(width)) = (u8::try_from(height), u8::try_from(width)) else {
            return Err(arg_error(
                ruby,
                format!("unknown rMQR size {height}x{width}"),
            ));
        };
        return RmqrSize::from_dimensions(height, width)
            .map(Some)
            .ok_or_else(|| arg_error(ruby, format!("unknown rMQR size R{height}x{width}")));
    }
    let text = coerce_string(ruby, v, "size")?;
    RmqrSize::all()
        .find(|size| size.name().eq_ignore_ascii_case(&text))
        .map(Some)
        .ok_or_else(|| arg_error(ruby, format!("unknown rMQR size {text:?}")))
}

// ---------------------------------------------------------------------------
// Constructors: Eikomatrix::Qr.make / Eikomatrix::Qr.make_micro (also Eikomatrix::Qr::Code.make / .make_micro)
// ---------------------------------------------------------------------------

/// `Eikomatrix::Qr.make(text, error: "m", version: nil, mask: nil, eci: nil, fnc1: nil) -> Eikomatrix::Qr::Code`
fn make(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(String,), (), (), (), RHash, ()>(args)?;
    let (text,) = args.required;
    let kw = get_kwargs::<
        _,
        (),
        (
            Option<Value>,
            Option<Value>,
            Option<Value>,
            Option<Value>,
            Option<Value>,
        ),
        (),
    >(
        args.keywords,
        &[],
        &["error", "version", "mask", "eci", "fnc1"],
    )?;
    let (error, version, mask, eci, fnc1) = kw.optional;

    let options = EncodeOptions {
        ec_level: opt_ec_level(ruby, error)?.unwrap_or(EcLevel::M),
        version: opt_u8(ruby, version, "version")?,
        mask: opt_u8(ruby, mask, "mask")?,
        eci: opt_u32(ruby, eci, "ECI assignment number")?,
        fnc1: opt_fnc1(ruby, fnc1)?,
    };
    let matrix = encode_with(&text, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

/// `Eikomatrix::Qr.make_rmqr(text, error: nil, size: nil, eci: nil, fnc1: nil) -> Eikomatrix::Qr::Code`
fn make_rmqr(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(String,), (), (), (), RHash, ()>(args)?;
    let (text,) = args.required;
    let kw = get_kwargs::<_, (), (Option<Value>, Option<Value>, Option<Value>, Option<Value>), ()>(
        args.keywords,
        &[],
        &["error", "size", "eci", "fnc1"],
    )?;
    let (error, size, eci, fnc1) = kw.optional;

    let options = RmqrOptions {
        ec_level: opt_ec_level(ruby, error)?.unwrap_or(EcLevel::M),
        size: opt_rmqr_size(ruby, size)?,
        eci: opt_u32(ruby, eci, "ECI assignment number")?,
        fnc1: opt_fnc1(ruby, fnc1)?,
    };
    let matrix = encode_rmqr_with(&text, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

/// `Eikomatrix::Qr.make_structured(text, symbols, error: nil, version: nil, mask: nil, eci: nil, fnc1: nil) -> Array<Eikomatrix::Qr::Code>`
fn make_structured(ruby: &Ruby, args: &[Value]) -> Result<RArray, Error> {
    let args = scan_args::<(String, Value), (), (), (), RHash, ()>(args)?;
    let (text, symbols_value) = args.required;
    let symbols_i = integer_arg(ruby, symbols_value, "symbols")?.to_i64()?;
    let symbols = u8::try_from(symbols_i).map_err(|_| {
        qr_error(
            ruby,
            format!("invalid structured append symbol count {symbols_i}"),
        )
    })?;
    let kw = get_kwargs::<
        _,
        (),
        (
            Option<Value>,
            Option<Value>,
            Option<Value>,
            Option<Value>,
            Option<Value>,
        ),
        (),
    >(
        args.keywords,
        &[],
        &["error", "version", "mask", "eci", "fnc1"],
    )?;
    let (error, version, mask, eci, fnc1) = kw.optional;
    let options = EncodeOptions {
        ec_level: opt_ec_level(ruby, error)?.unwrap_or(EcLevel::M),
        version: opt_u8(ruby, version, "version")?,
        mask: opt_u8(ruby, mask, "mask")?,
        eci: opt_u32(ruby, eci, "ECI assignment number")?,
        fnc1: opt_fnc1(ruby, fnc1)?,
    };
    let matrices =
        encode_structured(&text, symbols, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    let array = ruby.ary_new_capa(matrices.len());
    for matrix in matrices {
        array.push(Code { matrix })?;
    }
    Ok(array)
}

// ---------------------------------------------------------------------------
// Segment-mode encoding: Eikomatrix::Qr.make_segments / make_micro_segments /
// make_rmqr_segments
// ---------------------------------------------------------------------------

/// The `Eikomatrix::Qr::Segment` objects of an Array, in order.
fn collect_segments(ruby: &Ruby, array: RArray) -> Result<Vec<CoreSegment>, Error> {
    let mut segments = Vec::with_capacity(array.len());
    for index in 0..array.len() {
        let item: Value = array.entry(index as isize)?;
        let segment = Obj::<Segment>::try_convert(item)
            .map_err(|_| type_error(ruby, format!("segments[{index}] must be a Eikomatrix::Qr::Segment")))?;
        segments.push(segment.segment.clone());
    }
    Ok(segments)
}

/// `Eikomatrix::Qr.make_segments(segments, error: "m", version: nil, mask: nil, eci: nil, fnc1: nil) -> Eikomatrix::Qr::Code`
///
/// Encodes an Array of `Eikomatrix::Qr::Segment` in the given order and modes; no
/// automatic mode selection takes place.
fn make_segments(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(RArray,), (), (), (), RHash, ()>(args)?;
    let (segments,) = args.required;
    let kw = get_kwargs::<
        _,
        (),
        (
            Option<Value>,
            Option<Value>,
            Option<Value>,
            Option<Value>,
            Option<Value>,
        ),
        (),
    >(
        args.keywords,
        &[],
        &["error", "version", "mask", "eci", "fnc1"],
    )?;
    let (error, version, mask, eci, fnc1) = kw.optional;

    let options = EncodeOptions {
        ec_level: opt_ec_level(ruby, error)?.unwrap_or(EcLevel::M),
        version: opt_u8(ruby, version, "version")?,
        mask: opt_u8(ruby, mask, "mask")?,
        eci: opt_u32(ruby, eci, "ECI assignment number")?,
        fnc1: opt_fnc1(ruby, fnc1)?,
    };
    let segments = collect_segments(ruby, segments)?;
    let matrix = encode_segments(&segments, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

/// `Eikomatrix::Qr.make_micro_segments(segments, error: nil, version: nil, mask: nil) -> Eikomatrix::Qr::Code`
fn make_micro_segments(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(RArray,), (), (), (), RHash, ()>(args)?;
    let (segments,) = args.required;
    let kw = get_kwargs::<_, (), (Option<Value>, Option<Value>, Option<Value>), ()>(
        args.keywords,
        &[],
        &["error", "version", "mask"],
    )?;
    let (error, version, mask) = kw.optional;

    let options = MicroOptions {
        ec_level: opt_ec_level(ruby, error)?,
        version: opt_u8(ruby, version, "version")?,
        mask: opt_u8(ruby, mask, "mask")?,
    };
    let segments = collect_segments(ruby, segments)?;
    let matrix =
        encode_micro_segments(&segments, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

/// `Eikomatrix::Qr.make_rmqr_segments(segments, error: nil, size: nil, eci: nil, fnc1: nil) -> Eikomatrix::Qr::Code`
fn make_rmqr_segments(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(RArray,), (), (), (), RHash, ()>(args)?;
    let (segments,) = args.required;
    let kw = get_kwargs::<_, (), (Option<Value>, Option<Value>, Option<Value>, Option<Value>), ()>(
        args.keywords,
        &[],
        &["error", "size", "eci", "fnc1"],
    )?;
    let (error, size, eci, fnc1) = kw.optional;

    let options = RmqrOptions {
        ec_level: opt_ec_level(ruby, error)?.unwrap_or(EcLevel::M),
        size: opt_rmqr_size(ruby, size)?,
        eci: opt_u32(ruby, eci, "ECI assignment number")?,
        fnc1: opt_fnc1(ruby, fnc1)?,
    };
    let segments = collect_segments(ruby, segments)?;
    let matrix =
        encode_rmqr_segments(&segments, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

/// `Eikomatrix::Qr.make_micro(text, error: nil, version: nil, mask: nil) -> Eikomatrix::Qr::Code`
fn make_micro(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(String,), (), (), (), RHash, ()>(args)?;
    let (text,) = args.required;
    let kw = get_kwargs::<_, (), (Option<Value>, Option<Value>, Option<Value>), ()>(
        args.keywords,
        &[],
        &["error", "version", "mask"],
    )?;
    let (error, version, mask) = kw.optional;

    let options = MicroOptions {
        ec_level: opt_ec_level(ruby, error)?,
        version: opt_u8(ruby, version, "version")?,
        mask: opt_u8(ruby, mask, "mask")?,
    };
    let matrix = encode_micro_with(&text, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

// ---------------------------------------------------------------------------
// Building a symbol from a module grid
// ---------------------------------------------------------------------------

/// `Eikomatrix::Qr::Code.from_matrix(rows) -> Eikomatrix::Qr::Code`
///
/// Builds a symbol from a module grid: an Array of rows of booleans
/// (`true` = dark), as `Code#matrix` returns. The symbol family, version,
/// error-correction level and mask are read from the grid's format and
/// version information (the Rust crate's `QrMatrix::from_matrix` over the
/// `eikomatrix::Matrix` super-model); raises `Eikomatrix::Qr::Error` when the
/// grid carries none.
fn from_matrix(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(Value,), (), (), (), (), ()>(args)?;
    let (rows,) = args.required;
    let (width, height, modules) = parse_matrix_rows(ruby, rows)?;
    code_from_grid(ruby, width, height, modules)
}

/// `Eikomatrix::Qr::Code.from_ascii(text) -> Eikomatrix::Qr::Code`
///
/// Builds a symbol from its module grid in the ASCII form `Code#to_ascii`
/// emits: one line per row, `#` dark and `.` light.
fn from_ascii(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(Value,), (), (), (), (), ()>(args)?;
    let (text_value,) = args.required;
    let text = coerce_string(ruby, text_value, "text")?;
    let (width, height, modules) = parse_ascii_grid(ruby, &text)?;
    code_from_grid(ruby, width, height, modules)
}

/// Projects the module grid through the `eikomatrix::Matrix` super-model
/// (`QrMatrix::from_matrix`) and returns the symbol.
fn code_from_grid(
    ruby: &Ruby,
    width: usize,
    height: usize,
    modules: Vec<bool>,
) -> Result<Code, Error> {
    let quiet_zone = expected_quiet_zone(ruby, width, height)?;
    let matrix = Matrix::new(width, height, modules, quiet_zone)
        .map_err(|report| qr_error(ruby, report.to_string()))?;
    let qr = QrMatrix::from_matrix(&matrix).map_err(|report| qr_error(ruby, report.to_string()))?;
    Ok(Code { matrix: qr })
}

/// The quiet zone `QrMatrix::from_matrix` expects for a grid of this extent
/// (4 for QR Code, 2 for Micro QR Code and rMQR), or `Eikomatrix::Qr::Error`
/// when the extent matches no supported symbol family.
fn expected_quiet_zone(ruby: &Ruby, width: usize, height: usize) -> Result<u8, Error> {
    if width == height && (21..=177).contains(&width) && (width - 17) % 4 == 0 {
        return Ok(4);
    }
    if width == height && matches!(width, 11 | 13 | 15 | 17) {
        return Ok(2);
    }
    if let (Ok(h), Ok(w)) = (u8::try_from(height), u8::try_from(width)) {
        if RmqrSize::from_dimensions(h, w).is_some() {
            return Ok(2);
        }
    }
    Err(qr_error(
        ruby,
        format!("grid {width}x{height} matches no supported QR symbol family"),
    ))
}

/// A module grid given as an Array of rows of booleans.
fn parse_matrix_rows(ruby: &Ruby, value: Value) -> Result<(usize, usize, Vec<bool>), Error> {
    let rows = RArray::from_value(value)
        .ok_or_else(|| type_error(ruby, "matrix must be an Array of rows of booleans"))?;
    let height = rows.len();
    if height == 0 {
        return Err(arg_error(ruby, "matrix must have at least one row"));
    }
    let mut width = 0usize;
    let mut modules = Vec::new();
    for row_index in 0..height {
        let row_value: Value = rows.entry(row_index as isize)?;
        let row = RArray::from_value(row_value).ok_or_else(|| {
            type_error(
                ruby,
                format!("matrix[{row_index}] must be an Array of booleans"),
            )
        })?;
        let len = row.len();
        if row_index == 0 {
            width = len;
        } else if len != width {
            return Err(arg_error(
                ruby,
                format!(
                    "matrix rows must have the same length: row 0 has {width} modules, row {row_index} has {len}"
                ),
            ));
        }
        for column_index in 0..len {
            let cell: Value = row.entry(column_index as isize)?;
            if Qtrue::from_value(cell).is_some() {
                modules.push(true);
            } else if Qfalse::from_value(cell).is_some() {
                modules.push(false);
            } else {
                return Err(type_error(
                    ruby,
                    format!("matrix[{row_index}][{column_index}] must be true or false"),
                ));
            }
        }
    }
    if width == 0 {
        return Err(arg_error(ruby, "matrix rows must not be empty"));
    }
    Ok((width, height, modules))
}

/// A module grid given as `#` (dark) / `.` (light) ASCII lines.
fn parse_ascii_grid(ruby: &Ruby, text: &str) -> Result<(usize, usize, Vec<bool>), Error> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines: Vec<&str> = text.lines().collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return Err(arg_error(ruby, "the ASCII grid is empty"));
    }
    let width = lines[0].trim_end().chars().count();
    if width == 0 {
        return Err(arg_error(ruby, "the ASCII grid is empty"));
    }
    let mut modules = Vec::with_capacity(width * lines.len());
    for (index, raw_line) in lines.iter().enumerate() {
        let number = index + 1;
        let line = raw_line.trim_end();
        let mut count = 0usize;
        for character in line.chars() {
            match character {
                '#' => modules.push(true),
                '.' => modules.push(false),
                other => {
                    return Err(arg_error(
                        ruby,
                        format!("line {number}: expected '#' or '.', found {other:?}"),
                    ));
                }
            }
            count += 1;
        }
        if count != width {
            return Err(arg_error(
                ruby,
                format!("line {number}: expected {width} modules, got {count}"),
            ));
        }
    }
    Ok((width, lines.len(), modules))
}

// ---------------------------------------------------------------------------
// Eikomatrix::Qr::Code methods
// ---------------------------------------------------------------------------

fn kind_name(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Qr => "qr",
        SymbolKind::MicroQr => "micro_qr",
        SymbolKind::Rmqr => "rmqr",
    }
}

fn ec_name(level: Option<EcLevel>) -> Option<&'static str> {
    level.map(|ec| match ec {
        EcLevel::L => "L",
        EcLevel::M => "M",
        EcLevel::Q => "Q",
        EcLevel::H => "H",
    })
}

impl Code {
    /// Symbol family: `:qr`, `:micro_qr` or `:rmqr`.
    fn kind(ruby: &Ruby, rb_self: &Code) -> Symbol {
        ruby.to_symbol(kind_name(rb_self.matrix.kind()))
    }

    /// Symbol version (1–40 for QR Code; 1–4 for Micro QR).
    fn version(&self) -> u8 {
        self.matrix.version()
    }

    /// Grid width in modules, excluding the quiet zone.
    fn width(&self) -> usize {
        self.matrix.width()
    }

    /// Grid height in modules, excluding the quiet zone.
    fn height(&self) -> usize {
        self.matrix.height()
    }

    /// The data mask pattern number.
    fn mask(&self) -> u8 {
        self.matrix.mask()
    }

    /// Error-correction level as `"L"`, `"M"`, `"Q"` or `"H"`; `nil` for
    /// Micro QR M1, which has no error correction.
    fn error_level(&self) -> Option<&'static str> {
        ec_name(self.matrix.ec_level())
    }

    /// Quiet zone width in modules (4 for QR; 2 for Micro QR).
    fn quiet_zone(&self) -> u8 {
        self.matrix.quiet_zone()
    }

    /// Whether the module at `(row, column)` is dark; `nil` out of bounds.
    fn module(&self, row: i64, column: i64) -> Option<bool> {
        let (row, column) = (usize::try_from(row).ok()?, usize::try_from(column).ok()?);
        self.matrix.module(row, column)
    }

    /// Whether the module at `(row, column)` is dark; out of bounds is light.
    fn dark(&self, row: i64, column: i64) -> bool {
        match (usize::try_from(row), usize::try_from(column)) {
            (Ok(row), Ok(column)) => self.matrix.is_dark(row, column),
            _ => false,
        }
    }

    /// The module grid as an Array of rows, each an Array of booleans
    /// (`true` = dark). The quiet zone is not included.
    fn matrix(ruby: &Ruby, rb_self: &Code) -> Result<RArray, Error> {
        let rows = ruby.ary_new_capa(rb_self.matrix.height());
        for row in rb_self.matrix.rows() {
            let rb_row = ruby.ary_new_capa(row.len());
            for &dark in row {
                rb_row.push(dark)?;
            }
            rows.push(rb_row)?;
        }
        Ok(rows)
    }

    /// The module grid flattened in row-major order (`true` = dark).
    fn modules(ruby: &Ruby, rb_self: &Code) -> RArray {
        ruby.ary_from_iter(rb_self.matrix.modules().iter().copied())
    }

    /// The module grid as ASCII: one line per row, `#` dark and `.` light.
    fn to_ascii(&self) -> String {
        self.matrix.to_ascii()
    }

    /// `svg(size_mm: 32.0, border: nil, dark: "#000000", light: "#ffffff",
    /// shape: :square) -> String`
    fn svg(ruby: &Ruby, rb_self: &Code, args: &[Value]) -> Result<RString, Error> {
        let args = scan_args::<(), (), (), (), RHash, ()>(args)?;
        let kw = get_kwargs::<
            _,
            (),
            (
                Option<Value>,
                Option<Value>,
                Option<Value>,
                Option<Value>,
                Option<Value>,
            ),
            (),
        >(
            args.keywords,
            &[],
            &["size_mm", "border", "dark", "light", "shape"],
        )?;
        let (size_mm, border, dark, light, shape) = kw.optional;

        let mut options = SvgOptions::default();
        if let Some(v) = non_nil(size_mm) {
            options.size_mm = float_arg(ruby, v, "size_mm")?;
        }
        options.border = opt_usize(ruby, border, "border")?;
        if let Some(v) = non_nil(dark) {
            options.dark = coerce_string(ruby, v, "dark")?;
        }
        if let Some(v) = non_nil(light) {
            options.light = coerce_string(ruby, v, "light")?;
        }
        options.shape = opt_shape(ruby, shape)?;

        Ok(ruby.str_new(&to_svg(&rb_self.matrix, &options)))
    }

    /// `png(scale: 4, border: nil, dark: [0, 0, 0, 255],
    /// light: [255, 255, 255, 255]) -> String (ASCII-8BIT)`
    fn png(ruby: &Ruby, rb_self: &Code, args: &[Value]) -> Result<RString, Error> {
        let args = scan_args::<(), (), (), (), RHash, ()>(args)?;
        let kw = get_kwargs::<
            _,
            (),
            (Option<Value>, Option<Value>, Option<Value>, Option<Value>),
            (),
        >(args.keywords, &[], &["scale", "border", "dark", "light"])?;
        let (scale, border, dark, light) = kw.optional;

        let mut options = PngOptions::default();
        if let Some(scale) = opt_u32(ruby, scale, "scale")? {
            options.scale = scale;
        }
        options.border = opt_usize(ruby, border, "border")?;
        if let Some(dark) = opt_rgba(ruby, dark, "dark")? {
            options.dark = dark;
        }
        if let Some(light) = opt_rgba(ruby, light, "light")? {
            options.light = light;
        }

        // str_from_slice builds an ASCII-8BIT (BINARY) Ruby String.
        Ok(ruby.str_from_slice(&to_png(&rb_self.matrix, &options)))
    }

    /// Decode the symbol back to its payload (`Eikomatrix::Qr::Decoded`).
    fn decode(ruby: &Ruby, rb_self: &Code) -> Result<DecodedCode, Error> {
        let decoded =
            eikomatrix_qr::decode(&rb_self.matrix).map_err(|e| qr_error(ruby, e.to_string()))?;
        let fnc1 = decoded.fnc1.map(|fnc1| match fnc1 {
            Fnc1::FirstPosition => "first".to_string(),
            Fnc1::SecondPosition(indicator) => indicator.to_string(),
        });
        Ok(DecodedCode {
            text: decoded.text,
            segments: decoded.segments,
            eci: decoded.eci,
            fnc1,
            structured_append: decoded
                .structured_append
                .map(|header| StructuredAppendHeader {
                    index: header.index,
                    total: header.total,
                    parity: header.parity,
                }),
        })
    }
}

// ---------------------------------------------------------------------------
// Eikomatrix::Qr::Decoded — the decoder result
// ---------------------------------------------------------------------------

/// The Structured Append header of a decoded symbol: its position in the
/// sequence, the sequence length and the parity byte shared by the sequence.
#[derive(Clone, Copy)]
#[magnus::wrap(class = "Eikomatrix::Qr::StructuredAppend", free_immediately, size)]
struct StructuredAppendHeader {
    index: u8,
    total: u8,
    parity: u8,
}

impl StructuredAppendHeader {
    /// Zero-based position of this symbol in the sequence.
    fn index(&self) -> u8 {
        self.index
    }

    /// Total number of symbols in the sequence.
    fn total(&self) -> u8 {
        self.total
    }

    /// XOR parity of all bytes of the complete message.
    fn parity(&self) -> u8 {
        self.parity
    }
}

/// A data segment: the typed input for `Eikomatrix::Qr.make_segments`,
/// `Eikomatrix::Qr.make_micro_segments` and `Eikomatrix::Qr.make_rmqr_segments`, and the element
/// type of `Eikomatrix::Qr::Decoded#segments`.
#[magnus::wrap(class = "Eikomatrix::Qr::Segment", free_immediately, size)]
struct Segment {
    segment: CoreSegment,
}

/// The eikomatrix-qr segment behind a decoded segment.
fn core_segment(segment: &DecodedSegment) -> CoreSegment {
    match segment {
        DecodedSegment::Numeric(text) => CoreSegment::Numeric(text.clone()),
        DecodedSegment::Alphanumeric(text) => CoreSegment::Alphanumeric(text.clone()),
        DecodedSegment::Byte(bytes) => CoreSegment::Byte(bytes.clone()),
        DecodedSegment::Kanji(bytes) => CoreSegment::Kanji(bytes.clone()),
        DecodedSegment::Hanzi(bytes) => CoreSegment::Hanzi(bytes.clone()),
    }
}

/// The raw bytes of a String (copied immediately) or an Array of Integers
/// in 0..255.
fn byte_content(ruby: &Ruby, value: Value, name: &str) -> Result<Vec<u8>, Error> {
    if let Some(string) = RString::from_value(value) {
        // Copy the bytes; no Ruby call happens while the slice is borrowed.
        return Ok(unsafe { string.as_slice().to_vec() });
    }
    if let Some(array) = RArray::from_value(value) {
        let mut bytes = Vec::with_capacity(array.len());
        for index in 0..array.len() {
            let item: Value = array.entry(index as isize)?;
            let number = integer_arg(ruby, item, name)?.to_i64()?;
            let byte = u8::try_from(number)
                .map_err(|_| arg_error(ruby, format!("{name} must contain Integers in 0..255")))?;
            bytes.push(byte);
        }
        return Ok(bytes);
    }
    Err(type_error(
        ruby,
        format!("{name} must be a String or an Array of byte Integers"),
    ))
}

impl Segment {
    /// `Eikomatrix::Qr::Segment.numeric(text)` — a numeric-mode segment (characters 0-9).
    fn numeric(ruby: &Ruby, value: Value) -> Result<Segment, Error> {
        let text = coerce_string(ruby, value, "text")?;
        Ok(Segment {
            segment: CoreSegment::Numeric(text),
        })
    }

    /// `Eikomatrix::Qr::Segment.alphanumeric(text)` — an alphanumeric-mode segment.
    fn alphanumeric(ruby: &Ruby, value: Value) -> Result<Segment, Error> {
        let text = coerce_string(ruby, value, "text")?;
        Ok(Segment {
            segment: CoreSegment::Alphanumeric(text),
        })
    }

    /// `Eikomatrix::Qr::Segment.byte(bytes)` — a byte-mode segment. `bytes` is a String
    /// (taken as raw bytes) or an Array of Integers in 0..255.
    fn byte(ruby: &Ruby, value: Value) -> Result<Segment, Error> {
        Ok(Segment {
            segment: CoreSegment::Byte(byte_content(ruby, value, "bytes")?),
        })
    }

    /// `Eikomatrix::Qr::Segment.kanji(bytes)` — a Kanji-mode segment carrying Shift JIS
    /// double-byte pairs.
    fn kanji(ruby: &Ruby, value: Value) -> Result<Segment, Error> {
        Ok(Segment {
            segment: CoreSegment::Kanji(byte_content(ruby, value, "bytes")?),
        })
    }

    /// `Eikomatrix::Qr::Segment.hanzi(bytes)` — a Hanzi-mode segment carrying GB 2312
    /// double-byte pairs.
    fn hanzi(ruby: &Ruby, value: Value) -> Result<Segment, Error> {
        Ok(Segment {
            segment: CoreSegment::Hanzi(byte_content(ruby, value, "bytes")?),
        })
    }

    /// Segment mode: `:numeric`, `:alphanumeric`, `:byte`, `:kanji` or
    /// `:hanzi`.
    fn mode(ruby: &Ruby, rb_self: &Segment) -> Symbol {
        let name = match &rb_self.segment {
            CoreSegment::Numeric(_) => "numeric",
            CoreSegment::Alphanumeric(_) => "alphanumeric",
            CoreSegment::Byte(_) => "byte",
            CoreSegment::Kanji(_) => "kanji",
            CoreSegment::Hanzi(_) => "hanzi",
        };
        ruby.to_symbol(name)
    }

    /// Segment content: a UTF-8 text String for numeric and alphanumeric
    /// segments; the raw data bytes (ASCII-8BIT) for byte, kanji and hanzi
    /// segments.
    fn text(ruby: &Ruby, rb_self: &Segment) -> RString {
        match &rb_self.segment {
            CoreSegment::Numeric(text) | CoreSegment::Alphanumeric(text) => ruby.str_new(text),
            CoreSegment::Byte(bytes) | CoreSegment::Kanji(bytes) | CoreSegment::Hanzi(bytes) => {
                ruby.str_from_slice(bytes)
            }
        }
    }

    /// Segment content as an Array of byte values (0..255).
    fn bytes(ruby: &Ruby, rb_self: &Segment) -> RArray {
        match &rb_self.segment {
            CoreSegment::Numeric(text) | CoreSegment::Alphanumeric(text) => {
                ruby.ary_from_iter(text.bytes())
            }
            CoreSegment::Byte(bytes) | CoreSegment::Kanji(bytes) | CoreSegment::Hanzi(bytes) => {
                ruby.ary_from_iter(bytes.iter().copied())
            }
        }
    }
}

/// The decoded payload of a symbol, returned by `Eikomatrix::Qr::Code#decode`.
#[magnus::wrap(class = "Eikomatrix::Qr::Decoded", free_immediately, size)]
struct DecodedCode {
    text: String,
    segments: Vec<DecodedSegment>,
    eci: Option<u32>,
    fnc1: Option<String>,
    structured_append: Option<StructuredAppendHeader>,
}

impl DecodedCode {
    /// The transmitted text.
    fn text(&self) -> String {
        self.text.clone()
    }

    /// The decoded data segments in stream order, as `Eikomatrix::Qr::Segment` objects.
    fn segments(ruby: &Ruby, rb_self: &DecodedCode) -> Result<RArray, Error> {
        let array = ruby.ary_new_capa(rb_self.segments.len());
        for segment in &rb_self.segments {
            array.push(Segment {
                segment: core_segment(segment),
            })?;
        }
        Ok(array)
    }

    /// The last ECI assignment number, when present.
    fn eci(&self) -> Option<u32> {
        self.eci
    }

    /// `"first"` for FNC1 in first position, or the Application Indicator
    /// string for FNC1 in second position; `nil` when the symbol has no FNC1.
    fn fnc1(&self) -> Option<String> {
        self.fnc1.clone()
    }

    /// The `Eikomatrix::Qr::StructuredAppend` header when this is a Structured Append
    /// symbol, else `nil`.
    fn structured_append(&self) -> Option<StructuredAppendHeader> {
        self.structured_append
    }
}

// ---------------------------------------------------------------------------
// Extension init
// ---------------------------------------------------------------------------

/// Declares the extension Ractor-safe.
///
/// Every method this extension defines is a pure function over its arguments
/// or over an immutable, owned Rust struct behind typed data: the crate keeps
/// no `static`/`OnceLock`/`Mutex`/thread-local state, and a `Code` shares
/// nothing with any other `Code` (its `QrMatrix` is owned, never handed out
/// as a shared reference). So a worker Ractor can only touch values it owns
/// or that the main Ractor made shareable, and marking the extension safe
/// cannot expose a race.
///
/// CRuby gates extension methods behind this flag by default; magnus 0.9 does
/// not expose `RB_EXT_RACTOR_SAFE`, so the rb-sys binding is called directly.
/// It has to run before the first `define_method`-family call of the init.
/// The symbol is in every Ruby this gem supports (it ships since 3.0).
fn declare_ractor_safe() {
    unsafe { rb_sys::rb_ext_ractor_safe(true) };
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    declare_ractor_safe();

    let eikomatrix = ruby.define_module("Eikomatrix")?;
    let qr = eikomatrix.define_module("Qr")?;
    qr.define_error("Error", ruby.exception_standard_error())?;
    let code = qr.define_class("Code", ruby.class_object())?;
    let decoded = qr.define_class("Decoded", ruby.class_object())?;
    let append = qr.define_class("StructuredAppend", ruby.class_object())?;
    let segment = qr.define_class("Segment", ruby.class_object())?;

    qr.define_module_function("make", function!(make, -1))?;
    qr.define_module_function("make_micro", function!(make_micro, -1))?;
    qr.define_module_function("make_rmqr", function!(make_rmqr, -1))?;
    qr.define_module_function("make_structured", function!(make_structured, -1))?;
    qr.define_module_function("make_segments", function!(make_segments, -1))?;
    qr.define_module_function("make_micro_segments", function!(make_micro_segments, -1))?;
    qr.define_module_function("make_rmqr_segments", function!(make_rmqr_segments, -1))?;
    qr.define_module_function("from_matrix", function!(from_matrix, -1))?;
    qr.define_module_function("from_ascii", function!(from_ascii, -1))?;

    code.define_singleton_method("make", function!(make, -1))?;
    code.define_singleton_method("make_micro", function!(make_micro, -1))?;
    code.define_singleton_method("make_rmqr", function!(make_rmqr, -1))?;
    code.define_singleton_method("make_structured", function!(make_structured, -1))?;
    code.define_singleton_method("make_segments", function!(make_segments, -1))?;
    code.define_singleton_method("make_micro_segments", function!(make_micro_segments, -1))?;
    code.define_singleton_method("make_rmqr_segments", function!(make_rmqr_segments, -1))?;
    code.define_singleton_method("from_matrix", function!(from_matrix, -1))?;
    code.define_singleton_method("from_ascii", function!(from_ascii, -1))?;

    code.define_method("kind", method!(Code::kind, 0))?;
    code.define_method("version", method!(Code::version, 0))?;
    code.define_method("width", method!(Code::width, 0))?;
    code.define_method("height", method!(Code::height, 0))?;
    code.define_method("mask", method!(Code::mask, 0))?;
    code.define_method("error_level", method!(Code::error_level, 0))?;
    code.define_method("quiet_zone", method!(Code::quiet_zone, 0))?;
    code.define_method("module", method!(Code::module, 2))?;
    code.define_method("dark?", method!(Code::dark, 2))?;
    code.define_method("matrix", method!(Code::matrix, 0))?;
    code.define_method("modules", method!(Code::modules, 0))?;
    code.define_method("to_ascii", method!(Code::to_ascii, 0))?;
    code.define_method("svg", method!(Code::svg, -1))?;
    code.define_method("png", method!(Code::png, -1))?;
    code.define_method("decode", method!(Code::decode, 0))?;

    decoded.define_method("text", method!(DecodedCode::text, 0))?;
    decoded.define_method("segments", method!(DecodedCode::segments, 0))?;
    decoded.define_method("eci", method!(DecodedCode::eci, 0))?;
    decoded.define_method("fnc1", method!(DecodedCode::fnc1, 0))?;
    decoded.define_method(
        "structured_append",
        method!(DecodedCode::structured_append, 0),
    )?;

    append.define_method("index", method!(StructuredAppendHeader::index, 0))?;
    append.define_method("total", method!(StructuredAppendHeader::total, 0))?;
    append.define_method("parity", method!(StructuredAppendHeader::parity, 0))?;

    segment.define_singleton_method("numeric", function!(Segment::numeric, 1))?;
    segment.define_singleton_method("alphanumeric", function!(Segment::alphanumeric, 1))?;
    segment.define_singleton_method("byte", function!(Segment::byte, 1))?;
    segment.define_singleton_method("kanji", function!(Segment::kanji, 1))?;
    segment.define_singleton_method("hanzi", function!(Segment::hanzi, 1))?;

    segment.define_method("mode", method!(Segment::mode, 0))?;
    segment.define_method("text", method!(Segment::text, 0))?;
    segment.define_method("bytes", method!(Segment::bytes, 0))?;

    Ok(())
}
