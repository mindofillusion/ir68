use ir68_2d::demos::{Cycle,Uv,Roto,Run,runs,cycle_ink};
#[test]
fn roundtrip(){
    for size in 0..=7 {
        let values=[0,1,2,65535];
        for mut seed in 0..4usize.pow(size){
            let mut s=vec![];
            for _ in 0..size {s.push(values[seed&3]);seed>>=2}
            let mut restored=Vec::new();
            runs(&s,|r|match r{
                Run::Repeat{index,len}=>restored.extend(vec![index;len]),
                Run::Consecutive{first,len}=>restored.extend((0..len).map(|i|first+i as u16)),
                Run::Literal(s)=>restored.extend_from_slice(s),
            });
            assert_eq!(restored,s);
        }
    }
}
#[test]
fn uv_signed_steps(){
    for step in [Uv(256,0),Uv(0,256),Uv(0xff60,0x125),Uv(0x8000,0x8000)]{
        for bits in 0..=8{
            let mut r=Roto{origin:Uv(0xff40,0x1234),step};
            for y in 0..37{
                let mut out=[0;63];r.next_row(bits,&mut out).unwrap();
                for (x,n) in out.into_iter().enumerate(){
                    let dx=step.0 as i16 as i32;let dy=step.1 as i16 as i32;
                    let coord=|t:i32|(t>>8).rem_euclid(1<<bits);
                    assert_eq!(n as i32,coord(0xff40+dx*x as i32-dy*y)+(coord(0x1234+dy*x as i32+dx*y)<<bits));
                }
            }
        }
    }
}
#[test]
fn transparency_and_wrap(){
    let inks=core::array::from_fn::<u16,15,_>(|i|i as u16+1);
    let mut c=Cycle::new(&inks).unwrap();let mut d=[99;16];
    for i in 0..31{
        cycle_ink(&c,&mut d).unwrap();assert_eq!(d[0],99);
        for k in 0..15{assert_eq!(d[k+1],inks[(i+k)%15])}
        assert_eq!(*c.current(),d[1]);c.commit();
    }
    assert!(Cycle::<u16>::new(&[]).is_none());
}
#[test]
fn invalid_requests_are_atomic(){
    let mut r=Roto{origin:Uv(0,0),step:Uv(3,5)};let mut buf=[1;16];
    assert!(r.next_row(9,&mut buf).is_none());assert_eq!(r.origin,Uv(0,0));
    assert!(cycle_ink(&Cycle::new(&[2,3]).unwrap(),&mut buf).is_none());assert_eq!(buf,[1;16]);
}
