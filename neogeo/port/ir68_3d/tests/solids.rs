//! Cas limites communs aux deux pas d'échantillonnage et à la coupe.
use ir68_3d::{city::{Strip, Eye16}, microgrid::Grid, section::Surface, solid::{Solid, Style, FACES}};

const INKS: Style = Style([1, 2, 3, 4, 5, 6]);

#[test]
fn clipping_and_large_edges() {
    // Référence indépendante par ligne, sans incrément ni division sur mot.
    for h in [1, 63, 64, 65, 127, 128, 129, 189] {
        let mut b = Solid::cuboid([-32,-h,64],[32,h,96]).unwrap();
        for p in &mut b.0 { p[0] += p[1]/4; }
        let view = b.project([0;3], [160,88]).unwrap();
        let mut coarse = [0;4000];
        let mut fine = Grid::new();
        fine.0.fill(0);
        let masks = [view.draw(INKS,&mut coarse).unwrap(), fine.draw(&view,INKS).unwrap()];
        for (index, step) in [16i32, 8].into_iter().enumerate() {
            let width = 1280/step;
            let mut reference = [0u8;13440];
            let mut mask = 0;
            for (id, face) in FACES.iter().enumerate() {
                let p = face.map(|k| view.points()[k].map(i32::from));
                let edges = || (0..4).map(|i| (p[i],p[(i+1)%4]));
                let area: i32 = edges().map(|([x,y],[u,v])| x*v-y*u).sum();
                if area <= 0 { continue; }
                for row in 0..672/step {
                    let y = row*step + step/2;
                    let (mut l, mut r) = (width, 0);
                    for (mut a,mut b) in edges() {
                        if a[1] > b[1] { core::mem::swap(&mut a,&mut b); }
                        if !(a[1]..b[1]).contains(&y) { continue; }
                        let dy = b[1]-a[1];
                        let x = a[0]*dy + (y-a[1])*(b[0]-a[0]);
                        let col = ((x + step/2*dy - 1)/(step*dy)).clamp(0,width);
                        l = l.min(col);
                        r = r.max(col);
                    }
                    for col in l..r {
                        mask |= 1<<id;
                        reference[(row*width+col) as usize] = INKS.0[id] as u8;
                    }
                }
            }
            assert_eq!(masks[index], mask);
            if index == 0 {
                for (j,&v) in coarse.iter().enumerate() { assert_eq!(v,reference[j] as u16); }
            } else {
                assert_eq!(fine.0, reference);
            }
        }
    }
}

#[test]
fn cut_seams_and_ties() {
    let b = Solid::cuboid([-8,-8,56],[8,8,72]).unwrap();
    let mut surface = Surface::new();
    assert!(surface.draw(&b,[0;3],INKS,9).unwrap());
    assert!(surface.draw(&b,[0;3],INKS,7).unwrap());
    for y in 0..42 {
        for x in 0..80 {
            let hit = (32..48).contains(&x) && (14..30).contains(&y);
            assert_eq!(surface.inverse()[80*y+x], if hit {16384} else {0});
            assert_eq!(surface.ink[80*y+x], if hit {9} else {0});
        }
    }
}

#[test]
fn fine_inclusive_and_tagged() {
    let eye = Eye16{x:7,y:-3,z:9};
    for k in -16..=16 {
        let s = Strip::floor(-13,15,k,52,124,3);
        let mut grid = Grid::new();
        let mut ids = [0;13440];
        s.draw_fine_tagged(eye,&mut grid,Some((&mut ids,19))).unwrap();
        let project = |z: i32| {
            let d = 16*z-9;
            [44+(k as i32*16+3)*128/d, 80+(-13*16-7)*128/d, 80+(15*16-7)*128/d]
        };
        let (mut a,mut b) = (project(52),project(124));
        if a[0] > b[0] { core::mem::swap(&mut a,&mut b); }
        let n = (b[0]-a[0]).max(1);
        for y in 0..84 {
            let t = y-a[0];
            let x = |j:usize| (a[j]*(n-t)+b[j]*t).div_euclid(n);
            for col in 0..160 {
                let i = (160*y+col) as usize;
                let visible = (a[0]..=b[0]).contains(&y) && (x(1)..=x(2)).contains(&col);
                assert_eq!((grid.0[i],ids[i]), if visible {(3,19)} else {(1,0)});
            }
        }
    }
}
