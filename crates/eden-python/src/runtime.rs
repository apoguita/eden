//! `python313.dll`, loaded when asked for: the few functions a call needs.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;

use windows_sys::Win32::Foundation::{GetLastError, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW,
};

use crate::Error;

/// A `PyObject *`.
type Object = *mut c_void;

/// The library's functions: each one's field, its C name and its signature.
macro_rules! api {
    ($($field:ident: $name:literal => $kind:ty,)*) => {
        /// The library's functions.
        #[derive(Clone, Copy, Debug)]
        struct Api {
            $($field: $kind,)*
        }

        impl Api {
            /// Every function of `library`.
            fn find(library: HMODULE) -> Result<Self, Error> {
                Ok(Self {
                    $($field: {
                        let address = find(library, $name)?;
                        // SAFETY: Python 3.13's C API gives this name this
                        // signature, and the library is never freed.
                        unsafe { std::mem::transmute::<*const c_void, $kind>(address) }
                    },)*
                })
            }
        }
    };
}

api! {
    set_home: c"Py_SetPythonHome" => unsafe extern "C" fn(*const u16),
    initialize: c"Py_InitializeEx" => unsafe extern "C" fn(c_int),
    save_thread: c"PyEval_SaveThread" => unsafe extern "C" fn() -> *mut c_void,
    restore_thread: c"PyEval_RestoreThread" => unsafe extern "C" fn(*mut c_void),
    decref: c"Py_DecRef" => unsafe extern "C" fn(Object),
    get_object: c"PySys_GetObject" => unsafe extern "C" fn(*const c_char) -> Object,
    list_insert: c"PyList_Insert" => unsafe extern "C" fn(Object, isize, Object) -> c_int,
    import: c"PyImport_ImportModule" => unsafe extern "C" fn(*const c_char) -> Object,
    attribute: c"PyObject_GetAttrString" => unsafe extern "C" fn(Object, *const c_char) -> Object,
    call_one: c"PyObject_CallOneArg" => unsafe extern "C" fn(Object, Object) -> Object,
    text: c"PyUnicode_FromStringAndSize" => unsafe extern "C" fn(*const c_char, isize) -> Object,
    utf8: c"PyUnicode_AsUTF8AndSize" => unsafe extern "C" fn(Object, *mut isize) -> *const c_char,
    bytes: c"PyBytes_AsStringAndSize" => unsafe extern "C" fn(Object, *mut *mut c_char, *mut isize) -> c_int,
    to_text: c"PyObject_Str" => unsafe extern "C" fn(Object) -> Object,
    raised: c"PyErr_GetRaisedException" => unsafe extern "C" fn() -> Object,
    clear: c"PyErr_Clear" => unsafe extern "C" fn(),
}

/// The started Python, its lock given back between calls so that a script's
/// own threads run.
#[derive(Debug)]
pub(crate) struct Python {
    api: Api,
    boot: Object,
    /// This thread's Python state while the lock is given back.
    thread: std::cell::Cell<*mut c_void>,
}

/// `path` as Windows takes it.
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// The address of `name` in `library`.
fn find(library: HMODULE, name: &'static CStr) -> Result<*const c_void, Error> {
    // SAFETY: `library` is a loaded module that is never freed, and `name` ends
    // in a zero.
    let found = unsafe { GetProcAddress(library, name.as_ptr().cast()) };
    found
        .map(|f| f as *const c_void)
        .ok_or(Error::Symbol(name.to_str().unwrap_or("function")))
}

impl Api {
    fn load(home: &Path) -> Result<(Self, HMODULE), Error> {
        let path = home.join("python313.dll");
        let name = wide(&path);
        // SAFETY: `name` ends in a zero and lives through the call. The library
        // is the one the player's settings name.
        let library = unsafe {
            LoadLibraryExW(
                name.as_ptr(),
                std::ptr::null_mut(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if library.is_null() {
            // SAFETY: it only reads this thread's last error.
            let code = unsafe { GetLastError() };
            return Err(Error::Library { path, code });
        }
        Ok((Self::find(library)?, library))
    }

    /// `text` as a Python string.
    fn string(&self, text: &str) -> Result<Object, Error> {
        let length = isize::try_from(text.len()).map_err(|_| Error::Text("too long".to_owned()))?;
        // SAFETY: the pointer and length are `text`'s; the caller holds the lock.
        let object = unsafe { (self.text)(text.as_ptr().cast(), length) };
        self.checked(object)
    }

    /// The text of a Python string.
    fn read(&self, object: Object) -> Result<String, Error> {
        let mut length = 0_isize;
        // SAFETY: `object` is live and the caller holds the lock; the function
        // fails, and sets an error, when it is no string.
        let start = unsafe { (self.utf8)(object, &raw mut length) };
        let Ok(length) = usize::try_from(length) else {
            return Err(self.error());
        };
        if start.is_null() {
            return Err(self.error());
        }
        // SAFETY: Python gave `length` bytes at `start`, kept by `object`, which
        // the caller holds past this copy.
        let bytes = unsafe { std::slice::from_raw_parts(start.cast::<u8>(), length) };
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    /// `object`, or the raised error when it is null.
    fn checked(&self, object: Object) -> Result<Object, Error> {
        if object.is_null() {
            return Err(self.error());
        }
        Ok(object)
    }

    /// Takes the raised error as text.
    fn error(&self) -> Error {
        // SAFETY: the caller holds the lock; the reference is this function's,
        // given back below.
        let raised = unsafe { (self.raised)() };
        if raised.is_null() {
            return Error::Adapter("no error was given".to_owned());
        }
        // SAFETY: `raised` is live and the lock is held.
        let text = unsafe { (self.to_text)(raised) };
        let said = if text.is_null() {
            String::new()
        } else {
            let said = self.read(text).unwrap_or_default();
            // SAFETY: `text` is this function's reference, used no more.
            unsafe { (self.decref)(text) };
            said
        };
        // SAFETY: `raised` is this function's reference, used no more; an error
        // from the text of an error is dropped.
        unsafe {
            (self.decref)(raised);
            (self.clear)();
        }
        Error::Adapter(said)
    }

    /// Puts the adapter first on the path and imports it.
    fn boot(&self, adapter: &Path) -> Result<Object, Error> {
        let folder = adapter
            .to_str()
            .ok_or_else(|| Error::Text(adapter.display().to_string()))?;
        let folder = self.string(folder)?;
        // SAFETY: the lock is held; `sys.path` is borrowed and `folder` is this
        // function's, given back after the list took its own reference.
        let put = unsafe {
            let path = (self.get_object)(c"path".as_ptr());
            let put = if path.is_null() {
                -1
            } else {
                (self.list_insert)(path, 0, folder)
            };
            (self.decref)(folder);
            put
        };
        if put != 0 {
            return Err(self.error());
        }
        // SAFETY: the lock is held and the name ends in a zero.
        let boot = unsafe { (self.import)(c"eden_boot".as_ptr()) };
        self.checked(boot)
    }

    /// A copy of a Python `bytes`.
    fn read_bytes(&self, object: Object) -> Result<Vec<u8>, Error> {
        let (mut start, mut length) = (std::ptr::null_mut(), 0_isize);
        // SAFETY: `object` is live and the caller holds the lock; the function
        // fails, and sets an error, when it is no `bytes`.
        let failed = unsafe { (self.bytes)(object, &raw mut start, &raw mut length) } != 0;
        match usize::try_from(length) {
            Ok(length) if !failed && !start.is_null() => {
                // SAFETY: Python gave `length` bytes at `start`, kept by
                // `object`, which the caller holds past this copy.
                Ok(unsafe { std::slice::from_raw_parts(start.cast::<u8>(), length) }.to_vec())
            }
            _ => Err(self.error()),
        }
    }

    /// `boot.name(argument)`, text in and bytes out.
    fn call(&self, boot: Object, name: &CStr, argument: &str) -> Result<Vec<u8>, Error> {
        let argument = self.string(argument)?;
        // SAFETY: the lock is held; `boot` lives as long as Python.
        let function = unsafe { (self.attribute)(boot, name.as_ptr()) };
        let answer = self.checked(function).and_then(|function| {
            // SAFETY: both are live references of this function.
            let answer = unsafe { (self.call_one)(function, argument) };
            // SAFETY: this function's reference, used no more.
            unsafe { (self.decref)(function) };
            self.checked(answer)
        });
        // SAFETY: this function's reference, used no more.
        unsafe { (self.decref)(argument) };
        let answer = answer?;
        let bytes = self.read_bytes(answer);
        // SAFETY: this function's reference; `bytes` is a copy.
        unsafe { (self.decref)(answer) };
        bytes
    }
}

impl Python {
    /// Loads and starts Python from `home` and imports `eden_boot` from
    /// `adapter`. Once a process: Python is never stopped, it ends with Eden.
    pub(crate) fn start(home: &Path, adapter: &Path) -> Result<Self, Error> {
        let (api, library) = Api::load(home)?;
        // Another Python's `PYTHONHOME` or `PYTHONPATH` is not for this one.
        let ignore = find(library, c"Py_IgnoreEnvironmentFlag")?.cast::<c_int>();
        // Python keeps this pointer: it is never freed.
        let home: &'static [u16] = Box::leak(wide(home).into_boxed_slice());
        // SAFETY: before `Py_InitializeEx` the flag is an ordinary `int` nobody
        // else uses and the home may be set; `home` ends in a zero. `0` leaves
        // Eden's own signal handlers alone.
        unsafe {
            ignore.cast_mut().write(1);
            (api.set_home)(home.as_ptr());
            (api.initialize)(0);
        }
        let boot = api.boot(adapter);
        // SAFETY: this thread holds the lock since `Py_InitializeEx`.
        let thread = unsafe { (api.save_thread)() };
        Ok(Self {
            api,
            boot: boot?,
            thread: std::cell::Cell::new(thread),
        })
    }

    /// `eden_boot.<name>(argument)`.
    pub(crate) fn call(&self, name: &str, argument: &str) -> Result<Vec<u8>, Error> {
        let name = CString::new(name).map_err(|e| Error::Text(e.to_string()))?;
        // SAFETY: the state is this thread's (`Python` is not `Send`), saved by
        // the last call, and the lock is free or another Python thread's.
        unsafe { (self.api.restore_thread)(self.thread.get()) };
        let answer = self.api.call(self.boot, &name, argument);
        // SAFETY: this thread holds the lock since the line above.
        self.thread.set(unsafe { (self.api.save_thread)() });
        answer
    }
}
