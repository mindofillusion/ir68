use ir68_3d::tiles;
use std::{
    fs,
    io::{BufWriter, Write},
};
fn main() {
    for (stem, n, size) in [("s1", 64, 4096), ("c1", 256, 65536)] {
        let src = fs::read(format!("{stem}.idx")).unwrap();
        assert_eq!(src.len(), size * n);
        let mut out = BufWriter::new(fs::File::create(format!("{stem}.bin")).unwrap());
        for p in src.chunks_exact(n) {
            if n == 64 {
                out.write_all(&tiles::fix(p.try_into().unwrap()).unwrap())
                    .unwrap();
            } else {
                out.write_all(&tiles::sprite(p.try_into().unwrap()).unwrap())
                    .unwrap();
            }
        }
        out.flush().unwrap();
    }
}
