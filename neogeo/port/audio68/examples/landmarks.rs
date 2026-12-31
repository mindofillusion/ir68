//! Carte de deux morceaux. Produit uniquement les repères et la grille de test.
//! Les banques musicales restent séparées de la bibliothèque.
use audio68::{
    interactive::{compile, groove, Action::*, Marker, Point, When::*},
    score::{layers, page, Layer, Step},
};
use std::fs::write;

// Une page représente quatre mesures à 4/4. Un pas vaut une croche.
const THEME: Point = Point(1, 0);
const ANSWER: Point = Point(3, 0);
const BRIDGE: Point = Point(5, 0);
const BREAK: Point = Point(7, 0);
const REFRAIN: Point = Point(9, 0);
const END: Point = Point(11, 0);
const TURBO: Point = Point(12, 0);
const RIFF: Point = Point(13, 0);
const SOLO: Point = Point(17, 0);
const ARPS: Point = Point(19, 0);
const DRIVE: Point = Point(21, 0);
const FINISH: Point = Point(23, 0);

fn main() {
    // Une sortie peut aussi être une entrée. Sauter à elle-même laisse
    // passer le pas courant. Les introductions sont hors des reprises.
    let night = [
        (BRIDGE, 0, &[BRIDGE, BREAK, REFRAIN][..]),
        (BREAK, 1, &[BREAK, ANSWER, REFRAIN][..]),
        (REFRAIN, 2, &[REFRAIN, THEME][..]),
        (END, 3, &[ANSWER, THEME, BREAK, BRIDGE][..]),
    ];
    let day = [
        (SOLO, 4, &[SOLO, ARPS, DRIVE][..]),
        (ARPS, 5, &[ARPS, RIFF][..]),
        (DRIVE, 6, &[DRIVE, SOLO][..]),
        (FINISH, 7, &[RIFF, ARPS, SOLO][..]),
    ];
    let mut exits = Vec::new();
    for (group, end, until, other) in [
        (&night, END, Point(11, 8), TURBO),
        (&day, FINISH, Point(24, 8), Point(0, 0)),
    ] {
        for page_id in end.0 - 10..=end.0 {
            let at = Point(page_id, 0);
            let mut rules = vec![
                (Trigger(1), Jump(end, None)),
                (
                    Trigger(2),
                    Bridge {
                        via: end,
                        until,
                        to: other,
                    },
                ),
            ];
            // Toutes les quatre mesures, sortie sur demande. Les variantes
            // automatiques restent réservées aux vraies fins de phrase.
            if let Some(&(_, cursor, choices)) = group.iter().find(|r| r.0 == at) {
                rules.push((Default, Cycle(cursor, choices)));
            }
            exits.push((at, rules));
        }
    }
    let mut markers: Vec<_> = exits
        .iter()
        .map(|(at, rules)| Marker { at: *at, rules })
        .collect();
    markers.push(Marker {
        at: Point(11, 8),
        rules: &[(Default, Stop)],
    });
    markers.push(Marker {
        at: Point(24, 8),
        rules: &[(Default, Stop)],
    });
    let mut music = Vec::new();
    let mut timing = vec![[Layer::default(); 32]; 25];
    let blank = Step {
        lead: 0,
        bass: 0,
        fm: 0,
        drums: 0,
    };
    for p in 0..25 {
        music.extend(page(&[blank; 32], (p + 1).min(24)));
    }
    for (start, count, bpm) in [(0, 12, 136), (12, 13, 148)] {
        let offsets = groove(bpm, 2, 12, count * 32).unwrap();
        for (layer, offset) in timing[start..start + count]
            .iter_mut()
            .flatten()
            .zip(offsets)
        {
            layer.groove = offset;
        }
    }
    write("music.bin", &music).unwrap();
    write("layers.bin", layers(&timing)).unwrap();
    write("markers.bin", compile(&music, &markers).unwrap()).unwrap();
}
