//! Profil M1 à quatre pistes ADPCM-A et effets indépendants.
//!
//! Les commandes sont mises en file par le 68000. Le Z80 assure le tempo,
//! le départ différé, le passage au silence et les boucles. Une seule instance
//! de [Player] doit posséder le port. Le délai (0 à 65 535 pas PAL) est inscrit
//! dans le programme M1 à la compilation de chaque scène.
//!
//! | Ressource | Attribution de ce profil |
//! |---|---|
//! | ADPCM-A 0 à 3 | Une voix par piste, départ et fin sur pages de 256 octets dans la même banque de 1 Mio |
//! | ADPCM-A 4 et 5 | Libres, sans commande de jeu dans ce profil |
//! | ADPCM-B | Un flux, boucle moteur ou effet ponctuel, douze vitesses |
//! | SSG A et C | Tir sur A et explosion sur C, enveloppes indépendantes. Une nouvelle demande sur la même voie la redémarre |
//! | SSG B et FM | Réservés, aucune note programmée par ce profil |
//! | Timer B | Neuf périodes pour 180 ms, indépendant du VBlank |
//!
//! Les réglages de tempo, masque, pages et volume du lecteur historique
//! ne pilotent pas ce séquenceur. Utiliser uniquement [Request] avec ce profil.
//! Le changement de morceau coupe les quatre anciennes voix, sans fondu.
//! Une pause rend les voix muettes. La reprise conserve la durée restante
//! et attend les prochaines attaques. Le moteur reste indépendant.
//!
//! ```
//! use audio68::{Player, Song, Status, scene::Request};
//! let mut bus = Player::new();
//! assert_eq!(bus.request(Request::Once(Song::A)), Status::Added);
//! assert_eq!(bus.request(Request::Engine), Status::Added);
//! let token = bus.poll(0);
//! assert_eq!(token & 127, 23);
//! assert_eq!(bus.poll(0), 0);
//! assert_eq!(bus.poll(token) & 127, 35);
//! ```
use crate::{Command, Effect, Player, Song, Status};

/// Valeur à écrire en $26. Chaque unité du compteur vaut 1 152 cycles Z80
/// à 4 MHz. Amorcer avec l’index 0, précharger à nouveau 0 puis écrire 1 à la première IRQ.
/// Le YM2610 recharge la période avant d'interrompre le Z80.
pub const fn timer_b(index: u32) -> u8 {
    let j = index % 9;
    let before = (j * 625 + 4) / 9;
    let after = ((j + 1) * 625 + 4) / 9;
    (256 - (after - before)) as u8
}

/// Commandes applicables au programme M1 généré par audio113.py.
#[derive(Clone, Copy)]
pub enum Request {
    /// Attente initiale puis une lecture, sans retour au début.
    Once(Song),
    /// Départ immédiat et répétition.
    Loop(Song),
    Pause,
    Resume,
    Stop,
    Engine,
    /// Indice de la table des douze vitesses. Tout autre indice est refusé.
    Throttle(u8),
    Shot,
    Blast,
    SilenceEffects,
}
impl Player {
    /// Même file et mêmes acquittements que [Player::push]. Un accusé confirme
    /// le traitement de la demande. Le départ différé intervient ensuite.
    pub fn request(&mut self, r: Request) -> Status {
        self.push_encoded(match r {
            Request::Once(Song::A) => 23,
            Request::Once(Song::B) => 24,
            Request::Loop(s) => Command::Play(s).encode(),
            Request::Pause => Command::Pause.encode(),
            Request::Resume => Command::Resume.encode(),
            Request::Stop => Command::Stop.encode(),
            Request::Engine => Command::Fx(Effect::LoopB).encode(),
            Request::Throttle(n) => Command::PitchB(n).encode(),
            Request::Shot => Command::Fx(Effect::Accent).encode(),
            Request::Blast => Command::Fx(Effect::Noise).encode(),
            Request::SilenceEffects => Command::SilenceEffects.encode(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nine_periods_close_exactly() {
        let mut elapsed = 0i64;
        for i in 0..10307 {
            elapsed += (256 - timer_b(i) as i64) * 1152;
            let error = elapsed - (i as i64 + 1) * 80000;
            assert!(error.abs() <= 512);
            if i % 9 == 8 { assert_eq!(error, 0); }
        }
        assert_eq!(timer_b(u32::MAX), timer_b(u32::MAX % 9));
    }
    #[test]
    fn distinct_acks_and_effects() {
        let mut p = Player::new();
        assert_eq!(p.request(Request::Throttle(12)), Status::Invalid);
        for r in [Request::Once(Song::B), Request::Once(Song::B), Request::Shot, Request::Blast] {
            assert_eq!(p.request(r), Status::Added);
        }
        let mut last = 0;
        for b in [24,24,33,22] {
            let tx = p.poll(last);
            assert_ne!(tx, last);
            assert_eq!(tx & 127, b);
            last = tx;
        }
        assert_eq!(p.poll(last), 0);
        assert_eq!(p.acknowledged, 4);
    }
}
