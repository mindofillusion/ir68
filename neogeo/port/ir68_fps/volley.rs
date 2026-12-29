//! Rafales en ticks de simulation. Conserver le dépassement de l'échéance.
#[inline(always)]
pub fn crosses(old:i32,new:i32,fire:i32)->bool {old>fire && new<=fire}
#[inline(always)]
pub fn chance(base:i32,tiles:i32,in_view:bool)->i32 {
 base-if in_view{tiles<<4}else{tiles<<3}
}
#[inline(always)]
pub fn hit_power(tiles:i32,roll:i32)->i32 {
 if tiles<2{roll>>2}else if tiles<4{roll>>3}else{roll>>4}
}

/// Distance de tir sur une grille 64 × 64, case réservée de la cible.
#[inline(always)]
pub fn distance(cell:i32,x:i32,y:i32)->i32 {
 ((cell&63)-x).abs().max(((cell>>6)-y).abs())
}

/// L'échéance vient d'être franchie. Conserver la fraction de tic en excès.
#[inline(always)]
pub fn next_shot(timer:i32,period:i32)->i32 {timer+period}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence() {
        for step in 1..=7 {
            for (period,count) in [(10,6),(20,4)] {
                let mut timer = 60;
                let mut hits = 0;
                for t in (step..=120).step_by(step as usize) {
                    let old = timer;
                    timer -= step;
                    if crosses(old,timer,20) {
                        assert!(t >= 40 + period*hits && t < 40 + period*hits + step);
                        hits += 1;
                        if hits == count {break}
                        timer=next_shot(timer,period);
                    }
                }
                assert_eq!(hits,count);
            }
        }
    }
    #[test]
    fn portee() {
        assert_eq!(distance(129,1,2),0);
        assert_eq!(distance(4095,0,0),63);
        assert_eq!(chance(160,10,true),0);
        assert_eq!(chance(160,10,false),80);
        assert_eq!(hit_power(4,255),15);
    }
}
