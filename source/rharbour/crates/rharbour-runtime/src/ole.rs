//! OLE automation: COM objects used through `IDispatch`.
//!
//! The VM turns its values into [`Item`]s and back; here an item becomes a
//! `VARIANT` of Windows. On other systems there are no objects and every
//! operation fails with [`E_NOTIMPL`].

use std::borrow::Cow;

/// A result code of COM (`HRESULT`).
pub type Hresult = i32;

const fn code(value: u32) -> Hresult {
    value as Hresult
}

pub const S_OK: Hresult = 0;
pub const E_NOTIMPL: Hresult = code(0x8000_4001);
pub const E_NOINTERFACE: Hresult = code(0x8000_4002);
pub const E_FAIL: Hresult = code(0x8000_4005);
pub const CO_E_CLASSSTRING: Hresult = code(0x8004_01F3);
pub const DISP_E_MEMBERNOTFOUND: Hresult = code(0x8002_0003);
pub const DISP_E_EXCEPTION: Hresult = code(0x8002_0009);

/// Names of the result codes both libraries know (`win_oleErrorText()`,
/// `Ole2TxtError()`).
const NAMES: &[(u32, &str)] = &[
    (0x8004_01F3, "CO_E_CLASSSTRING"),
    (0x8004_000E, "OLE_E_WRONGCOMPOBJ"),
    (0x8004_0151, "REGDB_E_WRITEREGDB"),
    (0x8004_0154, "REGDB_E_CLASSNOTREG"),
    (0x8000_000A, "E_PENDING"),
    (0x8000_4001, "E_NOTIMPL"),
    (0x8000_4002, "E_NOINTERFACE"),
    (0x8000_4003, "E_POINTER"),
    (0x8000_4004, "E_ABORT"),
    (0x8000_4005, "E_FAIL"),
    (0x8000_FFFF, "E_UNEXPECTED"),
    (0x8007_0005, "E_ACCESSDENIED"),
    (0x8007_0006, "E_HANDLE"),
    (0x8007_000E, "E_OUTOFMEMORY"),
    (0x8007_0057, "E_INVALIDARG"),
    (0x8002_0001, "DISP_E_UNKNOWNINTERFACE"),
    (0x8002_0003, "DISP_E_MEMBERNOTFOUND"),
    (0x8002_0004, "DISP_E_PARAMNOTFOUND"),
    (0x8002_0005, "DISP_E_TYPEMISMATCH"),
    (0x8002_0006, "DISP_E_UNKNOWNNAME"),
    (0x8002_0007, "DISP_E_NONAMEDARGS"),
    (0x8002_0008, "DISP_E_BADVARTYPE"),
    (0x8002_0009, "DISP_E_EXCEPTION"),
    (0x8002_000A, "DISP_E_OVERFLOW"),
    (0x8002_000B, "DISP_E_BADINDEX"),
    (0x8002_000C, "DISP_E_UNKNOWNLCID"),
    (0x8002_000D, "DISP_E_ARRAYISLOCKED"),
    (0x8002_000E, "DISP_E_BADPARAMCOUNT"),
    (0x8002_000F, "DISP_E_PARAMNOTOPTIONAL"),
    (0x8002_0010, "DISP_E_BADCALLEE"),
    (0x8002_0011, "DISP_E_NOTACOLLECTION"),
    (0x8002_0012, "DISP_E_DIVBYZERO"),
    (0x8002_0013, "DISP_E_BUFFERTOOSMALL"),
];

/// The name of a result code, or `None` for one without a name here.
pub fn error_name(result: Hresult) -> Option<&'static str> {
    NAMES
        .iter()
        .find_map(|(value, name)| (*value == result as u32).then_some(*name))
}

/// Variant types (`VT_*`).
pub mod vt {
    pub const EMPTY: u16 = 0;
    pub const NULL: u16 = 1;
    pub const I2: u16 = 2;
    pub const I4: u16 = 3;
    pub const R4: u16 = 4;
    pub const R8: u16 = 5;
    pub const CY: u16 = 6;
    pub const DATE: u16 = 7;
    pub const BSTR: u16 = 8;
    pub const DISPATCH: u16 = 9;
    pub const ERROR: u16 = 10;
    pub const BOOL: u16 = 11;
    pub const VARIANT: u16 = 12;
    pub const UNKNOWN: u16 = 13;
    pub const DECIMAL: u16 = 14;
    pub const I1: u16 = 16;
    pub const UI1: u16 = 17;
    pub const UI2: u16 = 18;
    pub const UI4: u16 = 19;
    pub const I8: u16 = 20;
    pub const UI8: u16 = 21;
    pub const INT: u16 = 22;
    pub const UINT: u16 = 23;
    pub const PTR: u16 = 26;
    pub const ARRAY: u16 = 0x2000;
    pub const BYREF: u16 = 0x4000;
    pub const TYPEMASK: u16 = 0x0FFF;
}

/// Members of an object with a fixed number.
pub const DISPID_VALUE: i32 = 0;
pub const DISPID_NEWENUM: i32 = -4;

/// How a member is used (`DISPATCH_*`), the flags of [`Object::invoke`].
pub const METHOD: u16 = 1;
pub const PROPERTY_GET: u16 = 2;
pub const PROPERTY_PUT: u16 = 4;
pub const PROPERTY_PUT_REF: u16 = 8;

/// The day of the date 0 of OLE, 1899-12-30, as a julian day number.
const DATE_BASE: f64 = 2_415_019.0;
const DAY_MILLIS: f64 = 86_400_000.0;

/// A date of OLE from a julian day and milliseconds.
pub fn date_from(julian: i32, millis: i32) -> f64 {
    f64::from(julian) - DATE_BASE + f64::from(millis) / DAY_MILLIS
}

/// The julian day and milliseconds of a date of OLE.
pub fn date_to(date: f64) -> (i32, i32) {
    let whole = date.floor();
    let millis = ((date - whole) * DAY_MILLIS).round() as i32;
    let day = (whole + DATE_BASE) as i32;
    if millis >= 86_400_000 {
        (day + 1, 0)
    } else {
        (day, millis)
    }
}

/// A value on its way to or from an object.
#[derive(Clone, Debug)]
pub enum Item {
    Empty,
    Null,
    Bool(bool),
    /// Passed as 32 bits when it fits, else as 64.
    Int(i64),
    Double(f64),
    /// Text in UTF-16.
    Text(Vec<u16>),
    /// An array of bytes.
    Bytes(Vec<u8>),
    /// A date of OLE.
    Date(f64),
    Object(Object),
    /// An object without `IDispatch`.
    Unknown(Object),
    /// `VT_ERROR`.
    Error(Hresult),
    Pointer(usize),
    /// Elements of the variant type `vt`.
    Array { vt: u16, items: Vec<Item> },
    /// A value whose type the program chose.
    Variant(Variant),
}

/// Why a member could not be used.
#[derive(Clone, Debug, Default)]
pub struct Failure {
    pub result: Hresult,
    /// The number of an exception raised by the object, if not `scode`.
    pub number: u16,
    pub scode: Hresult,
    pub description: Option<Vec<u16>>,
    pub source: Option<Vec<u16>>,
}

impl From<Hresult> for Failure {
    fn from(result: Hresult) -> Self {
        Failure {
            result,
            ..Failure::default()
        }
    }
}

/// An argument of [`Object::invoke`]; one passed by reference is replaced
/// by what the object left in it.
#[derive(Clone, Debug)]
pub struct Argument {
    pub item: Item,
    pub by_ref: bool,
}

/// How arrays of more dimensions become nested arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// The outer array is the first dimension (Harbour): `a[ row, col ]`
    /// of a range of Excel.
    FirstOutside,
    /// The outer array is the last dimension (xHarbour).
    LastOutside,
}

#[cfg(windows)]
pub use sys::*;

#[cfg(windows)]
#[path = "ole_windows.rs"]
mod sys;

#[cfg(not(windows))]
pub use none::*;

/// Systems without COM.
#[cfg(not(windows))]
mod none {
    use super::*;

    /// There are none.
    #[derive(Clone, Debug)]
    pub enum Object {}

    impl Object {
        pub fn address(&self) -> usize {
            match *self {}
        }
        pub fn into_address(self) -> usize {
            match self {}
        }
        pub fn ids(&self, _names: &[Vec<u16>]) -> Result<Vec<i32>, Hresult> {
            match *self {}
        }
        pub fn invoke(
            &self,
            _id: i32,
            _flags: u16,
            _args: &mut [Argument],
            _named: &[(i32, Item)],
            _order: Order,
        ) -> Result<Item, Failure> {
            match *self {}
        }
        pub fn enumerator(&self) -> Result<Enumerator, Hresult> {
            match *self {}
        }
    }

    #[derive(Clone, Debug)]
    pub enum Enumerator {}

    impl Enumerator {
        pub fn next(&self, _order: Order) -> Option<Item> {
            match *self {}
        }
    }

    #[derive(Clone, Debug)]
    pub enum Variant {}

    impl Variant {
        pub fn new(_vt: u16, _item: Option<&Item>, _dims: &[u32]) -> Option<Variant> {
            None
        }
        pub fn vt(&self) -> u16 {
            match *self {}
        }
        pub fn item(&self, _order: Order) -> Item {
            match *self {}
        }
    }

    pub fn initialize() -> Hresult {
        E_NOTIMPL
    }
    pub fn uninitialize() {}
    pub fn live() -> usize {
        0
    }
    pub fn class_id(_name: &[u16]) -> Result<[u8; 16], Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn class_name(_id: &[u8; 16]) -> Option<Vec<u16>> {
        None
    }
    pub fn id_text(_id: &[u8; 16]) -> Option<Vec<u16>> {
        None
    }
    pub fn create(
        _class: &[u8; 16],
        _interface: Option<&[u8; 16]>,
        _license: Option<&[u16]>,
    ) -> Result<Object, Hresult> {
        Err(E_NOTIMPL)
    }
    pub fn active(_class: &[u8; 16], _interface: Option<&[u8; 16]>) -> Result<Object, Hresult> {
        Err(E_NOTIMPL)
    }
    /// # Safety
    /// Nothing is read here.
    pub unsafe fn from_address(_address: usize) -> Option<Object> {
        None
    }
    /// # Safety
    /// Nothing is read here.
    pub unsafe fn release_address(_address: usize) {}
    pub fn message_box(_window: usize, _text: &[u16], _title: &[u16], _style: u32) -> i32 {
        0
    }
    pub fn ansi_to_wide(text: &[u8]) -> Vec<u16> {
        String::from_utf8_lossy(text).encode_utf16().collect()
    }
    pub fn wide_to_ansi(text: &[u16]) -> Vec<u8> {
        String::from_utf16_lossy(text).into_bytes()
    }
}

/// The text of a failure as Harbour shows it: the description of the
/// exception with its number. `None` when the object gave no exception.
pub fn exception_text(failure: &Failure, to_text: impl Fn(&[u16]) -> Vec<u8>) -> Option<Vec<u8>> {
    if failure.result != DISP_E_EXCEPTION {
        return None;
    }
    let mut text = failure.description.as_deref().map(to_text).unwrap_or_default();
    let number: Cow<'static, str> = match failure.number {
        0 => format!(" (0x{:08X})", failure.scode as u32).into(),
        n => format!(" ({n})").into(),
    };
    text.extend_from_slice(number.as_bytes());
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_names() {
        assert_eq!(date_from(2_415_019, 0), 0.0);
        assert_eq!(date_to(1.5), (2_415_020, 43_200_000));
        assert_eq!(date_to(date_from(2_461_404, 86_399_999)), (2_461_404, 86_399_999));
        assert_eq!(error_name(DISP_E_EXCEPTION), Some("DISP_E_EXCEPTION"));
        assert_eq!(error_name(S_OK), None);
    }
}
