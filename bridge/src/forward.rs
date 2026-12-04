use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{SetLastError, ERROR_PROC_NOT_FOUND};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

include!(concat!(env!("OUT_DIR"), "/forward.rs"));

static SLOTS: [AtomicUsize; COUNT] = [const { AtomicUsize::new(0) }; COUNT];
static REAL: AtomicUsize = AtomicUsize::new(0);

fn real() -> usize {
    let loaded = REAL.load(Ordering::Acquire);
    if loaded != 0 {
        return loaded;
    }
    let mut path = [0u16; 300];
    let len = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), 260) } as usize;
    if len == 0 || len >= 260 {
        return 0;
    }
    let tail: Vec<u16> = "\\winhttp.dll\0".encode_utf16().collect();
    path[len..len + tail.len()].copy_from_slice(&tail);
    let module = unsafe { LoadLibraryW(path.as_ptr()) } as usize;
    REAL.store(module, Ordering::Release);
    module
}

unsafe extern "system" fn missing() -> usize {
    SetLastError(ERROR_PROC_NOT_FOUND);
    0
}

extern "system" fn resolve(index: usize) -> usize {
    let module = real();
    let found = if module == 0 {
        None
    } else {
        unsafe { GetProcAddress(module as _, NAMES[index].as_ptr()) }
    };
    let target = found.map_or(missing as *const () as usize, |f| f as usize);
    SLOTS[index].store(target, Ordering::Release);
    target
}

#[unsafe(naked)]
unsafe extern "system" fn slow() {
    core::arch::naked_asm!(
        "sub rsp, 0x88",
        "mov [rsp + 0x20], rcx",
        "mov [rsp + 0x28], rdx",
        "mov [rsp + 0x30], r8",
        "mov [rsp + 0x38], r9",
        "movups [rsp + 0x40], xmm0",
        "movups [rsp + 0x50], xmm1",
        "movups [rsp + 0x60], xmm2",
        "movups [rsp + 0x70], xmm3",
        "mov ecx, eax",
        "call {resolve}",
        "mov rcx, [rsp + 0x20]",
        "mov rdx, [rsp + 0x28]",
        "mov r8, [rsp + 0x30]",
        "mov r9, [rsp + 0x38]",
        "movups xmm0, [rsp + 0x40]",
        "movups xmm1, [rsp + 0x50]",
        "movups xmm2, [rsp + 0x60]",
        "movups xmm3, [rsp + 0x70]",
        "add rsp, 0x88",
        "jmp rax",
        resolve = sym resolve,
    )
}
