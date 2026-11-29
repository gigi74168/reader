//! Tests d'intégration de la synthèse vocale (modèle requis).
//! Le modèle est téléchargé par `scripts/fetch-voices.sh` (ou `.ps1`) dans `voices/`.
//! Sans modèle, les tests sont ignorés, sauf si READER_REQUIRE_MODEL=1 (cas de la CI).

use std::time::Instant;

use reader::controller::voice_for;
use reader::settings::{LanguageSetting, Settings};
use reader::speaker::Speaker;
use reader::text::split_for_speech;
use reader::tts::{find_model_dir, write_wav, Engine};

fn model() -> Option<std::path::PathBuf> {
    let dir = find_model_dir();
    if dir.is_none() && std::env::var_os("READER_REQUIRE_MODEL").is_some() {
        panic!("modèle vocal introuvable alors que READER_REQUIRE_MODEL est défini");
    }
    dir
}

#[test]
fn french_synthesis_produces_real_audio() {
    let Some(dir) = model() else { return eprintln!("modèle absent : test ignoré") };
    let engine = Engine::load(&dir).unwrap();
    assert_eq!(engine.num_speakers(), 10);

    let settings = Settings::default();
    let text = "Bonjour, ceci est un test.";
    let audio = engine.synth(text, voice_for(&settings, text)).unwrap();
    assert!(audio.sample_rate >= 16_000);
    // Durée plausible pour une phrase courte : entre 0,8 et 6 secondes.
    let secs = audio.duration_secs();
    assert!((0.8..6.0).contains(&secs), "durée inattendue : {secs} s");
    // Pas du silence : l'énergie moyenne doit être nettement non nulle.
    let rms = (audio.samples.iter().map(|s| s * s).sum::<f32>() / audio.samples.len() as f32).sqrt();
    assert!(rms > 0.01, "audio quasi silencieux (rms = {rms})");

    let out = tempfile::tempdir().unwrap();
    let wav = out.path().join("test.wav");
    write_wav(&wav, &audio).unwrap();
    assert!(std::fs::metadata(&wav).unwrap().len() > 10_000);
}

#[test]
fn every_voice_and_english_work() {
    let Some(dir) = model() else { return };
    let speaker = Speaker::new(Some(dir));
    let mut settings = Settings { language: LanguageSetting::En, ..Default::default() };
    for v in 0..10 {
        settings.voice = v;
        let text = "Hello world.";
        let audio = speaker.synth_all(&split_for_speech(text), voice_for(&settings, text)).unwrap();
        assert!(audio.duration_secs() > 0.3, "voix {v} : audio trop court");
    }
}

#[test]
fn speed_setting_changes_duration() {
    let Some(dir) = model() else { return };
    let speaker = Speaker::new(Some(dir));
    let text = "Une phrase assez longue pour mesurer correctement la vitesse de lecture.";
    let chunks = split_for_speech(text);
    let slow = Settings { speed: 0.75, ..Default::default() };
    let fast = Settings { speed: 1.5, ..Default::default() };
    let a = speaker.synth_all(&chunks, voice_for(&slow, text)).unwrap();
    let b = speaker.synth_all(&chunks, voice_for(&fast, text)).unwrap();
    assert!(a.duration_secs() > b.duration_secs() * 1.3, "{} vs {}", a.duration_secs(), b.duration_secs());
}

#[test]
fn first_chunk_latency_is_reported() {
    let Some(dir) = model() else { return };
    let speaker = Speaker::new(Some(dir));
    let settings = Settings::default();
    let chunks = split_for_speech("Voici une première phrase. Et voici la suite du texte, plus longue.");
    speaker.synth_all(&[], voice_for(&settings, "")).unwrap(); // chargement
    let t = Instant::now();
    speaker.synth_all(&chunks[..1], voice_for(&settings, &chunks[0])).unwrap();
    // Information pour la CI (les machines partagées sont lentes : pas d'assertion stricte).
    println!("latence du premier morceau : {:?}", t.elapsed());
}
