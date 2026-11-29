//! Détection du raccourci, indépendante de la plateforme (donc testable).
//!
//! Deux formes de raccourci :
//! - **uniquement des modificateurs** (ex. AltGr+Shift) : déclenché quand toutes les touches
//!   ont été tenues ensemble puis **toutes relâchées**, à condition qu'**aucune autre touche**
//!   n'ait été pressée entre-temps. Ainsi AltGr+0 (@), AltGr+3 (#) ou AltGr+E (€) ne déclenchent
//!   jamais rien, et aucun événement n'est bloqué : la frappe normale est intacte ;
//! - **modificateurs + une touche** (ex. Ctrl+Alt+Space) : déclenché à l'appui de la touche ;
//!   seule cette touche est alors interceptée (là où la plateforme le permet).

/// Touche logique, après traduction depuis le code de la plateforme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Ctrl,
    Shift,
    Alt,
    /// Alt droit (AltGr sur les claviers européens).
    AltGr,
    Super,
    /// Lettre majuscule A–Z ou chiffre 0–9.
    Char(char),
    Space,
    /// Touche de fonction F1–F24.
    F(u8),
    /// Toute autre touche (elle compte pour « une autre touche a été pressée »).
    Other,
}

pub const CTRL: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;
pub const ALTGR: u8 = 8;
pub const SUPER: u8 = 16;

impl Key {
    /// Bit du modificateur, ou 0 pour une touche ordinaire.
    pub fn modifier_bit(self) -> u8 {
        match self {
            Key::Ctrl => CTRL,
            Key::Shift => SHIFT,
            Key::Alt => ALT,
            Key::AltGr => ALTGR,
            Key::Super => SUPER,
            _ => 0,
        }
    }
}

/// Raccourci : un ensemble de modificateurs et éventuellement une touche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub mods: u8,
    pub key: Option<Key>,
}

impl Chord {
    /// Analyse une chaîne comme « AltGr+Shift », « ctrl+alt+space » ou « Super+Shift+L ».
    pub fn parse(s: &str) -> Option<Chord> {
        let mut mods = 0u8;
        let mut key = None;
        for part in s.split('+').map(|p| p.trim().to_lowercase()) {
            let bit = match part.as_str() {
                "ctrl" | "control" | "ctl" => CTRL,
                "shift" | "maj" => SHIFT,
                "alt" => ALT,
                "altgr" => ALTGR,
                "super" | "win" | "meta" | "logo" => SUPER,
                _ => 0,
            };
            if bit != 0 {
                mods |= bit;
                continue;
            }
            if key.is_some() {
                return None; // une seule touche ordinaire autorisée
            }
            key = Some(match part.as_str() {
                "space" | "espace" => Key::Space,
                p if p.len() == 1 && p.chars().all(|c| c.is_ascii_alphanumeric()) => {
                    Key::Char(p.chars().next()?.to_ascii_uppercase())
                }
                p if p.starts_with('f') => {
                    let n: u8 = p[1..].parse().ok()?;
                    if !(1..=24).contains(&n) {
                        return None;
                    }
                    Key::F(n)
                }
                _ => return None,
            });
        }
        match key {
            // Au moins deux modificateurs si pas de touche : « Shift » seul serait un piège.
            None if mods.count_ones() >= 2 => Some(Chord { mods, key }),
            Some(Key::F(_)) => Some(Chord { mods, key }),
            Some(_) if mods != 0 => Some(Chord { mods, key }),
            _ => None,
        }
    }

    /// Forme canonique, ex. « AltGr+Shift ».
    pub fn to_label(self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (bit, name) in [(CTRL, "Ctrl"), (ALT, "Alt"), (ALTGR, "AltGr"), (SHIFT, "Shift"), (SUPER, "Super")] {
            if self.mods & bit != 0 {
                parts.push(name.into());
            }
        }
        match self.key {
            Some(Key::Char(c)) => parts.push(c.to_string()),
            Some(Key::Space) => parts.push("Space".into()),
            Some(Key::F(n)) => parts.push(format!("F{n}")),
            _ => {}
        }
        parts.join("+")
    }

    /// Forme attendue par le portail XDG GlobalShortcuts (ex. « CTRL+ALT+space »).
    /// Le portail n'accepte pas les raccourcis sans touche ordinaire : `None` dans ce cas.
    pub fn to_portal_trigger(self) -> Option<String> {
        let key = match self.key? {
            Key::Char(c) => c.to_ascii_lowercase().to_string(),
            Key::Space => "space".into(),
            Key::F(n) => format!("F{n}"),
            _ => return None,
        };
        let mut parts: Vec<String> = Vec::new();
        for (bit, name) in [(CTRL, "CTRL"), (ALT, "ALT"), (SHIFT, "SHIFT"), (SUPER, "LOGO")] {
            if self.mods & bit != 0 {
                parts.push(name.into());
            }
        }
        if self.mods & ALTGR != 0 {
            return None;
        }
        parts.push(key);
        Some(parts.join("+"))
    }
}

/// Ce que la couche plateforme doit faire de l'événement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    /// Le raccourci vient d'être déclenché.
    pub fire: bool,
    /// L'événement doit être intercepté (uniquement la touche ordinaire d'un raccourci).
    pub swallow: bool,
}

/// Au-delà de ce délai sans aucun événement, on considère l'état comme périmé
/// (un relâchement a pu être perdu, ex. écran de verrouillage). Une touche tenue
/// génère des répétitions bien plus souvent que ça.
const STALE_MS: u64 = 3000;

/// Machine à états qui reçoit chaque appui/relâchement et dit quand déclencher.
#[derive(Debug)]
pub struct ChordDetector {
    chord: Chord,
    /// Modificateurs actuellement tenus (masque de bits).
    held: u8,
    /// Toutes les touches du raccourci ont été tenues ensemble.
    armed: bool,
    /// Une touche étrangère au raccourci a été pressée pendant la séquence.
    spoiled: bool,
    /// La touche ordinaire du raccourci est actuellement tenue (et interceptée).
    key_down: bool,
    last_ms: u64,
}

impl ChordDetector {
    pub fn new(chord: Chord) -> Self {
        ChordDetector { chord, held: 0, armed: false, spoiled: false, key_down: false, last_ms: 0 }
    }

    pub fn set_chord(&mut self, chord: Chord) {
        *self = ChordDetector::new(chord);
    }

    pub fn chord(&self) -> Chord {
        self.chord
    }

    /// Traite un événement clavier. `time_ms` est un horodatage monotone en millisecondes.
    pub fn on_event(&mut self, key: Key, pressed: bool, time_ms: u64) -> Action {
        if time_ms.saturating_sub(self.last_ms) > STALE_MS && !self.key_down {
            self.held = 0;
            self.armed = false;
            self.spoiled = false;
        }
        self.last_ms = time_ms;

        let bit = key.modifier_bit();
        if bit != 0 {
            self.on_modifier(bit, pressed)
        } else {
            self.on_key(key, pressed)
        }
    }

    fn on_modifier(&mut self, bit: u8, pressed: bool) -> Action {
        let mut action = Action::default();
        if pressed {
            // Répétition automatique d'une touche déjà tenue : rien à faire.
            if self.held & bit != 0 {
                return action;
            }
            self.held |= bit;
            if self.chord.key.is_none() {
                if self.chord.mods & bit == 0 {
                    self.spoiled = true;
                }
                if self.held == self.chord.mods && !self.spoiled {
                    self.armed = true;
                }
            }
        } else {
            self.held &= !bit;
            if self.held == 0 {
                action.fire = self.chord.key.is_none() && self.armed && !self.spoiled;
                self.armed = false;
                self.spoiled = false;
            }
        }
        action
    }

    fn on_key(&mut self, key: Key, pressed: bool) -> Action {
        let mut action = Action::default();
        match self.chord.key {
            None => {
                if pressed && self.held != 0 {
                    self.spoiled = true;
                }
            }
            Some(target) if target == key => {
                if pressed {
                    if self.key_down {
                        action.swallow = true; // répétition de la touche du raccourci
                    } else if self.held == self.chord.mods {
                        self.key_down = true;
                        action.fire = true;
                        action.swallow = true;
                    }
                } else if self.key_down {
                    self.key_down = false;
                    action.swallow = true;
                }
            }
            Some(_) => {}
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Key::*;

    /// Rejoue une séquence (touche, appui ?) et renvoie le nombre de déclenchements.
    fn run(chord: &str, events: &[(Key, bool)]) -> usize {
        let mut d = ChordDetector::new(Chord::parse(chord).unwrap());
        events.iter().enumerate().filter(|(t, &(k, p))| d.on_event(k, p, *t as u64 * 10).fire).count()
    }

    #[test]
    fn parse_and_label() {
        assert_eq!(Chord::parse("AltGr+Shift").unwrap().to_label(), "AltGr+Shift");
        assert_eq!(Chord::parse("shift + altgr").unwrap().to_label(), "AltGr+Shift");
        assert_eq!(Chord::parse("ctrl+alt+space").unwrap().to_label(), "Ctrl+Alt+Space");
        assert_eq!(Chord::parse("Super+Shift+l").unwrap().to_label(), "Shift+Super+L");
        assert_eq!(Chord::parse("F9").unwrap().to_label(), "F9");
        assert!(Chord::parse("Shift").is_none());
        assert!(Chord::parse("A").is_none());
        assert!(Chord::parse("Ctrl+A+B").is_none());
        assert!(Chord::parse("Ctrl+Truc").is_none());
        assert!(Chord::parse("").is_none());
    }

    #[test]
    fn portal_trigger() {
        assert_eq!(Chord::parse("Ctrl+Alt+Space").unwrap().to_portal_trigger().unwrap(), "CTRL+ALT+space");
        assert_eq!(Chord::parse("Super+Shift+L").unwrap().to_portal_trigger().unwrap(), "SHIFT+LOGO+l");
        assert!(Chord::parse("AltGr+Shift").unwrap().to_portal_trigger().is_none());
    }

    #[test]
    fn altgr_shift_fires_on_release() {
        assert_eq!(run("AltGr+Shift", &[(AltGr, true), (Shift, true), (Shift, false), (AltGr, false)]), 1);
        assert_eq!(run("AltGr+Shift", &[(Shift, true), (AltGr, true), (Shift, false), (AltGr, false)]), 1);
    }

    #[test]
    fn fires_only_after_everything_is_released() {
        let mut d = ChordDetector::new(Chord::parse("AltGr+Shift").unwrap());
        assert!(!d.on_event(AltGr, true, 0).fire);
        assert!(!d.on_event(Shift, true, 10).fire);
        assert!(!d.on_event(Shift, false, 20).fire);
        assert!(d.on_event(AltGr, false, 30).fire);
    }

    #[test]
    fn altgr_characters_never_fire() {
        // AltGr+0 → @, AltGr+3 → #, AltGr+E → €
        for k in [Char('0'), Char('3'), Char('E')] {
            assert_eq!(run("AltGr+Shift", &[(AltGr, true), (k, true), (k, false), (AltGr, false)]), 0);
        }
        // Même avec Shift dans la séquence.
        assert_eq!(
            run(
                "AltGr+Shift",
                &[(AltGr, true), (Shift, true), (Char('E'), true), (Char('E'), false), (Shift, false), (AltGr, false)]
            ),
            0
        );
    }

    #[test]
    fn never_swallows_with_modifier_only_chord() {
        let mut d = ChordDetector::new(Chord::parse("AltGr+Shift").unwrap());
        for (t, (k, p)) in
            [(AltGr, true), (Char('0'), true), (Char('0'), false), (Shift, true), (Shift, false), (AltGr, false)]
                .into_iter()
                .enumerate()
        {
            assert!(!d.on_event(k, p, t as u64).swallow);
        }
    }

    #[test]
    fn extra_modifier_cancels() {
        assert_eq!(
            run(
                "AltGr+Shift",
                &[(Ctrl, true), (AltGr, true), (Shift, true), (Shift, false), (AltGr, false), (Ctrl, false)]
            ),
            0
        );
        // Un seul des deux modificateurs : rien.
        assert_eq!(run("AltGr+Shift", &[(Shift, true), (Shift, false)]), 0);
        assert_eq!(run("AltGr+Shift", &[(AltGr, true), (AltGr, false)]), 0);
    }

    #[test]
    fn shift_typing_does_not_fire() {
        assert_eq!(run("AltGr+Shift", &[(Shift, true), (Char('A'), true), (Char('A'), false), (Shift, false)]), 0);
    }

    #[test]
    fn auto_repeat_is_ignored() {
        assert_eq!(
            run(
                "AltGr+Shift",
                &[
                    (AltGr, true),
                    (AltGr, true),
                    (AltGr, true),
                    (Shift, true),
                    (Shift, true),
                    (Shift, false),
                    (AltGr, false)
                ]
            ),
            1
        );
    }

    #[test]
    fn works_again_after_cancelled_sequence() {
        assert_eq!(
            run(
                "AltGr+Shift",
                &[
                    (AltGr, true),
                    (Char('0'), true),
                    (Char('0'), false),
                    (AltGr, false),
                    (AltGr, true),
                    (Shift, true),
                    (Shift, false),
                    (AltGr, false),
                ]
            ),
            1
        );
    }

    #[test]
    fn stale_state_is_reset() {
        let mut d = ChordDetector::new(Chord::parse("AltGr+Shift").unwrap());
        // Un appui de Ctrl dont le relâchement a été perdu (écran de verrouillage…).
        d.on_event(Ctrl, true, 0);
        d.on_event(AltGr, true, 10_000);
        d.on_event(Shift, true, 10_010);
        d.on_event(Shift, false, 10_020);
        assert!(d.on_event(AltGr, false, 10_030).fire);
    }

    #[test]
    fn key_chord_fires_on_press_and_swallows_only_its_key() {
        let mut d = ChordDetector::new(Chord::parse("Ctrl+Alt+Space").unwrap());
        assert_eq!(d.on_event(Ctrl, true, 0), Action::default());
        assert_eq!(d.on_event(Alt, true, 1), Action::default());
        assert_eq!(d.on_event(Space, true, 2), Action { fire: true, swallow: true });
        assert_eq!(d.on_event(Space, true, 3), Action { fire: false, swallow: true });
        assert_eq!(d.on_event(Space, false, 4), Action { fire: false, swallow: true });
        assert_eq!(d.on_event(Alt, false, 5), Action::default());
        assert_eq!(d.on_event(Ctrl, false, 6), Action::default());
        // Espace sans les modificateurs : jamais intercepté.
        assert_eq!(d.on_event(Space, true, 7), Action::default());
        assert_eq!(d.on_event(Space, false, 8), Action::default());
        // Modificateurs en trop : pas de déclenchement.
        d.on_event(Ctrl, true, 9);
        d.on_event(Alt, true, 10);
        d.on_event(Shift, true, 11);
        assert_eq!(d.on_event(Space, true, 12), Action::default());
    }
}
