//! Primitives pour les tables UV et la rotation de phases, sans code automodifiant.
//! Les coordonnées internes ont 8 bits de fraction, bouclage sur 256 texels.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Uv(pub u16,pub u16);
impl Uv {
    #[inline] fn add(self,d:Self)->Self {
        Self(self.0.wrapping_add(d.0),self.1.wrapping_add(d.1))
    }
    /// Une ligne progressive sur une texture carrée de côté 2^bits.
    /// Les mots produits sont des indices de texels, pas des octets.
    pub fn row(mut self,step:Self,bits:u8,dst:&mut [u16])->Option<()>{
        if bits>8{return None}
        let mask=(1u16<<bits)-1;
        for texel in dst{
            *texel=(((self.1>>8)&mask)<<bits)|((self.0>>8)&mask);
            self=self.add(step);
        }
        Some(())
    }
}
/// Variation par colonne donnée en Q8. La variation par ligne lui est
/// orthogonale. L'origine se situe au premier échantillon de la première ligne.
pub struct Roto {pub origin:Uv,pub step:Uv}
impl Roto {
    pub fn next_row(&mut self,bits:u8,dst:&mut [u16])->Option<()> {
        self.origin.row(self.step,bits,dst)?;
        self.origin=self.origin.add(Uv(self.step.1.wrapping_neg(),self.step.0));
        Some(())
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Run<'a> {
    Repeat{index:u16,len:usize}, Consecutive{first:u16,len:usize}, Literal(&'a [u16])
}
/// Regrouper les accès aux texels. Aucun franchissement implicite de 65535 à 0.
pub fn runs(mut src:&[u16],mut emit:impl FnMut(Run<'_>)){
    fn pair(s:&[u16])->bool{
        s.len()>1 && (s[0]==s[1] || s[0].checked_add(1)==Some(s[1]))
    }
    while !src.is_empty(){
        let first=src[0];
        let mut len=1;
        if pair(src){
            let repeat=first==src[1];
            len=2;
            while len<src.len() && if repeat{src[len]==first}
                  else{src[len-1].checked_add(1)==Some(src[len])}{len+=1}
            if repeat{emit(Run::Repeat{index:first,len})}
            else{emit(Run::Consecutive{first,len})}
        }else{
            while len<src.len() && !pair(&src[len..]){len+=1}
            emit(Run::Literal(&src[..len]))
        }
        src=&src[len..];
    }
}

/// Rotation sans recopie de la table. Avancer seulement à la publication.
/// La phase peut décrire une pose, un plan ou une palette.
#[derive(Clone,Copy,Debug)]
pub struct Cycle<'a,T>{items:&'a [T],start:usize}
impl<'a,T> Cycle<'a,T>{
    pub fn new(items:&'a [T])->Option<Self>{
        if items.is_empty(){None}else{Some(Self{items,start:0})}
    }
    pub fn current(&self)->&'a T{&self.items[self.start]}
    pub fn parts(&self)->(&'a [T],&'a [T]){
        let (before,after)=self.items.split_at(self.start);
        (after,before)
    }
    pub fn commit(&mut self){
        self.start+=1;
        if self.start==self.items.len(){self.start=0}
    }
}
/// Préserver la transparence et décaler uniquement les quinze couleurs opaques.
pub fn cycle_ink(phase:&Cycle<'_,u16>,dst:&mut [u16;16])->Option<()>{
    let (a,b)=phase.parts();
    if a.len()+b.len()!=15{return None}
    dst[1..1+a.len()].copy_from_slice(a);
    dst[1+a.len()..].copy_from_slice(b);
    Some(())
}
