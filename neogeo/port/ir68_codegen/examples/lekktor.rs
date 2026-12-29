#![no_std]
//! Les entrées libres sont des codes. Pour une table fermée, ce sont des indices.
pub mod lk {
    include!(env!("IR68_LEKKTOR"));
}

#[cfg(any(not(ir68_closed), ir68_tag = "1"))]
#[no_mangle]
#[inline(never)]
pub extern "C" fn op1(v: u32) -> u32 {
    v.wrapping_add(1)
}

#[cfg(any(not(ir68_closed), ir68_tag = "2"))]
#[no_mangle]
#[inline(never)]
pub extern "C" fn op2(v: u32) -> u32 {
    v.rotate_left(4)
}

#[cfg(any(not(ir68_closed), ir68_tag = "3"))]
#[no_mangle]
#[inline(never)]
pub extern "C" fn op3(v: u32) -> u32 {
    v ^ 0x55
}

#[no_mangle]
pub extern "C" fn dispatch(
    input: u8,
    v: u32,
    #[cfg(ir68_record)] counters: &mut [u32; 256],
) -> u32 {
    #[cfg(ir68_closed)]
    let Some(&tag) = lk::SELECTORS.get(input as usize) else {
        return v;
    };
    #[cfg(not(ir68_closed))]
    let tag = input;
    #[cfg(ir68_record)]
    lk::hit(counters, tag);
    match tag {
        #[cfg(any(not(ir68_closed), ir68_tag = "1"))]
        1 => op1(v),
        #[cfg(any(not(ir68_closed), ir68_tag = "2"))]
        2 => op2(v),
        #[cfg(any(not(ir68_closed), ir68_tag = "3"))]
        3 => op3(v),
        _ => v,
    }
}

#[test]
fn selectors() {
    #[cfg(ir68_record)]
    let mut counts = [0; 256];
    for input in 0..=255u8 {
        #[cfg(ir68_closed)]
        let tag = [1, 3, 1].get(input as usize).copied().unwrap_or(0);
        #[cfg(not(ir68_closed))]
        let tag = input;
        #[cfg(ir68_record)]
        let output = dispatch(input, 16, &mut counts);
        #[cfg(not(ir68_record))]
        let output = dispatch(input, 16);
        assert_eq!(output, match tag { 1 => 17, 2 => 256, 3 => 69, _ => 16 });
    }
    #[cfg(ir68_record)]
    {
        #[cfg(not(ir68_closed))]
        assert_eq!(counts, [1; 256]);
        #[cfg(ir68_closed)]
        assert_eq!((counts[1], counts[3], counts.iter().sum::<u32>()), (2, 1, 3));
        counts[1] = u32::MAX;
        lk::hit(&mut counts, 1);
        assert_eq!(counts[1], u32::MAX);
    }
    #[cfg(not(ir68_record))]
    assert_eq!(lk::HOT, &[1]);
}
