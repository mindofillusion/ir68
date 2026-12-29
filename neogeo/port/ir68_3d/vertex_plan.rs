//! Réduire les calculs aux entrées effectivement utilisées par le dessin.
//! Calcul hors ligne, par pose. Une découpe conserve l'ordre de ses extrémités.
//!
//! ```
//! use ir68_3d::vertex_plan::{Input, Plan};
//! let p = Input::Point([17, 0, 17000]);
//! let q = Input::Point([19, 0, 17000]);
//! let plan = Plan::new(&[p, q, p], &[2, 0], true).unwrap();
//! assert_eq!(plan.inputs(), &[p]);
//! assert_eq!(plan.indices(), &[0,0]);
//! ```
use crate::projection_batch::Band;
use std::{collections::BTreeMap, vec::Vec};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Input {
    Point([i32;3]),
    Crossing([i32;6]),
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Route { Batch(u8), Scalar, Clip }

impl Input {
    pub fn route(self, group:bool) -> Route {
        match self {
            Input::Point(p) => match Band::classify(p) {
                Band::Deep(s) if group => Route::Batch(s),
                _ => Route::Scalar,
            },
            Input::Crossing(_) => Route::Clip,
        }
    }
}

/// Indices de sortie dans l'ordre des références du client.
/// Deux entrées ne sont partagées qu'en cas d'égalité de tous les bits 3D.
pub struct Plan {
    inputs:Vec<Input>,
    indices:Vec<usize>,
}
impl Plan {
    /// Plan par défaut. Active le regroupement exact des points intérieurs.
    pub fn compile(source:&[Input], refs:&[usize]) -> Option<Self> {
        Self::new(source,refs,true)
    }
    /// Refuse une référence invalide. Les références ne doivent pas omettre
    /// les points de contrôle de courbe ni les sections au plan proche.
    pub fn new(source:&[Input], refs:&[usize], group:bool) -> Option<Self> {
        let mut positions = std::collections::BTreeSet::new();
        let mut inputs = Vec::new();
        for &idx in refs {
            let item = *source.get(idx)?;
            if positions.insert(item) { inputs.push(item); }
        }
        inputs.sort_by_key(|i|i.route(group));
        let map:BTreeMap<_,_> = inputs.iter().enumerate().map(|(i,&p)|(p,i)).collect();
        let indices:Vec<_> = refs.iter().map(|&i|map[&source[i]]).collect();
        for (&idx,&r) in indices.iter().zip(refs) {
            if inputs.get(idx)!=source.get(r) { return None; }
        }
        for item in &inputs {
            if let (Input::Point(p),Route::Batch(s))=(*item,item.route(group)) {
                if crate::projection_batch::project(p,Band::Deep(s))!=crate::perspective::wide(p) {
                    return None;
                }
            }
        }
        Some(Self { inputs,indices })
    }
    pub fn inputs(&self)->&[Input] { &self.inputs }
    pub fn indices(&self)->&[usize] { &self.indices }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_only() {
        let data = [Input::Point([1,0,50000]),Input::Point([2,0,50000]),
                    Input::Crossing([1,2,3,4,5,6]),Input::Crossing([4,5,6,1,2,3])];
        let refs = [3,0,1,2,0];
        let p = Plan::new(&data,&refs,true).unwrap();
        assert_eq!(p.inputs().len(),4);
        for (&idx,src) in p.indices().iter().zip(refs) {
            assert_eq!(p.inputs()[idx],data[src]);
        }
        assert!(Plan::new(&data,&[4],false).is_none());
        assert!(Plan::new(&data,&[],true).unwrap().inputs().is_empty());
    }
}
