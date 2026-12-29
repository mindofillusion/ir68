//! Scènes à caméra scriptée sur la grille fine. La focale reste 256 pixels.
//! Le point de fuite est à (160,88) pixels. Le peintre émet les surfaces
//! du fond vers l'avant. Les couches sont choisies par le moteur appelant.
//! ~~~
//! use ir68_3d::{city::{Strip,Eye16},microgrid::Grid};
//! let mut g=Grid::new();
//! Strip::face(-2,2,-1,1,64,3).draw_fine(Eye16{x:0,y:0,z:0},&mut g).unwrap();
//! assert_eq!(g.0[44*160+76],3);
//! assert_eq!(g.0[44*160+75],1);
//! ~~~
use crate::{city::{Strip,Edge,Fault,Eye16},microgrid::Grid};
impl Strip {
    /// Projette les extrémités avant toute écriture. Bornes inclusives,
    /// interpolation entière entre les deux arêtes et découpe au cadre.
    pub fn draw_fine(self,eye:Eye16,grid:&mut Grid)->Result<(),Fault>{
        self.draw_fine_tagged(eye,grid,None)
    }
    /// Le tampon optionnel conserve l'identifiant de la dernière face visible
    /// à chaque échantillon, pour découper les détails contre leur support.
    pub fn draw_fine_tagged(self,eye:Eye16,grid:&mut Grid,mut tags:Option<(&mut [u8;13440],u8)>)->Result<(),Fault>{
        if self.ink==0 || self.ink>14 {return Err(Fault::Ink)}
        if self.vertical>1 {return Err(Fault::Domain)}
        let v=self.vertical!=0;
        let edge=|e:Edge|->Result<[i32;3],Fault>{
            e.project16(eye,v)?;
            let z=e.z as i64*16-eye.z as i64;
            let x=|q:i16|80+((q as i64*16-eye.x as i64)*128/z)as i32;
            let y=|q:i16|44+((q as i64*16-eye.y as i64)*128/z)as i32;
            Ok(if v{[x(e.axis),y(e.lo),y(e.hi)]}else{[y(e.axis),x(e.lo),x(e.hi)]})
        };
        let (mut a,mut b)=(edge(self.a)?,edge(self.b)?);
        if a[0]>b[0]{core::mem::swap(&mut a,&mut b)}
        let (rows,cols)=if v{(160,84)}else{(84,160)};
        let span=(b[0]-a[0]).max(1);
        for i in a[0].max(0)..=b[0].min(rows-1){
            let t=i-a[0];
            let line=|k:usize|(a[k]*(span-t)+b[k]*t).div_euclid(span);
            for j in line(1).max(0)..=line(2).min(cols-1){
                let at=if v{j*160+i}else{i*160+j}as usize;
                grid.0[at]=self.ink as u8;
                if let Some((ids,owner))=&mut tags{ids[at]=*owner;}
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn boundaries(){
        let mut g=Grid::new();
        let eye=Eye16{x:0,y:0,z:0};
        assert_eq!(Strip::side(2,-100,100,64,31,2).draw_fine(eye,&mut g),Err(Fault::Near));
        assert_eq!(g.0,[1;13440]);
        Strip::side(2,-100,100,64,128,2).draw_fine(eye,&mut g).unwrap();
        let mut ids=[0;13440];
        Strip::face(-2,2,-1,1,64,2).draw_fine_tagged(eye,&mut g,Some((&mut ids,3))).unwrap();
        assert_eq!(ids[44*160+82],3);
        assert_eq!(ids[44*160+85],0);
        for row in g.0.chunks_exact(160).take(42){assert_eq!(row[81..86],[1,2,2,2,1]);}
    }
}
