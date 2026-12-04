use std::ffi::{c_char, c_void, CString};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;

pub type Ptr = *mut c_void;

pub const TYPE_BOOL: i32 = 0x02;
pub const TYPE_R4: i32 = 0x0c;
pub const TYPE_STRING: i32 = 0x0e;
pub const TYPE_VALUETYPE: i32 = 0x11;
pub const TYPE_CLASS: i32 = 0x12;
pub const FIELD_STATIC: i32 = 0x10;

pub const REQUIRED: &[&str] = &[
    "il2cpp_get_corlib",
    "il2cpp_domain_get",
    "il2cpp_thread_attach",
    "il2cpp_thread_detach",
    "il2cpp_domain_assembly_open",
    "il2cpp_assembly_get_image",
    "il2cpp_class_from_name",
    "il2cpp_class_get_field_from_name",
    "il2cpp_class_is_inited",
    "il2cpp_class_get_static_field_data",
    "il2cpp_field_get_offset",
    "il2cpp_field_get_flags",
    "il2cpp_field_get_type",
    "il2cpp_type_get_type",
    "il2cpp_string_length",
    "il2cpp_string_chars",
    "il2cpp_class_get_fields",
    "il2cpp_field_get_name",
    "il2cpp_class_from_type",
    "il2cpp_class_is_enum",
    "il2cpp_class_enum_basetype",
    "il2cpp_class_get_name",
    "il2cpp_class_get_namespace",
    "il2cpp_class_get_parent",
    "il2cpp_object_get_class",
    "il2cpp_class_get_method_from_name",
    "il2cpp_runtime_invoke",
    "il2cpp_string_new",
    "il2cpp_format_exception",
];

pub struct Api {
    pub get_corlib: unsafe extern "C" fn() -> Ptr,
    pub domain_get: unsafe extern "C" fn() -> Ptr,
    pub thread_attach: unsafe extern "C" fn(Ptr) -> Ptr,
    pub thread_detach: unsafe extern "C" fn(Ptr),
    pub domain_assembly_open: unsafe extern "C" fn(Ptr, *const c_char) -> Ptr,
    pub assembly_get_image: unsafe extern "C" fn(Ptr) -> Ptr,
    pub class_from_name: unsafe extern "C" fn(Ptr, *const c_char, *const c_char) -> Ptr,
    pub class_get_field_from_name: unsafe extern "C" fn(Ptr, *const c_char) -> Ptr,
    pub class_is_inited: unsafe extern "C" fn(Ptr) -> bool,
    pub class_get_static_field_data: unsafe extern "C" fn(Ptr) -> Ptr,
    pub field_get_offset: unsafe extern "C" fn(Ptr) -> usize,
    pub field_get_flags: unsafe extern "C" fn(Ptr) -> i32,
    pub field_get_type: unsafe extern "C" fn(Ptr) -> Ptr,
    pub type_get_type: unsafe extern "C" fn(Ptr) -> i32,
    pub string_length: unsafe extern "C" fn(Ptr) -> i32,
    pub string_chars: unsafe extern "C" fn(Ptr) -> *const u16,
    pub class_get_fields: unsafe extern "C" fn(Ptr, *mut Ptr) -> Ptr,
    pub field_get_name: unsafe extern "C" fn(Ptr) -> *const c_char,
    pub class_from_type: unsafe extern "C" fn(Ptr) -> Ptr,
    pub class_is_enum: unsafe extern "C" fn(Ptr) -> bool,
    pub class_enum_basetype: unsafe extern "C" fn(Ptr) -> Ptr,
    pub class_get_name: unsafe extern "C" fn(Ptr) -> *const c_char,
    pub class_get_namespace: unsafe extern "C" fn(Ptr) -> *const c_char,
    pub class_get_parent: unsafe extern "C" fn(Ptr) -> Ptr,
    pub object_get_class: unsafe extern "C" fn(Ptr) -> Ptr,
    pub class_get_method_from_name: unsafe extern "C" fn(Ptr, *const c_char, i32) -> Ptr,
    pub runtime_invoke: unsafe extern "C" fn(Ptr, Ptr, *mut Ptr, *mut Ptr) -> Ptr,
    pub string_new: unsafe extern "C" fn(*const c_char) -> Ptr,
    pub format_exception: unsafe extern "C" fn(Ptr, *mut c_char, i32),
}

unsafe impl Send for Api {}
unsafe impl Sync for Api {}

pub fn missing(module: HMODULE) -> Vec<&'static str> {
    REQUIRED.iter().copied().filter(|n| proc(module, n).is_none()).collect()
}

fn proc(module: HMODULE, name: &str) -> Option<usize> {
    let c = CString::new(name).ok()?;
    unsafe { GetProcAddress(module, c.as_ptr() as *const u8) }.map(|f| f as usize)
}

macro_rules! bind {
    ($m:expr, $name:literal) => {
        unsafe { std::mem::transmute::<usize, _>(proc($m, $name)?) }
    };
}

impl Api {
    pub fn load(m: HMODULE) -> Option<Api> {
        Some(Api {
            get_corlib: bind!(m, "il2cpp_get_corlib"),
            domain_get: bind!(m, "il2cpp_domain_get"),
            thread_attach: bind!(m, "il2cpp_thread_attach"),
            thread_detach: bind!(m, "il2cpp_thread_detach"),
            domain_assembly_open: bind!(m, "il2cpp_domain_assembly_open"),
            assembly_get_image: bind!(m, "il2cpp_assembly_get_image"),
            class_from_name: bind!(m, "il2cpp_class_from_name"),
            class_get_field_from_name: bind!(m, "il2cpp_class_get_field_from_name"),
            class_is_inited: bind!(m, "il2cpp_class_is_inited"),
            class_get_static_field_data: bind!(m, "il2cpp_class_get_static_field_data"),
            field_get_offset: bind!(m, "il2cpp_field_get_offset"),
            field_get_flags: bind!(m, "il2cpp_field_get_flags"),
            field_get_type: bind!(m, "il2cpp_field_get_type"),
            type_get_type: bind!(m, "il2cpp_type_get_type"),
            string_length: bind!(m, "il2cpp_string_length"),
            string_chars: bind!(m, "il2cpp_string_chars"),
            class_get_fields: bind!(m, "il2cpp_class_get_fields"),
            field_get_name: bind!(m, "il2cpp_field_get_name"),
            class_from_type: bind!(m, "il2cpp_class_from_type"),
            class_is_enum: bind!(m, "il2cpp_class_is_enum"),
            class_enum_basetype: bind!(m, "il2cpp_class_enum_basetype"),
            class_get_name: bind!(m, "il2cpp_class_get_name"),
            class_get_namespace: bind!(m, "il2cpp_class_get_namespace"),
            class_get_parent: bind!(m, "il2cpp_class_get_parent"),
            object_get_class: bind!(m, "il2cpp_object_get_class"),
            class_get_method_from_name: bind!(m, "il2cpp_class_get_method_from_name"),
            runtime_invoke: bind!(m, "il2cpp_runtime_invoke"),
            string_new: bind!(m, "il2cpp_string_new"),
            format_exception: bind!(m, "il2cpp_format_exception"),
        })
    }

    pub fn attach(&self, domain: Ptr) -> Attached {
        Attached { detach: self.thread_detach, thread: unsafe { (self.thread_attach)(domain) } }
    }

    pub fn class_ns(&self, image: Ptr, namespace: &str, name: &str) -> Option<Ptr> {
        let ns = CString::new(namespace).ok()?;
        let n = CString::new(name).ok()?;
        let c = unsafe { (self.class_from_name)(image, ns.as_ptr(), n.as_ptr()) };
        (!c.is_null()).then_some(c)
    }

    pub fn class(&self, image: Ptr, name: &str) -> Option<Ptr> {
        let ns = CString::new("").ok()?;
        let n = CString::new(name).ok()?;
        let c = unsafe { (self.class_from_name)(image, ns.as_ptr(), n.as_ptr()) };
        (!c.is_null()).then_some(c)
    }

    pub fn field(&self, class: Ptr, name: &str, kind: i32, is_static: bool) -> Result<usize, String> {
        let n = CString::new(name).map_err(|_| name.to_string())?;
        let f = unsafe { (self.class_get_field_from_name)(class, n.as_ptr()) };
        if f.is_null() {
            return Err(format!("field {name} not found"));
        }
        let flags = unsafe { (self.field_get_flags)(f) };
        if (flags & FIELD_STATIC != 0) != is_static {
            return Err(format!("field {name} static={} expected {is_static}", flags & FIELD_STATIC != 0));
        }
        let t = unsafe { (self.field_get_type)(f) };
        let actual = if t.is_null() { -1 } else { unsafe { (self.type_get_type)(t) } };
        if actual != kind {
            return Err(format!("field {name} type {actual:#x} expected {kind:#x}"));
        }
        Ok(unsafe { (self.field_get_offset)(f) })
    }

    pub fn method(&self, class: Ptr, name: &str, argc: i32) -> Option<Ptr> {
        let n = CString::new(name).ok()?;
        let m = unsafe { (self.class_get_method_from_name)(class, n.as_ptr(), argc) };
        (!m.is_null()).then_some(m)
    }

    pub fn exception_text(&self, exc: Ptr) -> String {
        let mut buf = vec![0 as c_char; 1024];
        unsafe { (self.format_exception)(exc, buf.as_mut_ptr(), buf.len() as i32) };
        cstr(buf.as_ptr())
    }

    pub fn static_data(&self, class: Ptr) -> Option<*const u8> {
        if !unsafe { (self.class_is_inited)(class) } {
            return None;
        }
        let d = unsafe { (self.class_get_static_field_data)(class) } as *const u8;
        (!d.is_null()).then_some(d)
    }

    pub fn string(&self, s: Ptr) -> Option<String> {
        if s.is_null() {
            return None;
        }
        let len = unsafe { (self.string_length)(s) };
        if !(0..=4096).contains(&len) {
            return None;
        }
        let chars = unsafe { (self.string_chars)(s) };
        if chars.is_null() {
            return None;
        }
        let slice = unsafe { std::slice::from_raw_parts(chars, len as usize) };
        Some(String::from_utf16_lossy(slice))
    }
}

pub struct Attached {
    detach: unsafe extern "C" fn(Ptr),
    thread: Ptr,
}

impl Drop for Attached {
    fn drop(&mut self) {
        if !self.thread.is_null() {
            unsafe { (self.detach)(self.thread) };
        }
    }
}

pub fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

pub unsafe fn read_ptr(base: *const u8, offset: usize) -> Ptr {
    std::ptr::read_unaligned(base.add(offset) as *const Ptr)
}

pub unsafe fn read_f32(base: *const u8, offset: usize) -> f32 {
    std::ptr::read_unaligned(base.add(offset) as *const f32)
}
