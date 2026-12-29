//! Lecture hors ligne du sous-ensemble ILBM/ANIM5 à écriture verticale.
//! Les deux pages sont indépendantes des historiques vidéo de la console.
extern crate alloc;
use alloc::{vec,vec::Vec};
use crate::amiga::{Bitmap,Layout};

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fault { Truncated, Format, Unsupported, Dimensions, Palette, Delta }

type Result<T> = core::result::Result<T,Fault>;
fn take<'a>(s:&mut &'a [u8], n:usize)->Result<&'a [u8]> {
    let (a,b)=s.split_at_checked(n).ok_or(Fault::Truncated)?;
    *s=b; Ok(a)
}
fn u32be(s:&[u8])->Result<u32>{
    Ok(u32::from_be_bytes(*s.first_chunk().ok_or(Fault::Truncated)?))
}
fn chunk<'a>(s:&mut &'a [u8])->Result<(&'a [u8],&'a [u8])>{
    let tag=take(s,4)?;
    let len=u32be(take(s,4)?)? as usize;
    let data=take(s,len)?;
    take(s,len&1)?;
    Ok((tag,data))
}
fn form<'a>(s:&mut &'a [u8],kind:&[u8])->Result<&'a [u8]> {
    let (id,mut data)=chunk(s)?;
    if id!=b"FORM" || take(&mut data,4)?!=kind { return Err(Fault::Format) }
    Ok(data)
}
fn once<'a>(slot:&mut Option<&'a [u8]>,d:&'a [u8])->Result<()> {
    if slot.replace(d).is_some(){Err(Fault::Format)}else{Ok(())}
}
fn body(mut input:&[u8],dest:&mut [u8],pitch:usize,compression:u8)->Result<()> {
    if compression==0 {
        dest.copy_from_slice(take(&mut input,dest.len())?);
    } else if compression==1 {
        for row in dest.chunks_exact_mut(pitch) {
            let mut at=0;
            while at<pitch {
                let v=take(&mut input,1)?[0] as usize;
                if v==128 { continue }
                let n=if v<128 { v+1 } else { 257-v };
                let part=row.get_mut(at..at+n).ok_or(Fault::Format)?;
                if v<128 { part.copy_from_slice(take(&mut input,n)?) }
                else { part.fill(take(&mut input,1)?[0]) }
                at+=n;
            }
        }
    } else { return Err(Fault::Unsupported) }
    if !input.is_empty() && input!=[0] { return Err(Fault::Format) }
    Ok(())
}

pub struct Anim5<'a>{
    tail:&'a [u8], width:u16, height:u16, depth:u8, pitch:usize,
    ham:bool, colors:&'a [u8], pages:[Vec<u8>;2], active:usize,
    marked:Vec<bool>, duration:u32,
}
impl<'a> Anim5<'a>{
    /// Accepte un FORM ANIM complet, sans préfixe de chargeur.
    pub fn open(mut bytes:&'a [u8])->Result<Self>{
        let mut tail=form(&mut bytes,b"ANIM")?;
        if !bytes.is_empty(){return Err(Fault::Format)}
        let mut init=form(&mut tail,b"ILBM")?;
        let (mut h,mut pal,mut bits,mut cam)=(None,None,None,None);
        while !init.is_empty(){
            let (id,d)=chunk(&mut init)?;
            match id{
                b"BMHD"=>once(&mut h,d)?, b"CMAP"=>once(&mut pal,d)?,
                b"BODY"=>once(&mut bits,d)?, b"CAMG"=>once(&mut cam,d)?,
                b"DEST"|b"SHAM"|b"PCHG"=>return Err(Fault::Unsupported),
                _=>{}
            }
        }
        let h=h.filter(|h|h.len()>=20).ok_or(Fault::Format)?;
        let width=u16::from_be_bytes([h[0],h[1]]);
        let height=u16::from_be_bytes([h[2],h[3]]);
        let depth=h[8];
        if width==0||height==0||width>4096||height>4096{return Err(Fault::Dimensions)}
        let mode=cam.map(u32be).transpose()?.unwrap_or(0);
        let ham=mode&0x800!=0;
        if h[9]!=0 || !(1..=8).contains(&depth) || (ham && depth!=6) || mode&0x80!=0{
            return Err(Fault::Unsupported)
        }
        let colors=pal.ok_or(Fault::Palette)?;
        if colors.len()%3!=0 || colors.len()<3*(if ham{16}else{1<<depth}) {return Err(Fault::Palette)}
        let pitch=(width as usize).div_ceil(16)*2;
        let mut base=vec![0;pitch*depth as usize*height as usize];
        body(bits.ok_or(Fault::Format)?,&mut base,pitch,h[10])?;
        Ok(Self{tail,width,height,depth,pitch,colors,ham,pages:[base.clone(),base],
            active:0,marked:vec![true;pitch/2*(height as usize).div_ceil(16)],duration:0})
    }
    pub fn dimensions(&self)->(u16,u16){(self.width,self.height)}
    pub fn ham6(&self)->bool{self.ham}
    /// Durée ANHD brute. Zéro pour la pose initiale dépourvue d’ANHD.
    pub fn relative_time(&self)->u32{self.duration}
    pub fn dirty_tiles(&self)->&[bool]{&self.marked}
    /// Les codes HAM bruts ne sont pas des indices de palette.
    pub fn bitmap(&self)->Bitmap<'_>{
        Bitmap::new(&self.pages[self.active],self.width,self.height,self.depth,self.pitch,Layout::Interleaved).unwrap()
    }
    /// Décodage de gauche à droite, avec réinitialisation de la couleur à chaque ligne.
    pub fn rgb_row(&self,y:u16,dst:&mut [[u8;3]])->Result<()>{
        if y>=self.height || dst.len()!=self.width as usize{return Err(Fault::Dimensions)}
        let b=self.bitmap();
        let mut rgb=[self.colors[0],self.colors[1],self.colors[2]];
        for (x,color) in dst.iter_mut().enumerate(){
            let v=b.index(x as u16,y).ok_or(Fault::Dimensions)? as usize;
            if self.ham && v>=16{
                let c=[0,2,0,1][v>>4];
                rgb[c]=(v as u8&15)*17;
            }else{rgb.copy_from_slice(&self.colors[3*v..3*v+3])}
            *color=rgb;
        }
        Ok(())
    }
    /// La page affichée, le curseur et les marques restent intacts sur erreur.
    pub fn advance(&mut self)->Result<bool>{
        if self.tail.is_empty(){return Ok(false)}
        let mut tail=self.tail;
        let mut frame=form(&mut tail,b"ILBM")?;
        let (mut info,mut delta)=(None,None);
        while !frame.is_empty(){
            let (id,d)=chunk(&mut frame)?;
            match id{
                b"ANHD"=>once(&mut info,d)?, b"DLTA"=>once(&mut delta,d)?,
                b"ANNO"|b"AUTH"|b"NAME"=>{},
                _=>return Err(Fault::Unsupported)
            }
        }
        let h=info.filter(|h|h.len()>=24).ok_or(Fault::Format)?;
        if h[0]!=5 || h[1]!=0 || !matches!(h[18],0|2) || u32be(&h[20..])?!=0{return Err(Fault::Unsupported)}
        let duration=u32be(&h[14..])?;
        let d=delta.ok_or(Fault::Delta)?;
        let target=self.active^1;
        let mut page=self.pages[target].clone();
        let mut marked=vec![false;self.marked.len()];
        let depth=self.depth as usize;
        let mut starts=[0;8];
        for (i,s) in starts[..depth].iter_mut().enumerate(){
            *s=u32be(d.get(i*4..).ok_or(Fault::Delta)?)? as usize;
            if *s!=0 && (*s<depth*4 || *s>=d.len()){return Err(Fault::Delta)}
        }
        for (plane,&a) in starts[..depth].iter().enumerate(){
            if a==0{continue}
            if starts[..plane].contains(&a){return Err(Fault::Delta)}
            let end=starts.iter().copied().filter(|&b|b>a).min().unwrap_or(d.len());
            let mut src=&d[a..end];
            for x in 0..self.pitch{
                let mut y=0;
                for _ in 0..take(&mut src,1)?[0]{
                    let op=take(&mut src,1)?[0];
                    let count=match op{0=>take(&mut src,1)?[0],1..=127=>op,_=>op&127} as usize;
                    if y+count>self.height as usize {return Err(Fault::Delta)}
                    if op>0 && op<128{y+=count;continue}
                    let data=take(&mut src,if op==0{1}else{count})?;
                    for i in 0..count{
                        page[(y*depth+plane)*self.pitch+x]=data[if op==0{0}else{i}];
                        marked[(y/16)*(self.pitch/2)+x/2]=true;
                        y+=1;
                    }
                }
            }
            if src.len()>1{return Err(Fault::Delta)}
        }
        if self.ham{
            for line in marked.chunks_exact_mut(self.pitch/2){
                if let Some(i)=line.iter().position(|&b|b){line[i..].fill(true)}
            }
        }
        self.pages[target]=page;self.marked=marked;self.duration=duration;
        self.active=target;self.tail=tail;Ok(true)
    }
}
