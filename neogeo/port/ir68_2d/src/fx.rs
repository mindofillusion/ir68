//! Choix hors boucle d'un rendu pour des effets visuels simultanés.
//! Les profils doivent décrire le même résultat et toutes ses phases,
//! y compris l'entrée, les changements de pose et le masquage final.
use crate::{frame::{Timing,Usage},video::{anchor::Window,bands::PER_LINE}};

/// Bornes supplémentaires d'un groupe sur un rafraîchissement.
/// `work` exclut les écritures chiffrées par Timing.
#[derive(Clone,Copy,Debug,Default)]
pub struct Load {
    pub work:u32,
    pub words:u16,
    pub runs:u16,
    pub switches:u16,
    pub columns:u16,
}

/// Le jeu conserve toutes ses commandes prioritaires, y compris les
/// effets qui déterminent les dégâts. Réserver aussi les interruptions.
#[derive(Clone,Copy)]
pub struct Limits {
    pub window:Window,
    pub timing:Timing,
    pub base:Load,
    pub reserve:u32,
    pub words:u16,
    pub runs:u16,
    pub columns:u16,
    pub rom:u32,
    pub ram:u32,
}

/// Coûts additionnels d'une technique pour le groupe entier puis par effet.
/// ROM et RAM supplémentaires comprennent les emplacements du groupe complet.
#[derive(Clone,Copy,Debug)]
pub struct Variant {
    pub shared:Load,
    pub each:Load,
    pub rom:u32,
    pub ram:u32,
}

impl Variant {
    /// Le premier envoi est contigu par registre. Une page déjà initialisée
    /// peut exiger deux plages pour chacun des six registres variables.
    pub const fn quads_split(initial:bool, shared_work:u32, each_work:u32, rom:u32, ram:u32) -> Self {
        let mut v=Self::quads(initial,shared_work,each_work,rom,ram);
        v.shared.runs=12;
        v
    }


    /// Majorant des commandes pour un groupe Quads complet de N effets.
    /// Le nombre fourni à Limits::select doit être la capacité réservée N.
    /// Inclure le coût de la copie d'historique dans les cycles fournis.
    pub const fn quads(initial:bool, shared_work:u32, each_work:u32, rom:u32, ram:u32) -> Self {
        Self {
            shared:Load {
                work:shared_work,words:0,runs:if initial {7} else {6},switches:2,columns:0,
            },
            each:Load {
                work:each_work,words:if initial {14} else {12},runs:0,switches:0,columns:2,
            },
            rom,ram,
        }
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Plan {
    pub index:usize,
    pub work:u32,
    pub transfer:u32,
    pub columns:u16,
    pub words:u16,
    pub runs:u16,
    /// Après réserve CPU et prise en compte du décalage précédent maximal.
    pub work_left:u32,
    pub transfer_left:u32,
}

impl Limits {
    /// À appeler en contexte const ou au chargement. Le transfert précédent
    /// peut avoir consommé toute la fenêtre. Aucune division sur la cible.
    /// Les profils sont fournis par ordre de préférence à qualité identique.
    pub const fn select(self,count:u16,variants:&[Variant]) -> Option<Plan> {
        if count == 0 || self.window.usable == 0 || self.window.usable > self.window.period {
            return None
        }
        let mut i = 0;
        while i < variants.len() {
            if let Some(plan) = self.fit(i,count,variants[i]) { return Some(plan) }
            i += 1;
        }
        None
    }

    const fn fit(self,index:usize,n:u16,v:Variant) -> Option<Plan> {
        if v.rom > self.rom || v.ram > self.ram { return None }
        // Pour trois u16 et n u16, a + b + n*c <= u32::MAX.
        macro_rules! total {
            ($field:ident) => {
                self.base.$field as u32 + v.shared.$field as u32 + n as u32 * v.each.$field as u32
            }
        }
        let words = total!(words);
        let runs = total!(runs);
        let columns = total!(columns);
        let switches = total!(switches);
        if words > self.words as u32 || runs > self.runs as u32 ||
           columns > self.columns as u32 || columns > PER_LINE as u32 { return None }
        let usage = Usage {
            words:words as usize, runs:runs as usize, switches:switches as usize,
            reserved:columns as u16, peak:0,
        };
        let Some(transfer) = usage.cycles(self.timing) else { return None };
        if transfer > self.window.usable { return None }
        let Some(each) = v.each.work.checked_mul(n as u32) else { return None };
        let Some(common) = self.base.work.checked_add(v.shared.work) else { return None };
        let Some(work) = common.checked_add(each) else { return None };
        let available = self.window.period - self.window.usable;
        if self.reserve > available || work > available - self.reserve { return None }
        Some(Plan {
            index,work,transfer,columns:columns as u16,words:words as u16,runs:runs as u16,
            work_left:available-self.reserve-work,
            transfer_left:self.window.usable-transfer,
        })
    }
}

