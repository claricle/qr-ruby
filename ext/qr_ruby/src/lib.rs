//! Ruby bindings for `qr-core`: QR Code (ISO/IEC 18004) encoding, matrix
//! access, and SVG / PNG projections.
//!
//! The Ruby surface is the `Qr` module:
//!
//! ```ruby
//! require "qr"
//!
//! code = Qr.make("HELLO WORLD", error: "m")
//! code.width   # => 21
//! code.matrix  # => array of rows of booleans (true = dark)
//! code.svg     # => "<svg ..."
//! code.png     # => PNG bytes (ASCII-8BIT)
//! ```
//!
//! Errors from `qr-core` are raised as `Qr::Error`; malformed option values
//! raise `TypeError` / `ArgumentError` in the usual Ruby way.

use std::borrow::Cow;

use magnus::{
    function, method,
    prelude::*,
    scan_args::{get_kwargs, scan_args},
    Error, ExceptionClass, Integer, RArray, RHash, RString, Ruby, Symbol, Value,
};
use qr_core::{
    encode_micro_with, encode_with, to_png, to_svg, EcLevel, EncodeOptions, MicroOptions,
    ModuleShape, PngOptions, QrMatrix, SvgOptions, SymbolKind,
};

/// A QR Code symbol: the module grid plus its metadata, returned by `Qr.make`
/// or `Qr.make_micro`.
///
/// The grid is the raw module matrix (row-major, `true` = dark); the quiet
/// zone is metadata that the SVG and PNG projections apply.
#[magnus::wrap(class = "Qr::Code", free_immediately, size)]
struct Code {
    matrix: QrMatrix,
}

// ---------------------------------------------------------------------------
// Error helpers
// ---------------------------------------------------------------------------

/// The `Qr::Error` class, or `RuntimeError` if someone removed the constant.
fn error_class(ruby: &Ruby) -> ExceptionClass {
    ruby.define_module("Qr")
        .and_then(|module| module.const_get::<_, ExceptionClass>("Error"))
        .unwrap_or_else(|_| ruby.exception_runtime_error())
}

/// An error from `qr-core`, raised as `Qr::Error`.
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

/// An optional integer, with the qr-core style `invalid <name> <n>` message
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

// ---------------------------------------------------------------------------
// Constructors: Qr.make / Qr.make_micro (also Qr::Code.make / .make_micro)
// ---------------------------------------------------------------------------

/// `Qr.make(text, error: "m", version: nil, mask: nil, eci: nil) -> Qr::Code`
fn make(ruby: &Ruby, args: &[Value]) -> Result<Code, Error> {
    let args = scan_args::<(String,), (), (), (), RHash, ()>(args)?;
    let (text,) = args.required;
    let kw = get_kwargs::<_, (), (Option<Value>, Option<Value>, Option<Value>, Option<Value>), ()>(
        args.keywords,
        &[],
        &["error", "version", "mask", "eci"],
    )?;
    let (error, version, mask, eci) = kw.optional;

    let options = EncodeOptions {
        ec_level: opt_ec_level(ruby, error)?.unwrap_or(EcLevel::M),
        version: opt_u8(ruby, version, "version")?,
        mask: opt_u8(ruby, mask, "mask")?,
        eci: opt_u32(ruby, eci, "ECI assignment number")?,
    };
    let matrix = encode_with(&text, &options).map_err(|e| qr_error(ruby, e.to_string()))?;
    Ok(Code { matrix })
}

/// `Qr.make_micro(text, error: nil, version: nil, mask: nil) -> Qr::Code`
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
// Qr::Code methods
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
}

// ---------------------------------------------------------------------------
// Extension init
// ---------------------------------------------------------------------------

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let qr = ruby.define_module("Qr")?;
    qr.define_error("Error", ruby.exception_standard_error())?;
    let code = qr.define_class("Code", ruby.class_object())?;

    qr.define_module_function("make", function!(make, -1))?;
    qr.define_module_function("make_micro", function!(make_micro, -1))?;

    code.define_singleton_method("make", function!(make, -1))?;
    code.define_singleton_method("make_micro", function!(make_micro, -1))?;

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

    Ok(())
}
