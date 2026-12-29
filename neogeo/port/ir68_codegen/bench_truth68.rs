//! Conversions booléennes du banc de conformité MC68000 sur SER5.
#![no_std]

#[no_mangle]
pub extern "C" fn other(a: u16, b: u16) -> u16 {
    u16::from(a != b)
}

#[no_mangle]
pub extern "C" fn flag(a: u16, b: u16) -> u32 {
    u32::from(a & b != 0)
}

#[no_mangle]
pub extern "C" fn below(a: i16, b: i16) -> u8 {
    u8::from(a < b)
}

#[no_mangle]
pub extern "C" fn is_free(a: u16, b: u16) -> u32 {
    if a & b == 0 { 16 } else { 0 }
}

#[no_mangle]
pub extern "C" fn choose_word(a: u16, b: u16, table: &[u16; 2]) -> u16 {
    table[usize::from(a < b)]
}

#[no_mangle]
pub extern "C" fn signs(a: i16, b: i16) -> i16 {
    -((a < b) as i16)
}

#[no_mangle]
pub extern "C" fn at_least(a: u16, b: u16) -> u32 {
    u32::from(a >= b)
}

#[no_mangle]
pub extern "C" fn at_most(a: i16, b: i16) -> u16 {
    u16::from(a <= b)
}

#[no_mangle]
pub extern "C" fn higher(a: u16, b: u16) -> u16 {
    u16::from(a > b)
}

#[no_mangle]
pub extern "C" fn within(a: u16, b: u16) -> u16 {
    u16::from(a <= b)
}

#[no_mangle]
pub extern "C" fn greater(a: i16, b: i16) -> u16 {
    u16::from(a > b)
}

#[no_mangle]
pub extern "C" fn reached(a: i16, b: i16) -> u16 {
    u16::from(a >= b)
}
