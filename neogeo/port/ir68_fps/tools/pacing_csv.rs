//! Analyse des intervalles vidéo sur PC. Voir README.md, section cadence.
mod frame_pacing;
use frame_pacing::{Clock, Window};
use std::io::{self, BufRead};

type Record = [u64; 7];

#[derive(Default)]
struct Stats {
    span: u64, changes: u64, windows: u64, slow_rgb: u64, slow_engine: u64,
    moving: u64, slow_moving: u64, min_moving: Option<u64>, worst_start: u64,
    min_engine: Option<u64>, max_gap: u64, last: u64,
}

fn emit(level: u64, s: &Stats) {
    assert!(s.windows > 0, "Segment plus court que la fenêtre");
    let rate = Clock::NEO_GEO.rate(s.changes, s.span);
    println!("{};{};{};{:.4};{};{};{};{};{};{};{};{};{}", level, s.span, s.changes,
        rate, s.windows, s.slow_engine, s.slow_rgb, s.moving, s.slow_moving,
        s.min_moving.map_or(String::from("-"), |x|x.to_string()),
        s.min_moving.map_or(String::from("-"), |_|s.worst_start.to_string()),
        s.min_engine.unwrap(), s.max_gap.max(s.span-s.last));
}

fn main() {
    let args: Vec<usize> = std::env::args().skip(1).map(|s|s.parse().unwrap()).collect();
    let [size, target, min_motion]: [usize; 3] = args.try_into().expect("fenêtre, ips, seuil de mouvement");
    assert!(size > 0 && min_motion <= size && target > 0 && target <= u32::MAX as usize);
    let below = |n| Clock::NEO_GEO.below(n, size as u64, target as u32);
    let mut previous: Option<Record> = None;
    let mut window = Window::new(size);
    let mut s = Stats::default();
    let mut lines = io::stdin().lock().lines();
    assert_eq!(lines.next().unwrap().unwrap(), "level;refresh;tick;x;y;angle;changed");
    println!("level;span;changes;rgb_fps;windows;slow_ticks;slow_rgb;moving;slow_moving;min_moving;first_worst;min_ticks;max_gap");
    for line in lines {
        let a: Record = line.unwrap().split(';').map(|x|x.parse().unwrap())
            .collect::<Vec<_>>().try_into().expect("sept colonnes attendues");
        assert!(a[6] <= 1);
        if let Some(b) = previous {
            if a[0] == b[0] {
                assert_eq!(a[1], b[1]+1, "trou de capture");
                assert!(a[2]==b[2] || a[2]==b[2]+1, "saut de pas");
                s.span += 1;
                if a[6]==1 {
                    s.changes += 1;
                    s.max_gap = s.max_gap.max(s.span-s.last);
                    s.last = s.span;
                }
                if let Some(n) = window.push(a[2]!=b[2], a[3..6]!=b[3..6], a[6]==1) {
                    s.windows += 1;
                    s.min_engine = Some(s.min_engine.unwrap_or(u64::MAX).min(n.ticks));
                    s.slow_engine += below(n.ticks) as u64;
                    s.slow_rgb += below(n.changes) as u64;
                    if n.motion >= min_motion as u64 {
                        s.moving += 1;
                        s.slow_moving += below(n.changes) as u64;
                        if s.min_moving.map_or(true, |v| v > n.changes) {
                            s.min_moving = Some(n.changes);
                            s.worst_start = a[1]+1-size as u64;
                        }
                    }
                }
            } else {
                assert!(a[0] > b[0] && a[1] > b[1] && a[6]==0);
                emit(b[0], &s);
                s = Stats::default();
                window = Window::new(size);
            }
        } else { assert_eq!(a[6],0); }
        previous = Some(a);
    }
    emit(previous.expect("capture vide")[0], &s);
}

