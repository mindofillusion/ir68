//! Intervalles verticaux [début, fin[. Les changements à la même ligne
//! sont résolus par l'appelant. Pas d'interruption vidéo implicite.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct State {
    /// Origines horizontales en pixels des deux couches.
    pub x:[i16;2],
    /// Identifiant de la table de couleurs pour la composition hors ligne.
    pub palette:u16,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Band {pub top:u16,pub end:u16,pub state:State}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error { Order, Capacity, Height, Layer }
pub struct Bands<const N:usize> { data:[Band;N], used:usize, height:u16, last:u16 }
impl<const N:usize> Bands<N>{
    pub fn new(height:u16,first:State)->Result<Self,Error>{
        if height==0{return Err(Error::Height)}
        if N==0{return Err(Error::Capacity)}
        let mut data=[Band::default();N];
        data[0]=Band{top:0,end:height,state:first};
        Ok(Self{data,used:1,height,last:0})
    }
    /// Ajouter une coupure uniquement si la configuration change.
    pub fn change(&mut self,top:u16,state:State)->Result<(),Error>{
        let prev=self.data[self.used-1];
        if top<=self.last || top>=self.height{return Err(Error::Order)}
        if prev.state==state{self.last=top;return Ok(())}
        if self.used==N{return Err(Error::Capacity)}
        self.data[self.used-1].end=top;
        self.data[self.used]=Band{top,end:self.height,state};
        self.used+=1;self.last=top;
        Ok(())
    }
    pub fn spans(&self)->&[Band]{&self.data[..self.used]}
    pub fn at(&self,y:u16)->Option<State>{
        self.spans().iter().find(|b|y<b.end).map(|b|b.state)
    }
    /// Lignes à reprendre en comparant deux pages. Appel unique par plage
    /// contiguë modifiée, même quand les découpages sont différents.
    pub fn changes<const M:usize>(&self,old:&Bands<M>,mut emit:impl FnMut(u16,u16))->Result<(),Error>{
        if self.height!=old.height{return Err(Error::Height)}
        let (mut i,mut j,mut top,mut pending)=(0,0,0,None);
        while top<self.height{
            let a=self.data[i];let b=old.data[j];let end=a.end.min(b.end);
            if a.state!=b.state {
                if pending.is_none(){pending=Some(top)}
            }else if let Some(y)=pending.take(){emit(y,top)}
            if a.end==end{i+=1}
            if b.end==end{j+=1}
            top=end;
        }
        if let Some(y)=pending{emit(y,self.height)}
        Ok(())
    }
    /// Précalcul des coupures à l'intérieur d'une tuile, y compris les
    /// coordonnées négatives. La fonction pixel renvoie le mot Neo Geo.
    #[cfg(not(target_arch="m68k"))]
    pub fn tile(&self,layer:usize,x:i32,y:u16,mut pixel:impl FnMut(i32,u16,u16)->u16,
                dst:&mut [u16;256])->Result<(),Error>{
        if layer>=2{return Err(Error::Layer)}
        if y as u32+16>self.height as u32{return Err(Error::Height)}
        for row in 0..16u16{
            let s=self.at(y+row).ok_or(Error::Height)?;
            for col in 0..16{
                dst[row as usize*16+col]=pixel(x.wrapping_add(s.x[layer] as i32).wrapping_add(col as i32),y+row,s.palette);
            }
        }
        Ok(())
    }
}
