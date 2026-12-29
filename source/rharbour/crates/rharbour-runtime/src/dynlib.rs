//! Libraries loaded at run time and calls of their C functions, whose
//! parameters are known only when the call is made.

use std::cell::Cell;
use std::ffi::CString;

/// Most parameters a call can pass (`_DYNEXEC_MAXPARAM` of Harbour).
pub const MAX_PARAMS: usize = 15;

/// A parameter as the function takes it. Pointers and all integers are
/// `Int`; `Wide` is an integer of 64 bits also on a 32-bit system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg {
    Int(u64),
    Wide(u64),
    Double(f64),
    Float(f32),
}

/// What the function returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ret {
    Int,
    Double,
    Float,
}

/// A returned value: `int` for [`Ret::Int`], else `float`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Returned {
    pub int: u64,
    pub float: f64,
}

/// Whether [`call`] works on this processor.
pub const SUPPORTED: bool = cfg!(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "x86"
));

thread_local! {
    /// The error code of the system after the last call; the runtime's own
    /// calls in between must not change it (`GetLastError()`).
    static LAST_ERROR: Cell<u32> = const { Cell::new(0) };
}

/// The error code left by the last call or library operation.
pub fn last_error() -> u32 {
    LAST_ERROR.get()
}

/// Sets the error code the next call finds; returns the old one.
pub fn set_last_error(code: u32) -> u32 {
    LAST_ERROR.replace(code)
}

fn keep_error() {
    LAST_ERROR.set(std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32);
}

/// Calls the C function at `address`. `None` when the processor is not
/// supported or there are more than [`MAX_PARAMS`] parameters.
///
/// # Safety
/// The address must be a function that takes these parameters; pointers
/// among them must be good for what the function does with them.
pub unsafe fn call(address: usize, args: &[Arg], ret: Ret) -> Option<Returned> {
    if !SUPPORTED || args.len() > MAX_PARAMS || address == 0 {
        return None;
    }
    sys::set_error(LAST_ERROR.get());
    let returned = raw::call(address, args, ret);
    keep_error();
    Some(returned)
}

/// System V calls on x86-64: six integer and eight floating registers,
/// each kind counted on its own.
#[cfg(all(target_arch = "x86_64", not(windows)))]
mod raw {
    use super::{Arg, Ret, Returned};

    #[repr(C)]
    struct Frame {
        address: usize,
        count: usize,
        stack: *const u64,
        int: [u64; 6],
        float: [u64; 8],
    }

    pub unsafe fn call(address: usize, args: &[Arg], ret: Ret) -> Returned {
        let (mut int, mut float, mut stack) = ([0; 6], [0; 8], Vec::new());
        let (mut ints, mut floats) = (0, 0);
        for arg in args {
            let (bits, registers, used): (u64, &mut [u64], &mut usize) = match *arg {
                Arg::Int(v) | Arg::Wide(v) => (v, &mut int, &mut ints),
                Arg::Double(v) => (v.to_bits(), &mut float, &mut floats),
                Arg::Float(v) => (v.to_bits().into(), &mut float, &mut floats),
            };
            match registers.get_mut(*used) {
                Some(register) => {
                    *register = bits;
                    *used += 1;
                }
                None => stack.push(bits),
            }
        }
        let frame = Frame {
            address,
            count: stack.len(),
            stack: stack.as_ptr(),
            int,
            float,
        };
        let (result, real): (u64, f64);
        core::arch::asm!(
            "mov r12, rsp",
            "mov r11, rax",
            "mov rcx, [r11 + 8]",
            "lea rdx, [rcx * 8]",
            "sub rsp, rdx",
            "and rsp, -16",
            "mov rdx, [r11 + 16]",
            "2:",
            "test rcx, rcx",
            "jz 3f",
            "mov rax, [rdx + rcx * 8 - 8]",
            "mov [rsp + rcx * 8 - 8], rax",
            "dec rcx",
            "jmp 2b",
            "3:",
            "movsd xmm0, [r11 + 72]",
            "movsd xmm1, [r11 + 80]",
            "movsd xmm2, [r11 + 88]",
            "movsd xmm3, [r11 + 96]",
            "movsd xmm4, [r11 + 104]",
            "movsd xmm5, [r11 + 112]",
            "movsd xmm6, [r11 + 120]",
            "movsd xmm7, [r11 + 128]",
            "mov rdi, [r11 + 24]",
            "mov rsi, [r11 + 32]",
            "mov rdx, [r11 + 40]",
            "mov rcx, [r11 + 48]",
            "mov r8, [r11 + 56]",
            "mov r9, [r11 + 64]",
            // The count of floating registers, for variadic functions.
            "mov eax, 8",
            "call [r11]",
            "mov rsp, r12",
            inout("rax") &frame => result,
            lateout("xmm0") real,
            out("r12") _,
            clobber_abi("sysv64"),
        );
        super::returned(result, real, ret)
    }
}

/// Calls on 64-bit Windows: the first four parameters are in the integer
/// or the floating register of their position (in both here, as variadic
/// functions want them), the others on the stack above 32 free bytes.
#[cfg(all(target_arch = "x86_64", windows))]
mod raw {
    use super::{Arg, Ret, Returned};

    #[repr(C)]
    struct Frame {
        address: usize,
        slots: [u64; super::MAX_PARAMS + 1],
    }

    pub unsafe fn call(address: usize, args: &[Arg], ret: Ret) -> Returned {
        let mut frame = Frame {
            address,
            slots: [0; super::MAX_PARAMS + 1],
        };
        for (slot, arg) in frame.slots.iter_mut().zip(args) {
            *slot = match *arg {
                Arg::Int(v) | Arg::Wide(v) => v,
                Arg::Double(v) => v.to_bits(),
                Arg::Float(v) => v.to_bits().into(),
            };
        }
        let (result, real): (u64, f64);
        core::arch::asm!(
            "mov r12, rsp",
            "mov r11, rax",
            "sub rsp, 128",
            "and rsp, -16",
            "mov ecx, 16",
            "2:",
            "mov rax, [r11 + rcx * 8]",
            "mov [rsp + rcx * 8 - 8], rax",
            "dec rcx",
            "jnz 2b",
            "movsd xmm0, [r11 + 8]",
            "movsd xmm1, [r11 + 16]",
            "movsd xmm2, [r11 + 24]",
            "movsd xmm3, [r11 + 32]",
            "mov rcx, [r11 + 8]",
            "mov rdx, [r11 + 16]",
            "mov r8, [r11 + 24]",
            "mov r9, [r11 + 32]",
            "call [r11]",
            "mov rsp, r12",
            inout("rax") &frame => result,
            lateout("xmm0") real,
            out("r12") _,
            clobber_abi("win64"),
        );
        super::returned(result, real, ret)
    }
}

/// Calls on 64-bit ARM: eight integer and eight floating registers.
#[cfg(target_arch = "aarch64")]
mod raw {
    use super::{Arg, Ret, Returned};

    #[repr(C)]
    struct Frame {
        address: usize,
        size: usize,
        stack: *const u64,
        int: [u64; 8],
        float: [u64; 8],
    }

    pub unsafe fn call(address: usize, args: &[Arg], ret: Ret) -> Returned {
        let (mut int, mut float, mut stack) = ([0; 8], [0; 8], Vec::new());
        let (mut ints, mut floats) = (0, 0);
        for arg in args {
            let (bits, registers, used): (u64, &mut [u64], &mut usize) = match *arg {
                Arg::Int(v) | Arg::Wide(v) => (v, &mut int, &mut ints),
                Arg::Double(v) => (v.to_bits(), &mut float, &mut floats),
                Arg::Float(v) => (v.to_bits().into(), &mut float, &mut floats),
            };
            match registers.get_mut(*used) {
                Some(register) => {
                    *register = bits;
                    *used += 1;
                }
                None => stack.push(bits),
            }
        }
        if stack.len() % 2 == 1 {
            stack.push(0);
        }
        let frame = Frame {
            address,
            size: stack.len() * 8,
            stack: stack.as_ptr(),
            int,
            float,
        };
        let (result, real): (u64, f64);
        core::arch::asm!(
            "mov x20, sp",
            "mov x16, x0",
            "ldp x17, x9, [x16, #8]",
            "sub sp, sp, x17",
            "2:",
            "cbz x17, 3f",
            "sub x17, x17, #8",
            "ldr x10, [x9, x17]",
            "str x10, [sp, x17]",
            "b 2b",
            "3:",
            "ldp d0, d1, [x16, #88]",
            "ldp d2, d3, [x16, #104]",
            "ldp d4, d5, [x16, #120]",
            "ldp d6, d7, [x16, #136]",
            "ldp x0, x1, [x16, #24]",
            "ldp x2, x3, [x16, #40]",
            "ldp x4, x5, [x16, #56]",
            "ldp x6, x7, [x16, #72]",
            "ldr x16, [x16]",
            "blr x16",
            "mov sp, x20",
            inout("x0") &frame => result,
            lateout("d0") real,
            out("x20") _,
            clobber_abi("C"),
        );
        super::returned(result, real, ret)
    }
}

/// Calls on 32-bit x86: everything on the stack. The stack pointer is
/// restored from a register, so it does not matter whether the function
/// takes its parameters off the stack (`stdcall`) or not (`cdecl`).
#[cfg(target_arch = "x86")]
mod raw {
    use super::{Arg, Ret, Returned};

    #[repr(C)]
    struct Frame {
        real: f64,
        address: usize,
        count: usize,
        stack: *const u32,
    }

    pub unsafe fn call(address: usize, args: &[Arg], ret: Ret) -> Returned {
        let mut stack = Vec::new();
        for arg in args {
            let (bits, wide) = match *arg {
                Arg::Wide(v) => (v, true),
                Arg::Double(v) => (v.to_bits(), true),
                Arg::Int(v) => (v, false),
                Arg::Float(v) => (v.to_bits().into(), false),
            };
            stack.push(bits as u32);
            if wide {
                stack.push((bits >> 32) as u32);
            }
        }
        let mut frame = Frame {
            real: 0.0,
            address,
            count: stack.len(),
            stack: stack.as_ptr(),
        };
        let frame_ptr = std::ptr::addr_of_mut!(frame);
        let (low, high): (u32, u32);
        // The function leaves a floating result on the x87 stack.
        macro_rules! run {
            ($after:literal) => {
                core::arch::asm!(
                    "push ebx",
                    "mov ebx, eax",
                    "mov edi, esp",
                    "mov ecx, [ebx + 12]",
                    "lea edx, [ecx * 4]",
                    "sub esp, edx",
                    "and esp, -16",
                    "mov edx, [ebx + 16]",
                    "2:",
                    "test ecx, ecx",
                    "jz 3f",
                    "mov eax, [edx + ecx * 4 - 4]",
                    "mov [esp + ecx * 4 - 4], eax",
                    "dec ecx",
                    "jmp 2b",
                    "3:",
                    "call [ebx + 8]",
                    $after,
                    "mov esp, edi",
                    "pop ebx",
                    inout("eax") frame_ptr => low,
                    lateout("edx") high,
                    out("edi") _,
                    clobber_abi("C"),
                )
            };
        }
        if ret == Ret::Int {
            run!("");
        } else {
            run!("fstp qword ptr [ebx]");
        }
        Returned {
            int: u64::from(low) | u64::from(high) << 32,
            float: frame.real,
        }
    }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86")))]
mod raw {
    use super::{Arg, Ret, Returned};

    pub unsafe fn call(_address: usize, _args: &[Arg], _ret: Ret) -> Returned {
        Returned::default()
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn returned(int: u64, real: f64, ret: Ret) -> Returned {
    let float = match ret {
        Ret::Float => f32::from_bits(real.to_bits() as u32).into(),
        _ => real,
    };
    Returned { int, float }
}

/// Loads a library; its handle, or 0. An empty name loads nothing.
pub fn load(name: &std::path::Path) -> usize {
    if name.as_os_str().is_empty() {
        return 0;
    }
    let handle = sys::load(name);
    if handle == 0 {
        keep_error();
    }
    handle
}

/// Releases a library; whether the system knew the handle.
pub fn free(library: usize) -> bool {
    if library == 0 {
        return false;
    }
    let done = sys::free(library);
    if !done {
        keep_error();
    }
    done
}

/// The address of a function or variable of a library, or 0.
pub fn symbol(library: usize, name: &[u8]) -> usize {
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    let Ok(name) = CString::new(&name[..end]) else {
        return 0;
    };
    if library == 0 || name.is_empty() {
        return 0;
    }
    let address = sys::symbol(library, name.as_ptr().cast());
    if address == 0 {
        keep_error();
    }
    address
}

/// The address of the function with this number (Windows only), or 0.
pub fn ordinal(library: usize, number: u16) -> usize {
    if library == 0 || number == 0 || cfg!(not(windows)) {
        return 0;
    }
    let address = sys::symbol(library, number as usize as *const u8);
    if address == 0 {
        keep_error();
    }
    address
}

/// The message of the last failed library operation (`dlerror()`); none on
/// Windows.
pub fn error_text() -> Option<Vec<u8>> {
    sys::error_text()
}

#[cfg(unix)]
mod sys {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::os::unix::ffi::OsStrExt;

    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    const GLOBAL_LAZY: c_int = if cfg!(target_os = "freebsd") { 0x101 } else { 9 };
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
    const GLOBAL_LAZY: c_int = 0x101;

    extern "C" {
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlclose(library: *mut c_void) -> c_int;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlerror() -> *mut c_char;
        #[cfg_attr(target_os = "linux", link_name = "__errno_location")]
        #[cfg_attr(any(target_os = "android", target_os = "openbsd", target_os = "netbsd"), link_name = "__errno")]
        #[cfg_attr(any(target_os = "macos", target_os = "ios", target_os = "freebsd"), link_name = "__error")]
        fn errno() -> *mut c_int;
    }

    pub fn load(name: &std::path::Path) -> usize {
        match CString::new(name.as_os_str().as_bytes()) {
            Ok(name) => unsafe { dlopen(name.as_ptr(), GLOBAL_LAZY) as usize },
            Err(_) => 0,
        }
    }

    pub fn free(library: usize) -> bool {
        unsafe { dlclose(library as *mut c_void) == 0 }
    }

    pub fn symbol(library: usize, name: *const u8) -> usize {
        unsafe { dlsym(library as *mut c_void, name.cast()) as usize }
    }

    pub fn error_text() -> Option<Vec<u8>> {
        let text = unsafe { dlerror() };
        (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_bytes().to_vec())
    }

    pub fn set_error(code: u32) {
        unsafe { *errno() = code as c_int }
    }
}

#[cfg(windows)]
mod sys {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> usize;
        fn FreeLibrary(library: usize) -> i32;
        fn GetProcAddress(library: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
        fn SetLastError(code: u32);
    }

    pub fn load(name: &std::path::Path) -> usize {
        let name: Vec<u16> = name.as_os_str().encode_wide().chain([0]).collect();
        unsafe { LoadLibraryW(name.as_ptr()) }
    }

    pub fn free(library: usize) -> bool {
        unsafe { FreeLibrary(library) != 0 }
    }

    pub fn symbol(library: usize, name: *const u8) -> usize {
        unsafe { GetProcAddress(library as *mut std::ffi::c_void, name) as usize }
    }

    pub fn error_text() -> Option<Vec<u8>> {
        None
    }

    pub fn set_error(code: u32) {
        unsafe { SetLastError(code) }
    }
}

#[cfg(all(test, any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86")))]
mod tests {
    use super::*;

    extern "C" fn mixed(a: i32, b: f64, c: i64, d: f32, e: i32, f: i32, g: i32, h: i32, i: i32, j: f64) -> f64 {
        f64::from(a) + b * 10.0 + c as f64 * 100.0 + f64::from(d) * 1000.0
            + f64::from(e + f + g + h + i) * 10_000.0
            + j * 1_000_000.0
    }

    extern "C" fn half(value: f32) -> f32 {
        value / 2.0
    }

    #[allow(clippy::too_many_arguments)]
    extern "C" fn digits(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8, i: u8) -> i64 {
        [a, b, c, d, e, f, g, h, i]
            .iter()
            .fold(0, |sum, &digit| sum * 10 + i64::from(digit))
    }

    #[test]
    fn parameters_and_results() {
        let int = |v: i64| Arg::Int(v as u64);
        let args = [
            int(-3),
            Arg::Double(0.5),
            Arg::Wide(2),
            Arg::Float(1.5),
            int(1),
            int(2),
            int(3),
            int(4),
            int(5),
            Arg::Double(2.0),
        ];
        let result = unsafe { call(mixed as *const () as usize, &args, Ret::Double) }.unwrap();
        assert_eq!(result.float, 2_151_702.0);
        let result = unsafe { call(half as *const () as usize, &[Arg::Float(5.0)], Ret::Float) }.unwrap();
        assert_eq!(result.float, 2.5);
        let args: Vec<Arg> = (1..=9).map(int).collect();
        let result = unsafe { call(digits as *const () as usize, &args, Ret::Int) }.unwrap();
        assert_eq!(result.int, 123_456_789);
        assert!(unsafe { call(half as *const () as usize, &[int(0); 16], Ret::Int) }.is_none());
    }
}
