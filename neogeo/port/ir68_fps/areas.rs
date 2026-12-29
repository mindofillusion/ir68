//! Propagation d'un bruit par un petit ensemble de portes actives.
//! Une zone vaut 1..127. La zone 0 est réservée au hors-carte.
//! L'appelant invalide le cache à la première ouverture, à la fermeture
//! complète ou au changement de zone. Pas d'allocation ni récursion.
#[inline(always)]
pub fn connected(
    here: u8,
    count: u8,
    reach: &mut [u8; 128],
    slots: u8,
    edge: impl Fn(u8) -> (u8, u8),
) {
    if count > 127 { return }
    let mut i = 0;
    while i <= count {
        // Les limites ci-dessus excluent un indice de 128.
        unsafe { core::ptr::write_volatile(reach.get_unchecked_mut(i as usize), 0) }
        i += 1;
    }
    if here == 0 || here > count { return }
    unsafe { *reach.get_unchecked_mut(here as usize) = 1 }
    loop {
        let mut changed = false;
        let mut slot = 0;
        while slot < slots {
            let (a, b) = edge(slot);
            if a != 0 && b != 0 && a <= count && b <= count {
                unsafe {
                    if reach.get_unchecked(a as usize) != reach.get_unchecked(b as usize) {
                        *reach.get_unchecked_mut(a as usize) = 1;
                        *reach.get_unchecked_mut(b as usize) = 1;
                        changed = true;
                    }
                }
            }
            slot += 1;
        }
        if !changed { break }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portes_en_serie() {
        let mut r = [0;128];
        let links = [(3,4),(2,3),(1,2),(4,2),(5,0),(6,7)];
        for slots in [6, 2, 0] {
            connected(1,6,&mut r,slots,|i| links[i as usize]);
            assert_eq!(r[1],1);
            assert_eq!(r[4],u8::from(slots==6));
            assert_eq!(r[5],0);
            assert_eq!(r[6],0);
        }
    }
    #[test]
    fn borne_superieure() {
        let mut r = [0;128];
        connected(1,127,&mut r,126,|i| (126-i,127-i));
        assert_eq!(r[127],1);
        connected(0,127,&mut r,0,|_| unreachable!());
        assert_eq!(r,[0;128]);
    }
}
