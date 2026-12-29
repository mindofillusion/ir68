//! Planification sur l’hôte. Vérifie chaque tuile et émet des couches en ordre de dessin.
use ir68_3d::{dictionary::{Policy,Index},primitives::signature,motif::Tile};
use std::collections::BTreeMap;
type Pattern=[u8;256];
type Mask=[u64;4];
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Draw{pub slot:u16,pub flip:u8,pub palette:[u8;16]}
impl Draw{
    fn mono(slot:u16,flip:u8,code:u8)->Self{
        let mut palette=[0;16];palette[1]=code;Self{slot,flip,palette}
    }
}
pub struct Bank<'a>{
    planes:&'a[u8],index:Index<'a>,
    masks:Vec<(u16,Mask,u16,u8)>,
    pairs:Vec<(Mask,Mask,u16,u8)>,
    by_mask:BTreeMap<Mask,(u16,u8)>
}
fn count(m:&Mask)->u16{m.iter().map(|x|x.count_ones()as u16).sum()}
fn bit(m:&mut Mask,k:usize){m[k>>6]|=1u64<<(k&63);}
fn xor(f:u8)->usize{[0,15,240,255][f as usize]}
fn code(p:&[u8],k:usize)->u8{
    let start=if k&8==0{64}else{0}+(k/16)*4;
    let read=|d:usize| (p[start+d]>>(k&7))&1;
    read(0)|(read(2)<<1)|(read(1)<<2)|(read(3)<<3)
}
#[derive(Clone,Debug)]
pub struct Plan{
    pub layers:Vec<Draw>,pub preview:Pattern,pub error:u16,
    pub accepted:bool,pub direct:bool
}
impl<'a> Bank<'a>{
    pub fn from_bytes(planes:&'a[u8],index:&'a[u8])->Self{
        assert_eq!(planes.len()%128,0);
        let index=Index::read(index,planes.len()/128).unwrap();
        let mut by_mask=BTreeMap::new();
        let mut pairs=Vec::new();
        for (i,p) in planes.chunks_exact(128).enumerate(){
            assert_eq!(index.candidate(signature(p.try_into().unwrap())),Some(i as u16));
            if i==0{assert_eq!(p,[0;128]);continue;}
            if p.chunks_exact(4).any(|q|q[1..]!=[0;3]){
                if (0..256).all(|k|code(p,k)<=2){
                    for flip in 0..4{
                        let (mut a,mut b)=([0;4],[0;4]);
                        for k in 0..256{match code(p,k^xor(flip)){1=>bit(&mut a,k),2=>bit(&mut b,k),_=>{}}}
                        pairs.push((a,b,i as u16,flip));
                    }
                }
                continue;
            }
            for flip in 0..4{
                let mut m=[0;4];
                for k in 0..256{if code(p,k^xor(flip))!=0{bit(&mut m,k);}}
                by_mask.entry(m).or_insert((i as u16,flip));
            }
        }
        let mut masks=by_mask.iter().map(|(&m,&(i,f))|(count(&m),m,i,f)).collect::<Vec<_>>();
        masks.sort_by_key(|r|std::cmp::Reverse(r.0));
        for k in 0..256{let mut m=[0;4];bit(&mut m,k);assert!(by_mask.contains_key(&m));}
        Self{planes,index,masks,pairs,by_mask}
    }
    fn hit(&self,p:&Pattern)->Option<Draw>{
        let t=Tile::canonical(&p.map(u32::from))?;
        if t.colors==0 || t.colors>15{return None;}
        let shape=&t.layers[0];
        let slot=self.index.candidate(signature(&shape.planes))?;
        let a=slot as usize*128;
        if self.planes[a..a+128]!=shape.planes{return None;}
        Some(Draw{slot,flip:t.flip,palette:shape.palette.map(|q|q as u8)})
    }
    fn apply(&self,out:&mut Pattern,op:Draw){
        let start=128*op.slot as usize;
        let p=&self.planes[start..start+128];
        for (k,v) in out.iter_mut().enumerate(){
            let role=code(p,k^xor(op.flip));
            if role!=0{*v=op.palette[role as usize];}
        }
    }
    fn split(&self,p:&Pattern)->Option<Vec<Draw>>{
        // Partitions en deux bandes indépendantes. Les deux pièces doivent exister.
        for n in [8,4,12,2,14,1,15,6,10,3,13,5,11,7,9]{
            for vertical in [true,false]{
                let half=|i:usize|if vertical{i%16<n}else{i/16<n};
                let a=std::array::from_fn(|i|if half(i){p[i]}else{0});
                if let Some(first)=self.hit(&a){
                    let b=std::array::from_fn(|i|if half(i){0}else{p[i]});
                    if let Some(second)=self.hit(&b){return Some(vec![first,second]);}
                }
            }
        }
        None
    }
    fn cover(&self,mut target:Mask,color:u8,ops:&mut Vec<Draw>){
        while target!=[0;4]{
            if let Some(&(slot,flip))=self.by_mask.get(&target){
                ops.push(Draw::mono(slot,flip,color));break;
            }
            let n=count(&target);
            let start=self.masks.partition_point(|r|r.0>n);
            let &(_,part,slot,flip)=self.masks[start..].iter().find(|r|{
                let p=r.1;
                (p[0]&!target[0])|(p[1]&!target[1])|(p[2]&!target[2])|(p[3]&!target[3])==0
            }).expect("masque ponctuel absent");
            for i in 0..4{target[i]&=!part[i];}
            ops.push(Draw::mono(slot,flip,color));
        }
    }
    // Les superpositions d'une même couleur sont sans effet. Une première
    // couleur peut aussi se prolonger sous celles qui vont la recouvrir.
    fn covered(&self,mut target:Mask,allowed:Mask,color:u8,ops:&mut Vec<Draw>){
        while target!=[0;4]{
            if let Some(&(slot,flip))=self.by_mask.get(&target){
                ops.push(Draw::mono(slot,flip,color));break;
            }
            let need=count(&target);
            let mut most=0;
            let mut next=None;
            let start=self.masks.partition_point(|r|r.0>count(&allowed));
            for &(area,p,i,f) in &self.masks[start..]{
                if area<=most{break;}
                if (0..4).any(|k|p[k]&!allowed[k]!=0){continue;}
                let gain=count(&std::array::from_fn(|k|p[k]&target[k]));
                if gain>most{
                    most=gain;next=Some((p,i,f));
                    if gain==need{break;}
                }
            }
            let (part,i,f)=next.unwrap();
            ops.push(Draw::mono(i,f,color));
            for k in 0..4{target[k]&=!part[k];}
        }
    }
    fn assess(&self,p:&Pattern,policy:Policy,protected:Option<u8>,layers:Vec<Draw>,direct:bool)->Plan{
        let mut img=[0;256];
        for &op in layers.iter().take(policy.layers as usize){self.apply(&mut img,op);}
        let preview=img;
        for &op in layers.iter().skip(policy.layers as usize){self.apply(&mut img,op);}
        assert_eq!(&img,p);
        let mut error=0;
        let mut sensitive=false;
        for (&v,&w) in p.iter().zip(&preview){
            if v!=w{
                error+=1;
                sensitive|=Some(v)==protected||Some(w)==protected||!preview.contains(&v);
            }
        }
        let accepted=policy.accept(layers.len().min(policy.layers as usize),error,sensitive);
        Plan{layers,preview,error,accepted,direct}
    }
    // Choisir une sous-couche bicolore qui ne déborde jamais sur le fond.
    // Les écarts de couleur restants se corrigent par surimpression opaque.
    fn repaint(&self,full:Mask,roles:&BTreeMap<u8,Mask>,p:&Pattern,policy:Policy,protected:Option<u8>,best:&mut Plan){
        let mut gain=0;
        let mut picked=None;
        let fit=|m:Mask| roles.iter().map(|(&c,b)|{
            let mut n=0;
            for k in 0..4{n+=(b[k]&m[k]).count_ones();}
            (n,c)
        }).max().unwrap();
        for &(a,b,i,f) in &self.pairs{
            if (0..4).any(|k|((a[k]|b[k])&!full[k])!=0){continue;}
            let (n,c)=fit(a);
            let (m,d)=fit(b);
            if n+m>gain{
                gain=n+m;
                let mut op=Draw::mono(i,f,c);
                op.palette[2]=d;
                picked=Some(op);
            }
        }
        let Some(op)=picked else{return};
        let mut corrected=vec![op];
        let mut result=[0;256];
        self.apply(&mut result,op);
        let mut errors=[0;256];
        for k in 0..256{if p[k]!=result[k]{errors[k]=p[k];}}
        if let Some(q)=self.hit(&errors){
            corrected.push(q);
        }else{
            for &c in roles.keys(){
                let mut m=[0;4];
                for k in 0..256{if errors[k]==c{bit(&mut m,k);}}
                self.cover(m,c,&mut corrected);
            }
            corrected[1..].sort_by_key(|op|{
                let p=&self.planes[op.slot as usize*128..][..128];
                let weight=p.iter().map(|v|v.count_ones()).sum::<u32>();
                (Some(op.palette[1])!=protected,std::cmp::Reverse(weight))
            });
        }
        let plan=self.assess(p,policy,protected,corrected,false);
        let score=|q:&Plan|(!q.accepted,q.error,q.layers.len());
        if score(&plan)<score(best){*best=plan;}
    }
    /// Le plan complet est exact. Ne prendre le préfixe que si accepted est vrai.
    pub fn compose(&self,p:&Pattern,policy:Policy,protected:Option<u8>)->Plan{
        if *p==[0;256]{return self.assess(p,policy,protected,vec![],true);}
        if let Some(op)=self.hit(p){return self.assess(p,policy,protected,vec![op],true);}
        if let Some(ops)=self.split(p){return self.assess(p,policy,protected,ops,false);}
        let mut masks=BTreeMap::<u8,Mask>::new();
        let mut full=[0;4];
        for (k,&c) in p.iter().enumerate(){
            if c==0{continue;}
            bit(masks.entry(c).or_default(),k);bit(&mut full,k);
        }
        let mut pieces=vec![];
        for (&c,&m) in &masks{
            self.cover(m,c,&mut pieces);
        }
        pieces.sort_by_key(|op|{
            let p=&self.planes[op.slot as usize*128..][..128];
            let weight=p.iter().map(|v|v.count_ones()).sum::<u32>();
            (Some(op.palette[1])!=protected,std::cmp::Reverse(weight))
        });
        let mut best=self.assess(p,policy,protected,pieces.clone(),false);
        if masks.len()>1{
            if let Some(&(slot,flip))=self.by_mask.get(&full){
                for &base in masks.keys(){
                    let mut r=vec![Draw::mono(slot,flip,base)];
                    r.extend(pieces.iter().filter(|op|op.palette[1]!=base).copied());
                    let plan=self.assess(p,policy,protected,r,false);
                    let score=|q:&Plan|(!q.accepted,q.error,q.layers.len());
                    if score(&plan)<score(&best){best=plan;}
                }
            }
        }
        if masks.len()>1 && best.layers.len()>2{
            self.repaint(full,&masks,p,policy,protected,&mut best);
        }
        if best.layers.len()>2{
            let mut independent=Vec::new();
            for (&c,&m) in &masks{self.covered(m,m,c,&mut independent);}
            independent.sort_by_key(|op|{
                let p=&self.planes[op.slot as usize*128..][..128];
                (Some(op.palette[1])!=protected,std::cmp::Reverse(p.iter().map(|v|v.count_ones()).sum::<u32>()))
            });
            let score=|q:&Plan|(!q.accepted,q.error,q.layers.len());
            let cand=self.assess(p,policy,protected,independent.clone(),false);
            if score(&cand)<score(&best){best=cand;}
            if masks.len()>1{
                for (&c,&m) in &masks{
                    let mut draw=vec![];
                    self.covered(m,full,c,&mut draw);
                    draw.extend(independent.iter().filter(|op|op.palette[1]!=c).copied());
                    let plan=self.assess(p,policy,protected,draw,false);
                    if score(&plan)<score(&best){best=plan;}
                }
            }
        }
        best
    }
}
