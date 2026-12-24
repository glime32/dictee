//! Quand a-t-il commencé, quand a-t-il fini ? Au niveau sonore seulement, par rapport au bruit de la pièce.

pub const HZ: usize = 16000;
/// Une trame de 20 ms.
pub const TRAME: usize = HZ / 50;

/// Ce silence après la voix termine la dictée.
const FIN: usize = 80; // 1,6 s
/// Une pause qui pourrait être la fin.
pub const PAUSE: usize = 25; // 0,5 s
/// Sans voix du tout au bout de ce temps, on abandonne.
const RIEN: usize = 400; // 8 s
const TROP_LONG: usize = 1400; // 28 s : Whisper lit 30 s d'un coup
const VOIX_MIN: usize = 10; // 0,2 s
/// La voix dépasse le bruit d'au moins 8 dB.
const ECART: f32 = 8.0;
/// Une fois qu'il parle, une fin de mot plus faible compte encore.
const ECART_SUITE: f32 = 5.0;
/// Le bruit de la pièce est le plus calme des 4 dernières secondes : une phrase a toujours un creux dedans.
const CREUX: usize = 8;
const DEMI: usize = 25; // 0,5 s

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Etat {
    Attend,
    Parle,
    Fini,
    Rien,
}

pub struct Ecoute {
    /// Le plus calme de chaque demi-seconde.
    creux: [f32; CREUX],
    niveau: f32,
    trames: usize,
    /// Trames qui ont servi à mesurer le bruit.
    mesurees: usize,
    /// Trames de voix depuis le début, et de silence depuis la dernière.
    pub voix: usize,
    pub silence: usize,
    /// Le micro n'a donné que des zéros : coupé dans les réglages.
    pub muet: bool,
}

impl Ecoute {
    pub fn new() -> Self {
        Self { creux: [-45.0; CREUX], niveau: -90.0, trames: 0, mesurees: 0, voix: 0, silence: 0, muet: true }
    }

    pub fn trame(&mut self, son: &[f32]) -> Etat {
        self.trames += 1;
        self.muet &= son.iter().all(|x| *x == 0.0);
        // des zéros purs sont un trou dans le son, pas une pièce très calme
        let pleins = son.iter().filter(|x| **x != 0.0).count();
        if pleins < son.len() / 2 {
            self.silence += 1;
            return self.etat();
        }
        self.mesurees += 1;
        let energie = son.iter().map(|x| x * x).sum::<f32>() / pleins.max(1) as f32;
        let db = 10.0 * (energie + 1e-9).log10();
        self.niveau += (db - self.niveau) * if db > self.niveau { 0.5 } else { 0.2 };
        let place = self.mesurees / DEMI % CREUX;
        if self.mesurees % DEMI == 0 {
            self.creux[place] = self.niveau;
        }
        // les premières trames montent encore depuis le silence
        if self.mesurees > 10 {
            self.creux[place] = self.creux[place].min(self.niveau);
        }
        let bruit = self.creux.iter().copied().fold(-25.0, f32::min).max(-75.0);
        let ecart = if self.voix >= VOIX_MIN { ECART_SUITE } else { ECART };
        if self.niveau > bruit + ecart {
            self.voix += 1;
            self.silence = 0;
        } else {
            self.silence += 1;
        }
        self.etat()
    }

    fn etat(&self) -> Etat {
        let a_parle = self.voix >= VOIX_MIN;
        if self.trames >= TROP_LONG || (a_parle && self.silence >= FIN) {
            Etat::Fini
        } else if a_parle {
            Etat::Parle
        } else if self.trames >= RIEN {
            Etat::Rien
        } else {
            Etat::Attend
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (secondes, volume) : du bruit de volume donné. Rend l'état final et l'instant où il arrive.
    fn jouer(morceaux: &[(f32, f32)]) -> (Etat, f32) {
        let mut e = Ecoute::new();
        let mut graine = 1u32;
        let mut n = 0;
        for (duree, volume) in morceaux {
            for _ in 0..(duree * 50.0) as usize {
                let son: Vec<f32> = (0..TRAME)
                    .map(|_| {
                        graine = graine.wrapping_mul(1664525).wrapping_add(1013904223);
                        (graine as f32 / u32::MAX as f32 * 2.0 - 1.0) * volume
                    })
                    .collect();
                n += 1;
                let etat = e.trame(&son);
                if matches!(etat, Etat::Fini | Etat::Rien) {
                    return (etat, n as f32 / 50.0);
                }
            }
        }
        (Etat::Attend, n as f32 / 50.0)
    }

    #[test]
    fn s_arrete_apres_la_voix() {
        for piece in [0.0005, 0.003, 0.01] {
            let (etat, t) = jouer(&[(1.0, piece), (3.0, 0.15), (0.8, piece), (2.0, 0.1), (4.0, piece)]);
            assert_eq!(etat, Etat::Fini);
            assert!((8.2..9.2).contains(&t), "pièce {piece} : {t} s");
        }
        // il parle tout de suite
        let (etat, t) = jouer(&[(2.0, 0.1), (4.0, 0.002)]);
        assert!(etat == Etat::Fini && (3.4..4.4).contains(&t), "{t} s");
        assert_eq!(jouer(&[(12.0, 0.002)]), (Etat::Rien, 8.0));
        // un micro qui s'ouvre sur des zéros, puis un trou en pleine phrase et un autre après
        let (etat, t) = jouer(&[(0.5, 0.0), (1.0, 0.002), (1.5, 0.1), (0.1, 0.0), (1.5, 0.1), (0.4, 0.002), (0.1, 0.0), (6.0, 0.002)]);
        assert!(etat == Etat::Fini && (6.0..7.0).contains(&t), "trous : {t} s");
        // voix faible, à 11 dB du bruit, presque sans pause
        let (etat, t) = jouer(&[(1.0, 0.003), (3.6, 0.0105), (0.4, 0.003), (3.6, 0.0105), (4.0, 0.003)]);
        assert!(etat == Etat::Fini && (10.0..11.0).contains(&t), "voix faible : {t} s");
    }
}
