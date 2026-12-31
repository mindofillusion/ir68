//! Scénario de test sans morceau. Les pas de contrôle utilisent une note fixe.
//! Exécuter dans un dossier de travail vide.
use audio68::{
    interactive::{compile, Action::*, Marker, Point, When::*},
    score::{bank, layers, page, rates, Layer, Pan, Sample, Step},
};
use std::fs::write;

fn main() {
    // 0 = course, 1 = dernier tour, 2 = annonce, 3 = fin.
    let mut music = Vec::new();
    let mut extra = [[Layer::default(); 32]; 4];
    for p in 0..4 {
        let mut steps = [Step {
            lead: 0,
            bass: 0,
            fm: 0,
            drums: 0,
        }; 32];
        // Vérifier les attaques / relâchements des voies sur le bus YM2610.
        steps[0].lead = 60;
        steps[0].drums = 1;
        extra[p][0].left = 60;
        music.extend(page(&steps, p as u8));
    }
    let exits = [
        (State(3), Legato(Point(1, 1), 5)),
        (Trigger(1), Insert(Point(2, 0), Some(9))),
        (Trigger(2), Jump(Point(3, 0), None)),
        (State(1), Tracks(3)),
        (State(2), Jump(Point(1, 8), Some(15))),
        (Default, Tracks(15)),
    ];
    let markers = [
        Marker {
            at: Point(0, 1),
            rules: &[(State(3), Legato(Point(1, 1), 5))],
        },
        Marker {
            at: Point(0, 4),
            rules: &exits,
        },
        Marker {
            at: Point(0, 8),
            rules: &exits,
        },
        Marker {
            at: Point(0, 31),
            rules: &[(Trigger(3), Jump(Point(1, 31), None))],
        },
        Marker {
            at: Point(1, 10),
            rules: &[(Trigger(2), Jump(Point(3, 0), None))],
        },
        Marker {
            at: Point(2, 3),
            rules: &[(Default, Return)],
        },
        Marker {
            at: Point(3, 2),
            rules: &[(Default, Stop)],
        },
    ];
    write("markers.bin", compile(&music, &markers).unwrap()).unwrap();
    write("music.bin", music).unwrap();
    write("layers.bin", layers(&extra)).unwrap();
    let silent = || Sample {
        pcm: &[0; 512],
        pan: Pan::Center,
        level: 12,
    };
    let bank = bank(core::array::from_fn(|_| silent()), silent(), 0x6000);
    write("drums.bin", bank.a).unwrap();
    write("burst.bin", bank.b).unwrap();
    write("rates.bin", rates(0x6000)).unwrap();
}
