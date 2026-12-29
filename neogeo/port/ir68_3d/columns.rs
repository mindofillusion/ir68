//! Planifier des colonnes indépendantes par tuile de 16 pixels.
//!
//! ```
//! use ir68_3d::columns::{Grid,Column,layout};
//! let mut grid:Grid=[[0;20];13];
//! grid[0][3]=2; grid[2][3]=1;
//! let mut out=[Column::EMPTY;8];
//! let result=layout(&grid,&[0;13],1,92,&mut out).unwrap();
//! assert_eq!((result.used,result.padding,result.rows[1]),(2,1,1));
//! ```
use crate::bands::{COLUMNS,PER_LINE};
/// Nombre de couches dans chaque case. Les couches sont numérotées du fond vers l’œil.
pub type Grid=[[u8;20];13];
/// Une colonne débute à la ligne de tuiles first. Le champ layer
/// sélectionne la même profondeur de dessin dans toutes les cases.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
#[repr(C)]
pub struct Column{pub x:u8,pub layer:u8,pub first:u8,pub height:u8}
impl Column{
    pub const EMPTY:Self=Self{x:0,layer:0,first:0,height:0};
    /// Origine de la grille dans les coordonnées verticales SCB du LSPC.
    pub fn y_word(self,origin:u16)->Option<u16>{
        let y=origin as u32+self.first as u32*16;
        if y>=512 || self.height==0 || self.height>13 {return None;}
        Some((((512-y)&511)<<7)as u16 |self.height as u16)
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Report{
    pub used:usize,pub rows:[u8;13],pub peak:u8,pub padding:usize,pub protected:[u8;13]
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Fault{Limit,Protected{row:usize,required:u16},Line{row:usize,required:u16},Screen{required:usize}}
/// Réserver les cases protégées avant le décor. Un bit par colonne dans chaque ligne.
/// Une colonne de raccord est toujours comptée, même avec des pixels transparents.
/// Le plafond absolu est de 96. soft borne uniquement les raccords facultatifs.
/// En cas d'échec, la sortie est inchangée. Le planificateur amont doit simplifier
/// une case non protégée ou réduire les éléments hors champ avant de réessayer.
pub fn layout(grid:&Grid,guard:&[u32;13],gap:u8,soft:u8,out:&mut[Column])->Result<Report,Fault>{
    if soft==0||soft as u16>PER_LINE||guard.iter().any(|&v|v>>20!=0){return Err(Fault::Limit)}
    let mut r=Report{used:0,rows:[0;13],peak:0,padding:0,protected:[0;13]};
    for important in [true,false]{
        for y in 0..13{
            for x in 0..20{
                if (guard[y]&(1<<x)!=0)!=important{continue;}
                let n=r.rows[y]as u16+grid[y][x]as u16;
                if n>PER_LINE{return Err(if important{Fault::Protected{row:y,required:n}}else{Fault::Line{row:y,required:n}})}
                r.rows[y]=n as u8;
            }
        }
        if important{r.protected=r.rows;}
    }
    let base=r;
    // Deux passages pour n'écrire qu'après validation du nombre de colonnes.
    for publish in [false,true]{
        r=base;
        for x in 0..20{
            let highest=grid.iter().map(|line|line[x]).max().unwrap_or(0);
            for k in 0..highest{
                let mut start=13;
                let mut last=0;
                for y in 0..=13{
                    if y<13&&grid[y][x]<=k{continue;}
                    if start<13{
                        let space=y-last-1;
                        if y!=13 && space<=gap as usize && (last+1..y).all(|a|r.rows[a]<soft){
                            for line in last+1..y{r.rows[line]+=1;}
                            r.padding+=space;
                        }else{
                            if publish{out[r.used]=Column{x:x as u8,layer:k,first:start as u8,height:(last-start+1)as u8};}
                            r.used+=1;
                            start=y;
                        }
                    }else{start=y;}
                    last=y;
                }
            }
        }
        if r.used>out.len().min(COLUMNS as usize){return Err(Fault::Screen{required:r.used})}
    }
    r.peak=*r.rows.iter().max().unwrap_or(&0);
    Ok(r)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn thresholds(){
        let mut g=[[0;20];13];
        let mut v=[Column::EMPTY;381];
        for n in [92,96] {g[1][0]=n;let r=layout(&g,&[1;13],0,92,&mut v).unwrap();assert_eq!(r.protected[1],n);}
        let copy=v;
        g[1][0]=97;assert_eq!(layout(&g,&[1;13],0,92,&mut v),Err(Fault::Protected{row:1,required:97}));
        assert_eq!(v,copy);
        g[1][0]=96;g[1][1]=1;assert_eq!(layout(&g,&[1;13],0,92,&mut v),Err(Fault::Line{row:1,required:97}));
        assert_eq!(v,copy);
    }
    #[test]fn screen(){
        let mut g=[[0;20];13];let mut v=[Column::EMPTY;382];
        for y in 0..4{g[y][y]=96;}
        g[3][3]=93;
        assert_eq!(layout(&g,&[0;13],0,92,&mut v).unwrap().used,381);
        g[3][3]=94;
        assert_eq!(layout(&g,&[0;13],0,92,&mut v),Err(Fault::Screen{required:382}));
    }
    #[test]fn transparent(){
        let mut g=[[0;20];13];let mut v=[Column::EMPTY;381];
        g[0][0]=3;g[2][0]=3;g[1][1]=91;
        let r=layout(&g,&[0;13],1,92,&mut v).unwrap();
        assert_eq!((r.rows[1],r.padding,r.used),(92,1,96));
        assert_eq!(v[0].height,3);
        assert!(v[..r.used].windows(2).all(|t|(t[0].x,t[0].layer)<=(t[1].x,t[1].layer)));
    }
}

/// Variante locale déjà contrôlée contre la référence. Le producteur garantit
/// que les objets protégés gardent exactement leur masque et leur couleur.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
#[repr(C)]
pub struct Choice {pub columns:u8,pub fix:u8,pub error:u16}
/// Stockage réutilisable entre lignes. 2 716 octets, sans allocation dynamique.
pub struct Workspace {pub path:[[u8;97];20],pub scores:[[u32;97];2]}
impl Workspace {
    pub const fn new()->Self{Self{path:[[0;97];20],scores:[[0;97];2]}}
    /// Choisir au plus 20 variantes, une par case dans l'ordre fourni.
    /// Placer d'abord les cases protégées et indiquer leur nombre dans first.
    /// Minimiser les erreurs, puis les écritures estimées et enfin la largeur.
    /// Renvoyer le coût et les indices dans l'ordre des entrées. Ne pas changer
    /// les indices de sortie en cas d'échec. Jusqu'à 255 choix par case.
    pub fn select(&mut self,options:&[&[Choice]],first:usize,limit:u8,max_error:u16,
        selected:&mut[u8])->Option<(u8,u16)>{
        let cap=limit as usize;
        if cap>96 || options.len()>20 || first>options.len() || selected.len()<options.len() || max_error>256{return None;}
        self.scores[0].fill(u32::MAX);self.scores[0][0]=0;
        for (i,&items) in options.iter().enumerate(){
            if items.is_empty() || items.len()>255{return None;}
            let a=i%2;
            self.scores[1-a].fill(u32::MAX);
            for (j,p) in items.iter().enumerate(){
                if p.error>max_error||p.fix>4||(i<first&&p.error!=0){continue;}
                let n=p.columns as usize;
                for x in n..=cap{
                    let prev=self.scores[a][x-n];
                    if prev==u32::MAX{continue;}
                    // Au plus 3 × 96 + 4 × 20 = 368 unités.
                    let score=prev+(p.error as u32)*512+(n as u32)*3+p.fix as u32;
                    if score<self.scores[1-a][x]{
                        self.scores[1-a][x]=score;self.path[i][x]=j as u8;
                    }
                }
            }
        }
        let costs=&self.scores[options.len()%2];
        let width=(0..=cap).min_by_key(|&x|costs[x])?;
        if costs[width]==u32::MAX{return None;}
        let mut x=width;
        for i in (0..options.len()).rev(){
            let j=self.path[i][x];selected[i]=j;
            x-=options[i][j as usize].columns as usize;
        }
        Some((width as u8,(costs[width]/512)as u16))
    }
}
#[cfg(test)]
mod selection_tests{
    use super::*;
    #[test]fn reservation(){
        let mut w=Workspace::new();
        assert_eq!(core::mem::size_of::<Workspace>(),2716);
        let opt=[Choice{columns:6,fix:0,error:0},Choice{columns:3,fix:2,error:1}];
        let mut ids=[99;2];
        assert_eq!(w.select(&[&opt,&opt],1,8,8,&mut ids),None);
        assert_eq!(ids,[99;2]);
        assert_eq!(w.select(&[&opt,&opt],1,9,8,&mut ids),Some((9,1)));
        assert_eq!(ids,[0,1]);
        assert_eq!(w.select(&[&opt,&opt],0,6,0,&mut ids),None);
        assert_eq!(w.select(&[&opt,&opt],0,6,1,&mut ids),Some((6,2)));
    }
}
