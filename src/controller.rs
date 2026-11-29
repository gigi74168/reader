//! Logique « appui sur le raccourci » : lire la sélection, ou arrêter la lecture en cours.
//! Indépendante de la plateforme grâce à deux traits, ce qui la rend testable.

use anyhow::Result;

use crate::settings::{LanguageSetting, Settings};
use crate::text::{self, Lang};
use crate::tts::Voice;

/// Récupère le texte sélectionné dans l'application active.
pub trait SelectionSource {
    /// `Ok(None)` ou une chaîne vide si rien n'est sélectionné.
    fn selected_text(&mut self) -> Result<Option<String>>;
}

/// Sortie vocale.
pub trait SpeechOutput {
    fn speak(&mut self, chunks: Vec<String>, voice: Voice, volume: f32);
    fn stop(&mut self);
    fn is_speaking(&self) -> bool;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Lecture lancée avec ce nombre de morceaux.
    Started(usize),
    Stopped,
    /// Rien de sélectionné (ou erreur de récupération) : on ne fait rien.
    Nothing,
}

pub struct Controller<S, O> {
    pub selection: S,
    pub output: O,
}

impl<S: SelectionSource, O: SpeechOutput> Controller<S, O> {
    pub fn new(selection: S, output: O) -> Self {
        Controller { selection, output }
    }

    /// Appelé à chaque déclenchement du raccourci.
    pub fn toggle(&mut self, settings: &Settings) -> Outcome {
        if self.output.is_speaking() {
            self.output.stop();
            return Outcome::Stopped;
        }
        let text = match self.selection.selected_text() {
            Ok(Some(t)) => t,
            Ok(None) => return Outcome::Nothing,
            Err(e) => {
                log::warn!("Sélection illisible : {e:#}");
                return Outcome::Nothing;
            }
        };
        self.speak_text(&text, settings)
    }

    /// Lit un texte donné (utilisé aussi par « Tester la voix »).
    pub fn speak_text(&mut self, text: &str, settings: &Settings) -> Outcome {
        let chunks = text::split_for_speech(text);
        if chunks.is_empty() {
            return Outcome::Nothing;
        }
        let n = chunks.len();
        let voice = voice_for(settings, text);
        self.output.speak(chunks, voice, settings.volume);
        Outcome::Started(n)
    }
}

/// Paramètres de voix pour ce texte (langue détectée si réglage « auto »).
pub fn voice_for(settings: &Settings, text: &str) -> Voice {
    let lang = match settings.language {
        LanguageSetting::Fr => Lang::Fr,
        LanguageSetting::En => Lang::En,
        LanguageSetting::Auto => text::detect_lang(text),
    };
    Voice { speaker: settings.voice, speed: settings.speed, lang, steps: settings.quality_steps }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;

    struct FakeSelection(Result<Option<String>, String>);
    impl SelectionSource for FakeSelection {
        fn selected_text(&mut self) -> Result<Option<String>> {
            self.0.clone().map_err(|e| anyhow!(e))
        }
    }

    #[derive(Default)]
    struct FakeOutput {
        speaking: bool,
        spoken: Vec<(Vec<String>, Lang)>,
        stops: usize,
    }
    impl SpeechOutput for FakeOutput {
        fn speak(&mut self, chunks: Vec<String>, voice: Voice, _volume: f32) {
            self.speaking = true;
            self.spoken.push((chunks, voice.lang));
        }
        fn stop(&mut self) {
            self.speaking = false;
            self.stops += 1;
        }
        fn is_speaking(&self) -> bool {
            self.speaking
        }
    }

    fn ctrl(sel: Result<Option<String>, String>) -> Controller<FakeSelection, FakeOutput> {
        Controller::new(FakeSelection(sel), FakeOutput::default())
    }

    #[test]
    fn empty_selection_does_nothing() {
        let s = Settings::default();
        for sel in [Ok(None), Ok(Some(String::new())), Ok(Some("  \n ".into())), Err("presse-papier occupé".into())] {
            let mut c = ctrl(sel);
            assert_eq!(c.toggle(&s), Outcome::Nothing);
            assert!(c.output.spoken.is_empty());
            assert_eq!(c.output.stops, 0);
        }
    }

    #[test]
    fn speaks_then_stops_on_second_press() {
        let s = Settings::default();
        let mut c = ctrl(Ok(Some("Bonjour. Comment allez-vous ?".into())));
        assert_eq!(c.toggle(&s), Outcome::Started(2));
        assert_eq!(c.output.spoken[0].1, Lang::Fr);
        assert_eq!(c.toggle(&s), Outcome::Stopped);
        assert_eq!(c.output.stops, 1);
        assert_eq!(c.output.spoken.len(), 1);
    }

    #[test]
    fn language_setting_is_respected() {
        let mut s = Settings::default();
        let mut c = ctrl(Ok(Some("The weather is nice and the sun is shining.".into())));
        c.toggle(&s);
        assert_eq!(c.output.spoken[0].1, Lang::En);
        c.output.speaking = false;
        s.language = LanguageSetting::Fr;
        c.toggle(&s);
        assert_eq!(c.output.spoken[1].1, Lang::Fr);
    }
}
