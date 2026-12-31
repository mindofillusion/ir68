#![no_std]

// LLVM 19 reproducer. The caller owns a buffer in Neo Geo work RAM.
#[no_mangle]
pub unsafe extern "C" fn test_bit(i: u32) {
    if core::ptr::read_volatile(0x107004 as *const u16) & (1u16 << i) != 0 {
        core::ptr::write_volatile(0x107008 as *mut u16, 610);
    }
}
