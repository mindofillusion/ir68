use ir68_2d::impostor::{atlas::*,elevation};
#[test]
fn hemisphere() {
    for x in -5..=5 {for y in -5..=5 {for z in -5..=5 {
        let v=[x as f64,y as f64,z as f64];
        if v==[0.;3] {assert_eq!(encode(v),None);continue}
        let w=decode(encode(v).unwrap()).unwrap();
        let l=((x*x+y*y+z*z) as f64).sqrt();
        for j in 0..3 {assert!((w[j]-v[j]/l).abs()<1e-10);}
    }}}
    assert!(decode([0.,f64::NAN]).is_none());
    assert!(encode([1.,0.,f64::INFINITY]).is_none());
}
#[test]
fn sectors() {
    for coarse in [false,true] {
        let mut last=-4;
        for x in -320..=320 {
            let k=column(x,160,coarse).unwrap();
            assert!(k>=last);last=k;
            assert_eq!(column(-x,160,coarse),Some(-k));
            if coarse { assert_eq!(k%2,0); }
            for y in -1..=1 {assert!(direction(k,y).unwrap()[2]>0.0);}
        }
        assert_eq!(last,4);
    }
    assert!(direction(5,0).is_none());
    assert!(column(0,0,false).is_none());
}
#[test]
fn two_cameras(){
    let (mut a,mut b)=(0,0);
    for (p,want) in [(0,0),(6,1),(4,1),(3,1),(2,0),(4,0),(-8,-1),(7,1)]{
        a=elevation(p,a); b=elevation(-p,b);
        assert_eq!((a,b),(want,-want));
    }
}
