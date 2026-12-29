//! Façades C du banc de masques sur SER5.
#![no_std]

use ir68_2d::mask16;

macro_rules! probe {
    ($name:ident, $($arg:ident),+) => {
        #[no_mangle]
        pub extern "C" fn $name($($arg: u16),+) -> u16 {
            mask16::$name($($arg),+)
        }
    };
}

probe!(first, x);
probe!(leading, x);
probe!(count, x);
probe!(lowest, x);
probe!(without_lowest, x);
probe!(distance, a, b);
probe!(added, a, b);
