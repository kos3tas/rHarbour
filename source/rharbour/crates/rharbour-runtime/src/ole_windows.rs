//! OLE automation on Windows: the COM interfaces called through their
//! tables of functions.

use super::*;
use std::cell::Cell;
use std::ffi::c_void;
use std::fmt;
use std::ptr::{null, null_mut};

type Guid = [u8; 16];
type Ptr = *mut c_void;

/// `{xxxxxxxx-0000-0000-C000-000000000046}`, the family of the standard
/// interfaces.
const fn standard(first: u32) -> Guid {
    let f = first.to_le_bytes();
    [f[0], f[1], f[2], f[3], 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46]
}

const IID_IUNKNOWN: Guid = standard(0);
const IID_IDISPATCH: Guid = standard(0x0002_0400);
const IID_IENUMVARIANT: Guid = standard(0x0002_0404);
const IID_NULL: Guid = [0; 16];
/// `{B196B28F-BAB4-101A-B69C-00AA00341D07}`
const IID_ICLASSFACTORY2: Guid = [
    0x8F, 0xB2, 0x96, 0xB1, 0xB4, 0xBA, 0x1A, 0x10, 0xB6, 0x9C, 0x00, 0xAA, 0x00, 0x34, 0x1D, 0x07,
];

const CLSCTX_SERVER: u32 = 1 | 4 | 16;
const LOCALE_USER_DEFAULT: u32 = 0x0400;
const DISPID_PROPERTYPUT: i32 = -3;

/// `VARIANT`: a type and a union of the size of two pointers. A decimal
/// lies over the whole of it.
#[repr(C, align(8))]
struct Raw {
    vt: u16,
    reserved: [u16; 3],
    data: [usize; 2],
}

const EMPTY_RAW: Raw = Raw {
    vt: vt::EMPTY,
    reserved: [0; 3],
    data: [0; 2],
};

#[repr(C)]
struct Bound {
    elements: u32,
    lower: i32,
}

#[repr(C)]
struct DispParams {
    args: *mut Raw,
    named: *mut i32,
    count: u32,
    named_count: u32,
}

#[repr(C)]
struct ExcepInfo {
    code: u16,
    reserved: u16,
    source: *mut u16,
    description: *mut u16,
    help_file: *mut u16,
    help_context: u32,
    reserved_ptr: Ptr,
    fill_in: Option<unsafe extern "system" fn(*mut ExcepInfo) -> Hresult>,
    scode: Hresult,
}

#[link(name = "ole32")]
extern "system" {
    fn OleInitialize(reserved: Ptr) -> Hresult;
    fn OleUninitialize();
    fn CLSIDFromString(text: *const u16, id: *mut Guid) -> Hresult;
    fn CLSIDFromProgID(text: *const u16, id: *mut Guid) -> Hresult;
    fn ProgIDFromCLSID(id: *const Guid, text: *mut *mut u16) -> Hresult;
    fn StringFromCLSID(id: *const Guid, text: *mut *mut u16) -> Hresult;
    fn CoTaskMemFree(memory: Ptr);
    fn CoCreateInstance(class: *const Guid, outer: Ptr, context: u32, interface: *const Guid, object: *mut Ptr)
        -> Hresult;
    fn CoGetClassObject(class: *const Guid, context: u32, server: Ptr, interface: *const Guid, object: *mut Ptr)
        -> Hresult;
}

#[link(name = "oleaut32")]
extern "system" {
    fn GetActiveObject(class: *const Guid, reserved: Ptr, object: *mut Ptr) -> Hresult;
    fn SysAllocStringLen(text: *const u16, length: u32) -> *mut u16;
    fn SysFreeString(text: *mut u16);
    fn SysStringLen(text: *const u16) -> u32;
    fn VariantClear(variant: *mut Raw) -> Hresult;
    fn VariantCopy(target: *mut Raw, source: *const Raw) -> Hresult;
    fn VarCyFromR8(value: f64, target: *mut i64) -> Hresult;
    fn VarR8FromCy(value: i64, target: *mut f64) -> Hresult;
    fn VarDecFromR8(value: f64, target: *mut Raw) -> Hresult;
    fn VarR8FromDec(value: *const Raw, target: *mut f64) -> Hresult;
    fn SafeArrayCreate(vt: u16, dims: u32, bounds: *const Bound) -> Ptr;
    fn SafeArrayDestroy(array: Ptr) -> Hresult;
    fn SafeArrayGetDim(array: Ptr) -> u32;
    fn SafeArrayGetLBound(array: Ptr, dim: u32, bound: *mut i32) -> Hresult;
    fn SafeArrayGetUBound(array: Ptr, dim: u32, bound: *mut i32) -> Hresult;
    fn SafeArrayGetElement(array: Ptr, index: *const i32, value: Ptr) -> Hresult;
    fn SafeArrayPutElement(array: Ptr, index: *const i32, value: Ptr) -> Hresult;
    fn SafeArrayAccessData(array: Ptr, data: *mut Ptr) -> Hresult;
    fn SafeArrayUnaccessData(array: Ptr) -> Hresult;
}

#[link(name = "kernel32")]
extern "system" {
    fn MultiByteToWideChar(page: u32, flags: u32, text: *const u8, length: i32, wide: *mut u16, size: i32) -> i32;
    fn WideCharToMultiByte(
        page: u32,
        flags: u32,
        wide: *const u16,
        length: i32,
        text: *mut u8,
        size: i32,
        default: *const u8,
        used: *mut i32,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(window: usize, text: *const u16, title: *const u16, style: u32) -> i32;
}

/// Objects, enumerators and variants held by the program.
static LIVE: crate::threads::Table<Cell<usize>> = crate::threads::Table::new("ole", Cell::default);

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

/// How many objects the program holds; its garbage is collected sooner
/// then, so that the servers can end.
pub fn live() -> usize {
    LIVE.with(Cell::get)
}

/// Starts OLE on this thread, once.
pub fn initialize() -> Hresult {
    if STARTED.get() {
        return S_OK;
    }
    let result = unsafe { OleInitialize(null_mut()) };
    // S_FALSE: it was started already and must be ended as well.
    STARTED.set(result >= 0);
    result
}

/// Ends OLE; the objects must be released before.
pub fn uninitialize() {
    if STARTED.replace(false) {
        unsafe { OleUninitialize() };
    }
}

/// A COM interface; a copy is a reference more.
struct Interface(Ptr);

impl Interface {
    /// Takes over the reference in `ptr`.
    unsafe fn take(ptr: Ptr) -> Option<Interface> {
        if ptr.is_null() {
            return None;
        }
        LIVE.with(|live| live.set(live.get() + 1));
        Some(Interface(ptr))
    }

    /// Makes a reference of its own.
    unsafe fn share(ptr: Ptr) -> Option<Interface> {
        if !ptr.is_null() {
            let add_ref: unsafe extern "system" fn(Ptr) -> u32 = method(ptr, 1);
            add_ref(ptr);
        }
        Self::take(ptr)
    }

    fn query(&self, interface: &Guid) -> Result<Interface, Hresult> {
        unsafe {
            let query: unsafe extern "system" fn(Ptr, *const Guid, *mut Ptr) -> Hresult = method(self.0, 0);
            let mut found = null_mut();
            match query(self.0, interface, &mut found) {
                S_OK => Interface::take(found).ok_or(E_NOINTERFACE),
                error => Err(error),
            }
        }
    }
}

/// Function `index` of the table of an interface.
unsafe fn method<F: Copy>(object: Ptr, index: usize) -> F {
    let table = *object.cast::<*const Ptr>();
    std::mem::transmute_copy::<Ptr, F>(&*table.add(index))
}

impl Clone for Interface {
    fn clone(&self) -> Self {
        unsafe { Interface::share(self.0).expect("not null") }
    }
}

impl Drop for Interface {
    fn drop(&mut self) {
        LIVE.with(|live| live.set(live.get() - 1));
        unsafe {
            let release: unsafe extern "system" fn(Ptr) -> u32 = method(self.0, 2);
            release(self.0);
        }
    }
}

/// An object with `IDispatch` (or any interface, in [`Item::Unknown`]).
#[derive(Clone)]
pub struct Object(Interface);

impl fmt::Debug for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Object({:p})", self.0 .0)
    }
}

/// `IEnumVARIANT`, the elements of a collection.
#[derive(Clone)]
pub struct Enumerator(Interface);

impl fmt::Debug for Enumerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Enumerator({:p})", self.0 .0)
    }
}

impl Enumerator {
    pub fn next(&self, order: Order) -> Option<Item> {
        let mut variant = Variant(EMPTY_RAW);
        unsafe {
            let next: unsafe extern "system" fn(Ptr, u32, *mut Raw, *mut u32) -> Hresult = method(self.0 .0, 3);
            (next(self.0 .0, 1, &mut variant.0, null_mut()) == S_OK).then(|| variant.item(order))
        }
    }
}

impl Object {
    pub fn address(&self) -> usize {
        self.0 .0 as usize
    }

    /// The address of the object with a reference the caller now owns.
    pub fn into_address(self) -> usize {
        let object = std::mem::ManuallyDrop::new(self);
        LIVE.with(|live| live.set(live.get() - 1));
        object.address()
    }

    /// The number of a member and of its named arguments.
    pub fn ids(&self, names: &[Vec<u16>]) -> Result<Vec<i32>, Hresult> {
        let names: Vec<Vec<u16>> = names.iter().map(|n| terminated(n)).collect();
        let pointers: Vec<*const u16> = names.iter().map(|n| n.as_ptr()).collect();
        let mut ids = vec![0; names.len()];
        let result = unsafe {
            let get_ids: unsafe extern "system" fn(
                Ptr,
                *const Guid,
                *const *const u16,
                u32,
                u32,
                *mut i32,
            ) -> Hresult = method(self.0 .0, 5);
            get_ids(
                self.0 .0,
                &IID_NULL,
                pointers.as_ptr(),
                pointers.len() as u32,
                LOCALE_USER_DEFAULT,
                ids.as_mut_ptr(),
            )
        };
        if result == S_OK {
            Ok(ids)
        } else {
            Err(result)
        }
    }

    /// Uses member `id`. With one of the `PROPERTY_PUT` flags the last
    /// argument is the new value. `named` are arguments given by name.
    pub fn invoke(
        &self,
        id: i32,
        flags: u16,
        args: &mut [Argument],
        named: &[(i32, Item)],
        order: Order,
    ) -> Result<Item, Failure> {
        // Arguments go from the last to the first, the named ones ahead.
        let mut holders: Vec<Variant> = args.iter().rev().map(|a| Variant::from_item(&a.item)).collect();
        let mut variants: Vec<Variant> = named.iter().map(|(_, item)| Variant::from_item(item)).collect();
        for (holder, arg) in holders.iter_mut().zip(args.iter().rev()) {
            variants.push(if arg.by_ref {
                holder.reference()
            } else {
                std::mem::replace(holder, Variant(EMPTY_RAW))
            });
        }
        let mut ids: Vec<i32> = named.iter().map(|(id, _)| *id).collect();
        if flags & (PROPERTY_PUT | PROPERTY_PUT_REF) != 0 {
            ids.push(DISPID_PROPERTYPUT);
        }
        let mut params = DispParams {
            args: variants.as_mut_ptr().cast(),
            named: ids.as_mut_ptr(),
            count: variants.len() as u32,
            named_count: ids.len() as u32,
        };
        let mut result = Variant(EMPTY_RAW);
        let mut exception = ExcepInfo {
            code: 0,
            reserved: 0,
            source: null_mut(),
            description: null_mut(),
            help_file: null_mut(),
            help_context: 0,
            reserved_ptr: null_mut(),
            fill_in: None,
            scode: 0,
        };
        let mut wrong = 0u32;
        let done = unsafe {
            let invoke: unsafe extern "system" fn(
                Ptr,
                i32,
                *const Guid,
                u32,
                u16,
                *mut DispParams,
                *mut Raw,
                *mut ExcepInfo,
                *mut u32,
            ) -> Hresult = method(self.0 .0, 6);
            let put = flags & (PROPERTY_PUT | PROPERTY_PUT_REF) != 0;
            invoke(
                self.0 .0,
                id,
                &IID_NULL,
                LOCALE_USER_DEFAULT,
                flags,
                &mut params,
                if put { null_mut() } else { &mut result.0 },
                &mut exception,
                &mut wrong,
            )
        };
        for (variant, arg) in variants[named.len()..].iter().zip(args.iter_mut().rev()) {
            if arg.by_ref {
                arg.item = variant.item(order);
            }
        }
        // References lead to the holders: nothing of theirs to free.
        for variant in &mut variants {
            if variant.0.vt & vt::BYREF != 0 {
                variant.0 = EMPTY_RAW;
            }
        }
        if done == S_OK {
            return Ok(result.item(order));
        }
        let mut failure = Failure::from(done);
        unsafe {
            if done == DISP_E_EXCEPTION {
                if let Some(fill_in) = exception.fill_in {
                    fill_in(&mut exception);
                }
                failure.number = exception.code;
                failure.scode = exception.scode;
                failure.description = text_of(exception.description);
                failure.source = text_of(exception.source);
            }
            for text in [exception.source, exception.description, exception.help_file] {
                SysFreeString(text);
            }
        }
        if done > 0 {
            // A success with a note, such as S_FALSE.
            return Ok(result.item(order));
        }
        Err(failure)
    }

    /// The elements of a collection.
    pub fn enumerator(&self) -> Result<Enumerator, Hresult> {
        let get = PROPERTY_GET | METHOD;
        let list = self
            .invoke(DISPID_NEWENUM, get, &mut [], &[], Order::FirstOutside)
            .map_err(|failure| failure.result)?;
        match list {
            Item::Unknown(object) | Item::Object(object) => object.0.query(&IID_IENUMVARIANT).map(Enumerator),
            _ => Err(E_FAIL),
        }
    }
}

/// Text with the ending zero.
fn terminated(text: &[u16]) -> Vec<u16> {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    text[..end].iter().copied().chain([0]).collect()
}

unsafe fn text_of(text: *const u16) -> Option<Vec<u16>> {
    if text.is_null() {
        return None;
    }
    Some(std::slice::from_raw_parts(text, SysStringLen(text) as usize).to_vec())
}

/// A `VARIANT` with what it holds.
#[repr(transparent)]
pub struct Variant(Raw);

impl Clone for Variant {
    fn clone(&self) -> Self {
        let mut copy = Variant(EMPTY_RAW);
        unsafe { VariantCopy(&mut copy.0, &self.0) };
        copy
    }
}

impl Drop for Variant {
    fn drop(&mut self) {
        unsafe { VariantClear(&mut self.0) };
    }
}

impl fmt::Debug for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Variant({:#x})", self.0.vt)
    }
}

/// Numbers an item can become.
fn whole(item: &Item) -> Option<i64> {
    match item {
        Item::Int(v) => Some(*v),
        Item::Double(v) => Some(*v as i64),
        _ => None,
    }
}

fn real(item: &Item) -> Option<f64> {
    match item {
        Item::Int(v) => Some(*v as f64),
        Item::Double(v) => Some(*v),
        _ => None,
    }
}

impl Variant {
    unsafe fn data<T>(&mut self) -> *mut T {
        self.0.data.as_mut_ptr().cast()
    }

    /// A simple variant of type `vt`.
    fn scalar<T>(vt: u16, value: T) -> Variant {
        let mut variant = Variant(EMPTY_RAW);
        variant.0.vt = vt;
        unsafe { variant.data::<T>().write(value) };
        variant
    }

    fn text(text: &[u16]) -> Variant {
        let text = unsafe { SysAllocStringLen(text.as_ptr(), text.len() as u32) };
        Variant::scalar(vt::BSTR, text)
    }

    fn object(vt: u16, object: &Object) -> Variant {
        // The variant owns a reference of its own; it is not counted
        // among the live objects.
        unsafe {
            let add_ref: unsafe extern "system" fn(Ptr) -> u32 = method(object.0 .0, 1);
            add_ref(object.0 .0);
        }
        Variant::scalar(vt, object.0 .0)
    }

    fn from_item(item: &Item) -> Variant {
        match item {
            Item::Empty => Variant(EMPTY_RAW),
            Item::Null => Variant::scalar(vt::NULL, 0u8),
            Item::Bool(v) => Variant::scalar(vt::BOOL, if *v { -1i16 } else { 0 }),
            Item::Int(v) => match i32::try_from(*v) {
                Ok(v) => Variant::scalar(vt::I4, v),
                Err(_) => Variant::scalar(vt::I8, *v),
            },
            Item::Double(v) => Variant::scalar(vt::R8, *v),
            Item::Text(text) => Variant::text(text),
            Item::Date(date) => Variant::scalar(vt::DATE, *date),
            Item::Object(object) => Variant::object(vt::DISPATCH, object),
            Item::Unknown(object) => Variant::object(vt::UNKNOWN, object),
            Item::Error(code) => Variant::scalar(vt::ERROR, *code),
            Item::Pointer(address) => Variant::scalar(vt::PTR, *address),
            Item::Variant(variant) => variant.clone(),
            Item::Bytes(bytes) => Variant::array(vt::UI1, item, &[bytes.len() as u32]),
            Item::Array { vt, items } => Variant::array(*vt, item, &[items.len() as u32]),
        }
    }

    /// A variant of the type the program asks for, `None` when the value
    /// does not suit it. `dims` are the sizes of an array.
    pub fn new(wanted: u16, item: Option<&Item>, dims: &[u32]) -> Option<Variant> {
        let array = matches!(item, Some(Item::Array { .. })) && wanted & !vt::TYPEMASK == 0;
        if array || wanted & !vt::TYPEMASK == vt::ARRAY {
            let element = wanted & vt::TYPEMASK;
            let length = match item {
                Some(Item::Array { items, .. }) => items.len(),
                Some(Item::Bytes(bytes)) => bytes.len(),
                Some(Item::Text(text)) => text.len(),
                None | Some(Item::Empty) => 0,
                _ => return None,
            };
            let default = [length as u32];
            let dims = if dims.is_empty() { &default } else { dims };
            let variant = Variant::array(element, item.unwrap_or(&Item::Empty), dims);
            return (variant.0.vt != vt::EMPTY).then_some(variant);
        }
        if wanted == vt::VARIANT {
            return Some(item.map_or(Variant(EMPTY_RAW), Variant::from_item));
        }
        let zero = Item::Int(0);
        let number = item.filter(|i| !matches!(i, Item::Empty)).unwrap_or(&zero);
        Some(match wanted {
            vt::EMPTY => Variant(EMPTY_RAW),
            vt::NULL => Variant::scalar(vt::NULL, 0u8),
            vt::BOOL => match item {
                None | Some(Item::Empty) => Variant::scalar(vt::BOOL, 0i16),
                Some(Item::Bool(v)) => Variant::scalar(vt::BOOL, if *v { -1i16 } else { 0 }),
                _ => return None,
            },
            vt::I1 => Variant::scalar(wanted, whole(number)? as i8),
            vt::UI1 => Variant::scalar(wanted, whole(number)? as u8),
            vt::I2 => Variant::scalar(wanted, whole(number)? as i16),
            vt::UI2 => Variant::scalar(wanted, whole(number)? as u16),
            vt::I4 | vt::INT | vt::ERROR => Variant::scalar(wanted, whole(number)? as i32),
            vt::UI4 | vt::UINT => Variant::scalar(wanted, whole(number)? as u32),
            vt::I8 => Variant::scalar(wanted, whole(number)?),
            vt::UI8 => Variant::scalar(wanted, whole(number)? as u64),
            vt::R4 => Variant::scalar(wanted, real(number)? as f32),
            vt::R8 => Variant::scalar(wanted, real(number)?),
            vt::CY => {
                let mut value = 0i64;
                unsafe { VarCyFromR8(real(number)?, &mut value) };
                Variant::scalar(wanted, value)
            }
            vt::DECIMAL => {
                let mut variant = Variant(EMPTY_RAW);
                unsafe { VarDecFromR8(real(number)?, &mut variant.0) };
                variant.0.vt = vt::DECIMAL;
                variant
            }
            vt::DATE => match item {
                None | Some(Item::Empty) => Variant::scalar(vt::DATE, date_from(0, 0)),
                Some(Item::Date(date)) => Variant::scalar(vt::DATE, *date),
                _ => return None,
            },
            vt::BSTR => match item {
                None | Some(Item::Empty) => Variant::text(&[]),
                Some(Item::Text(text)) => Variant::text(text),
                _ => return None,
            },
            vt::DISPATCH => match item {
                Some(Item::Object(object)) => Variant::object(vt::DISPATCH, object),
                _ => return None,
            },
            vt::UNKNOWN => match item {
                Some(Item::Object(object) | Item::Unknown(object)) => {
                    let list = object.0.query(&IID_IENUMVARIANT).or_else(|_| object.0.query(&IID_IUNKNOWN));
                    Variant::object(vt::UNKNOWN, &Object(list.ok()?))
                }
                _ => return None,
            },
            _ => return None,
        })
    }

    /// An array of elements of type `element`; empty when it cannot be
    /// made of the item.
    fn array(element: u16, item: &Item, dims: &[u32]) -> Variant {
        let bounds: Vec<Bound> = dims.iter().map(|&elements| Bound { elements, lower: 0 }).collect();
        unsafe {
            let array = SafeArrayCreate(element, dims.len() as u32, bounds.as_ptr());
            if array.is_null() {
                return Variant(EMPTY_RAW);
            }
            let mut index = vec![0i32; dims.len()];
            if !fill(array, element, item, dims, 0, &mut index) {
                SafeArrayDestroy(array);
                return Variant(EMPTY_RAW);
            }
            Variant::scalar(vt::ARRAY | element, array)
        }
    }

    /// A variant that leads to the value of this one.
    fn reference(&mut self) -> Variant {
        let own = self.0.vt;
        if own & vt::BYREF != 0 {
            return Variant(Raw {
                vt: own,
                reserved: [0; 3],
                data: self.0.data,
            });
        }
        let whole: *mut Raw = &mut self.0;
        match own {
            vt::EMPTY | vt::NULL | vt::DECIMAL | vt::PTR => {
                Variant::scalar(vt::VARIANT | vt::BYREF, whole as usize)
            }
            _ => {
                let data = unsafe { self.data::<u8>() } as usize;
                Variant::scalar(own | vt::BYREF, data)
            }
        }
    }

    pub fn vt(&self) -> u16 {
        self.0.vt
    }

    /// The value for the program. Numbers keep their value whatever their
    /// size and sign.
    pub fn item(&self, order: Order) -> Item {
        unsafe { read(&self.0, order) }
    }
}

unsafe fn fill(array: Ptr, element: u16, item: &Item, dims: &[u32], level: usize, index: &mut [i32]) -> bool {
    let size = dims[level] as usize;
    if level + 1 < dims.len() {
        return match item {
            Item::Empty => true,
            Item::Array { items, .. } => items.iter().take(size).enumerate().all(|(i, inner)| {
                index[level] = i as i32;
                fill(array, element, inner, dims, level + 1, index)
            }),
            _ => false,
        };
    }
    let bytes: Vec<Item>;
    let items = match item {
        Item::Empty => return true,
        Item::Array { items, .. } => items,
        Item::Bytes(data) if element == vt::UI1 || element == vt::I1 => {
            let mut target = null_mut();
            if dims.len() == 1 && SafeArrayAccessData(array, &mut target) == S_OK {
                std::ptr::copy_nonoverlapping(data.as_ptr(), target.cast(), data.len().min(size));
                SafeArrayUnaccessData(array);
                return true;
            }
            return false;
        }
        Item::Bytes(data) => {
            bytes = data.iter().map(|&b| Item::Int(b.into())).collect();
            &bytes
        }
        _ => return false,
    };
    for (i, item) in items.iter().take(size).enumerate() {
        index[level] = i as i32;
        let mut value = if element == vt::VARIANT {
            Variant::from_item(item)
        } else {
            match Variant::new(element, Some(item), &[]) {
                Some(value) => value,
                None => return false,
            }
        };
        let source: Ptr = match element {
            vt::VARIANT | vt::DECIMAL => std::ptr::addr_of_mut!(value.0).cast(),
            // Texts and objects are passed as the pointers they are.
            vt::BSTR | vt::DISPATCH | vt::UNKNOWN => value.0.data[0] as Ptr,
            _ => value.data(),
        };
        if SafeArrayPutElement(array, index.as_ptr(), source) != S_OK {
            return false;
        }
    }
    true
}

unsafe fn read(raw: &Raw, order: Order) -> Item {
    let by_ref = raw.vt & vt::BYREF != 0;
    let own = raw.vt & !vt::BYREF;
    let data: *const c_void = if by_ref {
        raw.data[0] as *const c_void
    } else {
        raw.data.as_ptr().cast()
    };
    if data.is_null() {
        return Item::Empty;
    }
    macro_rules! get {
        ($type:ty) => {
            data.cast::<$type>().read_unaligned()
        };
    }
    match own {
        vt::EMPTY => Item::Empty,
        vt::NULL => Item::Null,
        vt::VARIANT if by_ref => read(&*data.cast::<Raw>(), order),
        vt::BOOL => Item::Bool(get!(i16) != 0),
        vt::I1 => Item::Int(get!(i8).into()),
        vt::UI1 => Item::Int(get!(u8).into()),
        vt::I2 => Item::Int(get!(i16).into()),
        vt::UI2 => Item::Int(get!(u16).into()),
        vt::I4 | vt::INT => Item::Int(get!(i32).into()),
        vt::UI4 | vt::UINT => Item::Int(get!(u32).into()),
        vt::I8 | vt::UI8 => Item::Int(get!(i64)),
        vt::ERROR => Item::Error(get!(i32)),
        vt::R4 => Item::Double(get!(f32).into()),
        vt::R8 => Item::Double(get!(f64)),
        vt::DATE => Item::Date(get!(f64)),
        vt::CY => {
            let mut value = 0.0;
            VarR8FromCy(get!(i64), &mut value);
            Item::Double(value)
        }
        vt::DECIMAL => {
            let mut value = 0.0;
            let decimal: *const Raw = if by_ref { data.cast() } else { raw };
            VarR8FromDec(decimal, &mut value);
            Item::Double(value)
        }
        vt::BSTR => Item::Text(text_of(get!(*const u16)).unwrap_or_default()),
        vt::DISPATCH => Interface::share(get!(Ptr)).map_or(Item::Empty, |o| Item::Object(Object(o))),
        vt::UNKNOWN => match Interface::share(get!(Ptr)) {
            Some(object) => match object.query(&IID_IDISPATCH) {
                Ok(object) => Item::Object(Object(object)),
                Err(_) => Item::Unknown(Object(object)),
            },
            None => Item::Empty,
        },
        vt::PTR => Item::Pointer(get!(usize)),
        _ if own & vt::ARRAY != 0 => {
            let array = get!(Ptr);
            let element = own & !vt::ARRAY;
            if array.is_null() {
                return Item::Array { vt: element, items: Vec::new() };
            }
            let dims = SafeArrayGetDim(array);
            read_array(array, element, dims, 0, &mut vec![0; dims as usize], order)
        }
        _ => Item::Empty,
    }
}

/// The part of an array at `index`, whose first `level` levels (outer
/// arrays) are set.
unsafe fn read_array(array: Ptr, element: u16, dims: u32, level: u32, index: &mut [i32], order: Order) -> Item {
    let empty = || Item::Array { vt: element, items: Vec::new() };
    if dims == 0 {
        return empty();
    }
    let dim = match order {
        Order::FirstOutside => level,
        Order::LastOutside => dims - 1 - level,
    };
    let (mut from, mut to) = (0, -1);
    if SafeArrayGetLBound(array, dim + 1, &mut from) != S_OK || SafeArrayGetUBound(array, dim + 1, &mut to) != S_OK {
        return empty();
    }
    let last = level + 1 == dims;
    let bytes = matches!(element, vt::I1 | vt::UI1) && last && (dims == 1 || order == Order::LastOutside);
    if bytes {
        if dims == 1 {
            let mut data = null_mut();
            if SafeArrayAccessData(array, &mut data) == S_OK {
                let length = (to - from + 1).max(0) as usize;
                let copy = if length == 0 {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(data.cast::<u8>(), length).to_vec()
                };
                SafeArrayUnaccessData(array);
                return Item::Bytes(copy);
            }
        }
        let copy = (from..=to)
            .map(|i| {
                index[dim as usize] = i;
                let mut byte = 0u8;
                SafeArrayGetElement(array, index.as_ptr(), std::ptr::addr_of_mut!(byte).cast());
                byte
            })
            .collect();
        return Item::Bytes(copy);
    }
    let mut items = Vec::new();
    for i in from..=to {
        index[dim as usize] = i;
        if !last {
            items.push(read_array(array, element, dims, level + 1, index, order));
            continue;
        }
        let mut value = Variant(EMPTY_RAW);
        let target: Ptr = match element {
            vt::VARIANT | vt::DECIMAL => std::ptr::addr_of_mut!(value.0).cast(),
            _ => value.data(),
        };
        let found = SafeArrayGetElement(array, index.as_ptr(), target) == S_OK;
        if found && element != vt::VARIANT {
            value.0.vt = element;
        }
        items.push(if found { value.item(order) } else { Item::Empty });
    }
    Item::Array { vt: element, items }
}

/// The number of a class given by its name (`Excel.Application`) or as
/// `{…}`.
pub fn class_id(name: &[u16]) -> Result<Guid, Hresult> {
    let text = terminated(name);
    let mut id = IID_NULL;
    let result = unsafe {
        if text[0] == u16::from(b'{') {
            CLSIDFromString(text.as_ptr(), &mut id)
        } else {
            CLSIDFromProgID(text.as_ptr(), &mut id)
        }
    };
    if result == S_OK {
        Ok(id)
    } else {
        Err(result)
    }
}

unsafe fn task_text(text: *mut u16, result: Hresult) -> Option<Vec<u16>> {
    if result != S_OK || text.is_null() {
        return None;
    }
    let length = (0..).take_while(|&i| *text.add(i) != 0).count();
    let copy = std::slice::from_raw_parts(text, length).to_vec();
    CoTaskMemFree(text.cast());
    Some(copy)
}

/// The name of a class.
pub fn class_name(id: &Guid) -> Option<Vec<u16>> {
    let mut text = null_mut();
    unsafe {
        let result = ProgIDFromCLSID(id, &mut text);
        task_text(text, result)
    }
}

/// The number of a class as `{…}`.
pub fn id_text(id: &Guid) -> Option<Vec<u16>> {
    let mut text = null_mut();
    unsafe {
        let result = StringFromCLSID(id, &mut text);
        task_text(text, result)
    }
}

/// Creates an object of a class, with a license key if one is given.
pub fn create(class: &Guid, interface: Option<&Guid>, license: Option<&[u16]>) -> Result<Object, Hresult> {
    let interface = interface.unwrap_or(&IID_IDISPATCH);
    let mut object = null_mut();
    let result = unsafe {
        match license {
            None => CoCreateInstance(class, null_mut(), CLSCTX_SERVER, interface, &mut object),
            Some(key) => {
                let mut factory = null_mut();
                let result = CoGetClassObject(class, CLSCTX_SERVER, null_mut(), &IID_ICLASSFACTORY2, &mut factory);
                match Interface::take(factory).filter(|_| result == S_OK) {
                    None => result,
                    Some(factory) => {
                        let create: unsafe extern "system" fn(
                            Ptr,
                            Ptr,
                            Ptr,
                            *const Guid,
                            *const u16,
                            *mut Ptr,
                        ) -> Hresult = method(factory.0, 7);
                        let key = SysAllocStringLen(key.as_ptr(), key.len() as u32);
                        let result = create(factory.0, null_mut(), null_mut(), interface, key, &mut object);
                        SysFreeString(key);
                        result
                    }
                }
            }
        }
    };
    unsafe { finish(object, result) }
}

unsafe fn finish(object: Ptr, result: Hresult) -> Result<Object, Hresult> {
    if result < 0 {
        return Err(result);
    }
    Interface::take(object).map(Object).ok_or(E_NOINTERFACE)
}

/// The running object of a class.
pub fn active(class: &Guid, interface: Option<&Guid>) -> Result<Object, Hresult> {
    unsafe {
        let mut object = null_mut();
        let result = GetActiveObject(class, null_mut(), &mut object);
        let object = finish(object, result)?;
        object.0.query(interface.unwrap_or(&IID_IDISPATCH)).map(Object)
    }
}

/// Windows never uses the first 64 kB: a number there is a mistake.
fn plausible(address: usize) -> Ptr {
    if address < 0x1_0000 || address % std::mem::align_of::<usize>() != 0 {
        null_mut()
    } else {
        address as Ptr
    }
}

/// An object given by its address.
///
/// # Safety
/// There must be an object with `IDispatch` at the address.
pub unsafe fn from_address(address: usize) -> Option<Object> {
    Interface::share(plausible(address)).map(Object)
}

/// Gives up a reference the program owns to an object at an address.
///
/// # Safety
/// There must be such an object and reference.
pub unsafe fn release_address(address: usize) {
    drop(Interface::take(plausible(address)));
}

pub fn message_box(window: usize, text: &[u16], title: &[u16], style: u32) -> i32 {
    unsafe { MessageBoxW(window, terminated(text).as_ptr(), terminated(title).as_ptr(), style) }
}

/// Text in the ANSI code page of Windows as UTF-16.
pub fn ansi_to_wide(text: &[u8]) -> Vec<u16> {
    if text.is_empty() {
        return Vec::new();
    }
    unsafe {
        let length = MultiByteToWideChar(0, 0, text.as_ptr(), text.len() as i32, null_mut(), 0);
        let mut wide = vec![0; length as usize];
        MultiByteToWideChar(0, 0, text.as_ptr(), text.len() as i32, wide.as_mut_ptr(), length);
        wide
    }
}

/// UTF-16 in the ANSI code page of Windows.
pub fn wide_to_ansi(text: &[u16]) -> Vec<u8> {
    if text.is_empty() {
        return Vec::new();
    }
    unsafe {
        let size = text.len() as i32;
        let length = WideCharToMultiByte(0, 0, text.as_ptr(), size, null_mut(), 0, null(), null_mut());
        let mut ansi = vec![0; length as usize];
        WideCharToMultiByte(0, 0, text.as_ptr(), size, ansi.as_mut_ptr(), length, null(), null_mut());
        ansi
    }
}
