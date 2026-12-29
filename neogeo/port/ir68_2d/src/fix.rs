//! Couche FIX 40 x 28 du MVS. Coordonnées visibles, par colonne.
#[inline(always)]
pub fn address(x:i32,y:i32)->i32 {0x7001+(x<<5)+y}
#[inline(always)]
pub fn phase(last:i32,now:i32,period:i32)->bool { ((now-last)&65535)>=period }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners_and_wrap() {
        assert_eq!(address(0, 0), 0x7001);
        assert_eq!(address(39, 27), 0x74fc);
        assert!(!phase(65530, 23, 30));
        assert!(phase(65530, 24, 30));
    }
}
