//! Conversion hors ligne PCM signé 8 bits mono, période matérielle PAL.
pub fn paula(src: &[u8], period: u16, rate: u32, gain: i16) -> std::vec::Vec<i16> {
    const CLOCK: u64 = 3_546_895;
    assert!(!src.is_empty() && period != 0 && rate != 0 && (1..=255).contains(&gain));
    let den = period as u64 * rate as u64;
    let n = (src.len() as u64 * den + CLOCK / 2) / CLOCK;
    (0..n)
        .map(|i| {
            let p = i * CLOCK;
            let a = (p / den) as usize;
            let f = (p % den) as i64;
            let x = src[a] as i8 as i64;
            let y = src[(a + 1).min(src.len() - 1)] as i8 as i64;
            ((x * den as i64 + (y - x) * f) * gain as i64 / den as i64) as i16
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed() {
        assert_eq!(paula(&[128, 0, 127], 1, 3546895, 200), [-25600, 0, 25400]);
    }
    #[test]
    fn interpolates() {
        assert_eq!(paula(&[246, 10], 2, 3546895, 2), [-20, 0, 20, 20]);
    }
    #[test]
    fn one_second() {
        assert_eq!(paula(&[1; 6928], 512, 18519, 1).len(), 18520);
    }
    #[test]
    #[should_panic]
    fn empty() {
        paula(&[], 1, 1, 1);
    }
}
