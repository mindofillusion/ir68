//! Façades de compilation et de contrôle des conversions saturées sur SER5.
#![no_std]

use ir68_2d::fixed::saturation;

macro_rules! probe {
    ($name:ident($($arg:ident: $ty:ty),+) -> $result:ty) => {
        #[no_mangle]
        pub extern "C" fn $name($($arg: $ty),+) -> $result {
            saturation::$name($($arg),+)
        }
    };
}

probe!(i32_to_i16(x: i32) -> i16);
probe!(i32_to_u16(x: i32) -> u16);
probe!(i32_to_u8(x: i32) -> u8);
probe!(i16_to_u8(x: i16) -> u8);
probe!(u16_to_u8(x: u16) -> u8);
probe!(u32_to_u16(x: u32) -> u16);
probe!(add_u16(a: u16, b: u16) -> u16);
probe!(sub_u16(a: u16, b: u16) -> u16);
probe!(add_i32(a: i32, b: i32) -> i32);
probe!(sub_i32(a: i32, b: i32) -> i32);
