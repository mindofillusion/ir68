//! Quantification d'une direction en huit secteurs. Entrées Q8 signées.
//! Les axes sur les frontières restent dans le secteur diagonal.
#[inline(always)]
pub fn facing(x:i32,y:i32,mul:impl Fn(i32,i32)->i32)->i32 {
 let ax=x.abs();let ay=y.abs();
 let mut q=1;
 if mul(ay,256)<mul(ax,106){q=0}
 if mul(ax,256)<mul(ay,106){q=2}
 if x<0{q=4-q}
 if y<0{q=8-q}
 q&7
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation() {
        for (i,(x,y)) in [(1,0),(1,1),(0,1),(-1,1),(-1,0),(-1,-1),(0,-1),(1,-1)].iter().copied().enumerate() {
            assert_eq!(facing(x,y,|a,b| a*b),i as i32);
        }
        assert_eq!(facing(256,106,|a,b| a*b),1);
        assert_eq!(facing(256,105,|a,b| a*b),0);
    }
}
