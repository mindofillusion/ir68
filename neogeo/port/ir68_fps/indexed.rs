//! Colonnes de mur Neo Geo. Importer une fois dans la cartouche, comme strip.rs.
//! Les 64 hauteurs sont publiées par Pages::commit après le dernier transfert.
use ir68_fps::Hit;

#[inline(always)]
unsafe fn write_port(address: usize, value: u16) {
    core::ptr::write_volatile(address as *mut u16, value);
}

/// # Safety
/// Fournir la table de 32768 mots du thème et sa banque dans le mot haut de page.
/// Même contrat de hauteurs et de ports que wall64.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn ir68_fps_wall64(
    hits: &[Hit; 64],
    heights: &mut [u16; 64],
    sizes: &[u8; 4097],
    page: u32,
    thresholds: u32,
    indices: *const u16,
) {
    emit(hits, heights, sizes, page, thresholds, indices, 0..64)
}

/// # Safety
/// Même contrat que ir68_fps_wall64. Les indices viennent de History::changes,
/// tous strictement inférieurs à 64. Aucun transfert des colonnes conservées.
#[inline(always)]
pub unsafe fn emit(
    hits: &[Hit; 64], heights: &mut [u16; 64], sizes: &[u8; 4097],
    page: u32, thresholds: u32, indices: *const u16,
    columns: impl Iterator<Item=usize>,
) {
    let first = page as u16;
    let bank = (page >> 16) as u16;
    for i in columns {
        let h = hits.get_unchecked(i);
        let height = *sizes.get_unchecked(h.depth as usize) as u16;
        let dst = heights.get_unchecked_mut(i);
        if height == 0 {
            *dst = 0;
            continue;
        }
        let slot = first.wrapping_add(i as u16);
        let m = ((h.face & 62) >> 1).wrapping_sub(1);
        let tile = ((m as u32) << 10) | ((h.u as u32) << 4);
        let palette = if h.depth >= thresholds as u16 || h.edge & 1 != 0 {
            48
        } else {
            16
        };
        let flip = (h.depth < (thresholds >> 16) as u16 || h.face & 1 != 0) as u16;
        let attr = ((palette + m) << 8) | (if m >= 29 { 32 } else { bank }) | flip;
        write_port(0x3c0000, 0x8000 + slot);
        write_port(0x3c0002, 0x400 | (height - 1));
        *dst = ((384 + (height >> 1)) << 7) | 16;
        write_port(0x3c0000, slot << 6);
        macro_rules! row {
            ($n:expr) => {{
                write_port(
                    0x3c0002,
                    u16::from_be(indices.add(tile as usize + $n).read()),
                );
                write_port(0x3c0002, attr);
            }};
        }
        row!(0);
        row!(1);
        row!(2);
        row!(3);
        row!(4);
        row!(5);
        row!(6);
        row!(7);
        row!(8);
        row!(9);
        row!(10);
        row!(11);
        row!(12);
        row!(13);
        row!(14);
        row!(15);
    }
}
