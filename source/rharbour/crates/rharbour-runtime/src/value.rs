//! Runtime values.
//!
//! Numbers carry their display width and decimals like xHarbour items, so
//! that `?` and `Str()` print them the same way. Strings are bytes in the
//! runtime code page (UTF-8 until code pages arrive in milestone M2).

use crate::bytes::Bytes;
use crate::heap::{ArrayRef, BlockRef, CellRef, HashRef, ObjectRef};
use crate::pointer::Pointer;
use crate::numfmt::{self, Num};
use crate::Settings;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Logical(bool),
    Int {
        value: i64,
        width: u16,
    },
    Double {
        value: f64,
        width: u16,
        decimals: u16,
    },
    /// Bytes of a string; `true` marks the value of a memo field
    /// (`HB_IT_MEMO`: `ValType()` "M"), which other operations drop.
    String(Bytes, bool),
    /// Date as a julian day number; 0 is the empty date.
    Date(i32),
    /// Timestamp (xHarbour `HB_IT_TIMEFLAG`): julian day and milliseconds
    /// since midnight.
    Timestamp {
        julian: i32,
        millis: i32,
    },
    /// Reference to an array on the heap; copies share the array.
    Array(ArrayRef),
    Block(BlockRef),
    /// An instance of a class, such as an `Error` object.
    Object(ObjectRef),
    /// Reference to a hash table; copies share the hash.
    Hash(HashRef),
    /// A function reference (`@name()`, xHarbour `HB_IT_POINTER` to a
    /// symbol): the VM's number of the symbol.
    Func(u32),
    /// An address outside of the runtime (`HB_IT_POINTER`): a library, a
    /// function of a library, memory of a called function, a COM object.
    Pointer(Rc<Pointer>),
    /// Reference to a variable cell (`@x`, captured variables). Only
    /// variable slots and call arguments hold it; loads see through it.
    Ref(CellRef),
}

/// `HB_DBL_LENGTH`: default width of a double.
pub fn double_length(value: f64) -> u16 {
    if value > 9_999_999_999.0 || value < -999_999_999.0 {
        20
    } else {
        10
    }
}

fn fits_i32(value: i64) -> bool {
    i32::try_from(value).is_ok()
}

impl Value {
    pub fn string(bytes: impl AsRef<[u8]>) -> Value {
        Value::String(Bytes::from(bytes.as_ref()), false)
    }

    /// The text of a memo field (`hb_itemSetCMemo()`): a string whose
    /// `ValType()` is "M".
    pub fn memo(bytes: impl AsRef<[u8]>) -> Value {
        Value::String(Bytes::from(bytes.as_ref()), true)
    }

    /// Integer literal pushed by the compiler (`hb_vmCalcIntWidth`).
    pub fn int_const(value: i64) -> Value {
        let mut width = 20;
        if value > -1_000_000_000 {
            width = 10;
            let mut rest = value;
            while rest >= 1_000_000_000 {
                width += 1;
                rest /= 10;
            }
        }
        Value::Int { value, width }
    }

    /// Integer stored by `hb_itemPutNInt` (results of `+` and `-`).
    pub fn int_put(value: i64) -> Value {
        let width = if fits_i32(value) {
            if !(-999_999_999..=999_999_999).contains(&value) {
                20
            } else {
                10
            }
        } else {
            long_length(value)
        };
        Value::Int { value, width }
    }

    /// Integer pushed by `hb_vmPushNumInt` (results of `*`, `%`, negation).
    pub fn int_push(value: i64) -> Value {
        let width = if fits_i32(value) {
            if value < -999_999_999 {
                20
            } else {
                10
            }
        } else {
            long_length(value)
        };
        Value::Int { value, width }
    }

    /// Integer with an explicit width (`hb_itemPutNIntLen`); a width
    /// outside 1..=99 means the default width.
    pub fn int_len(value: i64, width: i32) -> Value {
        if (1..=99).contains(&width) {
            Value::Int {
                value,
                width: width as u16,
            }
        } else {
            Value::int_put(value)
        }
    }

    /// A pointer that owns nothing.
    pub fn pointer(address: usize) -> Value {
        Value::Pointer(Rc::new(Pointer::new(address)))
    }

    /// Double with an explicit width and decimals (`hb_itemPutNDLen`). A
    /// width outside 1..=99 means the default width, negative decimals
    /// mean SET DECIMALS (`set_decimals`).
    pub fn double_len(value: f64, width: i32, decimals: i32, set_decimals: u16) -> Value {
        let width = if (1..=99).contains(&width) {
            width as u16
        } else {
            double_length(value)
        };
        let decimals = if decimals < 0 {
            set_decimals
        } else {
            decimals as u16
        };
        Value::Double {
            value,
            width,
            decimals,
        }
    }

    /// Number from a double (`hb_itemPutNLen`): an integer when there are
    /// no decimals and the value is integral, otherwise a double.
    pub fn num_len(value: f64, width: i32, decimals: i32, set_decimals: u16) -> Value {
        let width = if (1..=99).contains(&width) {
            width
        } else {
            i32::from(double_length(value))
        };
        let decimals = if decimals < 0 {
            i32::from(set_decimals)
        } else {
            decimals
        };
        if decimals == 0 {
            let int = value as i64;
            if int as f64 == value {
                return Value::int_len(int, width);
            }
        }
        Value::double_len(value, width, decimals, set_decimals)
    }

    /// Double with the default width for its value.
    pub fn double(value: f64, decimals: u16) -> Value {
        Value::Double {
            value,
            width: double_length(value),
            decimals,
        }
    }

    /// `ValType()` letter.
    pub fn type_letter(&self) -> char {
        match self {
            Value::Nil => 'U',
            Value::Logical(_) => 'L',
            Value::Int { .. } | Value::Double { .. } => 'N',
            Value::String(_, true) => 'M',
            Value::String(..) => 'C',
            Value::Date(_) => 'D',
            Value::Timestamp { .. } => 'T',
            Value::Array(_) => 'A',
            Value::Block(_) => 'B',
            Value::Object(_) => 'O',
            Value::Hash(_) => 'H',
            Value::Func(_) | Value::Pointer(_) => 'P',
            Value::Ref(_) => 'U',
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Value::Int { .. } | Value::Double { .. })
    }

    /// Numeric value of an argument as xHarbour's `hb_param( n,
    /// HB_IT_NUMERIC )` and `hb_parnd()` read it: numbers, dates (their
    /// julian day) and one-character strings (the byte code).
    pub fn param_num(&self) -> Option<f64> {
        match self {
            Value::Date(julian) => Some(f64::from(*julian)),
            Value::String(s, _) if s.len() == 1 => Some(f64::from(s[0])),
            _ => self.as_f64(),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int { value, .. } => Some(*value as f64),
            Value::Double { value, .. } => Some(*value),
            _ => None,
        }
    }

    /// Decimals of a number (0 for integers).
    pub fn decimals(&self) -> u16 {
        match self {
            Value::Double { decimals, .. } => *decimals,
            _ => 0,
        }
    }

    pub fn num(&self) -> Option<(Num, u16, u16)> {
        match self {
            Value::Int { value, width } => Some((Num::Int(*value), *width, 0)),
            Value::Double {
                value,
                width,
                decimals,
            } => Some((Num::Double(*value), *width, *decimals)),
            _ => None,
        }
    }

    /// Text shown by `?`, `QOut()` and `QQOut()` (`hb_itemString`).
    pub fn to_display_bytes(&self, settings: &Settings) -> Vec<u8> {
        match self {
            Value::Nil => b"NIL".to_vec(),
            Value::Logical(v) => {
                if *v {
                    b"T".to_vec()
                } else {
                    b"F".to_vec()
                }
            }
            Value::String(s, _) => s.to_vec(),
            Value::Date(julian) => {
                crate::date::format(&crate::date::to_dtos(*julian), &settings.date_format)
            }
            Value::Timestamp { julian, millis } => {
                let mut text =
                    crate::date::format(&crate::date::to_dtos(*julian), &settings.date_format);
                text.push(b' ');
                text.extend(crate::date::time_format(*millis, &settings.time_format));
                text
            }
            Value::Pointer(pointer) => pointer.text().into_bytes(),
            // hb_itemString() has no text for arrays.
            Value::Array(_)
            | Value::Block(_)
            | Value::Object(_)
            | Value::Hash(_)
            | Value::Func(_)
            | Value::Ref(_) => Vec::new(),
            Value::Int { .. } | Value::Double { .. } => {
                let (num, width, decimals) = self.num().expect("numeric");
                let fixed = settings.fixed.then_some(settings.decimals);
                numfmt::item_str(num, width, decimals, fixed, None, None)
            }
        }
    }
}

fn long_length(value: i64) -> u16 {
    if !(-999_999_999..=9_999_999_999).contains(&value) {
        20
    } else {
        10
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(v: Value) -> String {
        String::from_utf8(v.to_display_bytes(&Settings::default())).unwrap()
    }

    #[test]
    fn display_follows_item_width() {
        assert_eq!(shown(Value::int_const(42)), "        42");
        assert_eq!(shown(Value::int_const(12_345_678_901)), " 12345678901");
        assert_eq!(
            shown(Value::Double {
                value: 3.25,
                width: 10,
                decimals: 2
            }),
            "         3.25"
        );
        assert_eq!(shown(Value::Nil), "NIL");
        assert_eq!(shown(Value::Logical(true)), "T");
        assert_eq!(shown(Value::string("abc")), "abc");
    }

    #[test]
    fn fixed_mode_uses_set_decimals() {
        let settings = Settings {
            fixed: true,
            ..Settings::default()
        };
        let text = Value::int_const(7).to_display_bytes(&settings);
        assert_eq!(text, b"         7.00");
    }
}
