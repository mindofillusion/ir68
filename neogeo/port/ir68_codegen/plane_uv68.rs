//! Filtre de construction, flux de mots gros-boutistes.
//! Un u16 N, N distances u16 puis des quadruplets i16 (x,y,reflet_x,reflet_y).
#[allow(dead_code)]
#[path = "../ir68_3d/plane_uv.rs"]
mod plane_uv;
use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let direct = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--direct") if std::env::args().len() == 2 => true,
        _ => return Err("Usage : uv64 [--direct]".into()),
    };
    let stride = if direct { 4 } else { 8 };
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    let mut words = input.chunks_exact(2).map(|p| u16::from_be_bytes([p[0],p[1]]));
    let n = usize::from(words.next().ok_or("En-tête absent")?);
    let offset = 2 + 2*n;
    if n == 0 || input.len() <= offset || (input.len()-offset)%stride != 0 {
        return Err("Dimensions UV64 invalides".into());
    }
    let distances: Vec<_> = words.take(n).collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for r in input[offset..].chunks_exact(stride) {
        let read = |i: usize| i16::from_be_bytes([r[i],r[i+1]]);
        for t in &distances {
            let ray = [read(0),read(2)];
            let word = if direct {
                plane_uv::direct(ray, *t)
            } else {
                plane_uv::Pair::pack(ray, [read(4),read(6)], *t)
                    .ok_or("Paire non représentable, calcul direct requis")?.bits()
            };
            out.write_all(&word.to_be_bytes())?;
        }
    }
    out.flush()?;
    Ok(())
}
