//! Préparation du texte avant la synthèse : nettoyage, découpe en morceaux
//! courts (pour commencer à parler vite) et détection FR / EN.

/// Langue de lecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Fr,
    En,
}

impl Lang {
    /// Code attendu par le modèle Supertonic.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }
}

/// Taille maximale du tout premier morceau : plus il est court, plus la voix démarre tôt.
pub const FIRST_CHUNK_MAX: usize = 120;
/// Taille maximale des morceaux suivants.
pub const CHUNK_MAX: usize = 260;

/// Abréviations après lesquelles un point ne termine pas la phrase (en minuscules, sans le point).
const ABBREVIATIONS: &[&str] = &[
    // français
    "m", "mm", "mme", "mmes", "mlle", "mlles", "dr", "pr", "me", "st", "ste", "etc", "ex", "cf", "p", "pp", "vol",
    "chap", "fig", "env", "av", "apr", "j.-c", "n°", "no", "tél", "éd", // anglais
    "mr", "mrs", "ms", "prof", "sr", "jr", "vs", "e.g", "i.e", "approx", "dept", "inc", "ltd",
];

/// Nettoie le texte sélectionné :
/// - recolle les mots coupés en fin de ligne (« exem-\nple » → « exemple ») ;
/// - supprime les caractères invisibles (trait d'union conditionnel, espaces de largeur nulle) ;
/// - transforme les retours à la ligne simples en espaces (texte copié depuis un PDF) ;
/// - garde les sauts de paragraphe (ligne vide) comme fin de phrase.
pub fn clean(input: &str) -> String {
    let text = input.replace("\r\n", "\n").replace('\r', "\n").replace(['\u{00AD}', '\u{200B}', '\u{FEFF}'], "");

    let mut out = String::with_capacity(text.len());
    for (i, paragraph) in text.split("\n\n").enumerate() {
        let mut para = String::new();
        let lines: Vec<&str> = paragraph.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        for (j, line) in lines.iter().enumerate() {
            if j > 0 {
                // Mot coupé par un tiret en fin de ligne précédente : on recolle.
                let prev_hyphen = para.ends_with('-')
                    && para.chars().rev().nth(1).is_some_and(char::is_alphabetic)
                    && line.chars().next().is_some_and(char::is_lowercase);
                if prev_hyphen {
                    para.pop();
                } else {
                    para.push(' ');
                }
            }
            para.push_str(line);
        }
        let para = collapse_spaces(&para);
        if para.is_empty() {
            continue;
        }
        if i > 0 && !out.is_empty() {
            // Un paragraphe sans ponctuation finale (un titre…) devient une phrase à part.
            if !out.ends_with(['.', '!', '?', '…', ':', ';']) {
                out.push('.');
            }
            out.push(' ');
        }
        out.push_str(&para);
    }
    out
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Découpe le texte (déjà nettoyé ou non) en morceaux prêts à être synthétisés.
/// Le premier morceau est volontairement plus court pour réduire la latence.
pub fn split_for_speech(input: &str) -> Vec<String> {
    let text = clean(input);
    let mut chunks = Vec::new();
    for sentence in split_sentences(&text) {
        let max = if chunks.is_empty() { FIRST_CHUNK_MAX } else { CHUNK_MAX };
        split_long(&sentence, max, &mut chunks);
    }
    chunks
}

/// Découpe en phrases sur `.`, `!`, `?`, `…`, en évitant les abréviations,
/// les initiales (« J. Dupont ») et les nombres décimaux (« 3.14 »).
pub fn split_sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut sentences = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, '.' | '!' | '?' | '…') {
            // Absorbe la ponctuation répétée et les guillemets/parenthèses fermants : « ?! », « ...) ».
            let mut end = i + 1;
            loop {
                while end < chars.len()
                    && matches!(chars[end], '.' | '!' | '?' | '…' | '»' | '"' | '”' | ')' | ']' | '\'')
                {
                    end += 1;
                }
                // Typographie française : espace (souvent insécable) avant le guillemet fermant.
                if end + 1 < chars.len() && chars[end].is_whitespace() && chars[end + 1] == '»' {
                    end += 2;
                } else {
                    break;
                }
            }
            let at_boundary = end >= chars.len() || chars[end].is_whitespace();
            if at_boundary && !(c == '.' && end == i + 1 && is_abbreviation(&chars[start..i])) {
                push_trimmed(&mut sentences, &chars[start..end]);
                start = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    push_trimmed(&mut sentences, &chars[start..]);
    sentences
}

/// Vrai si le mot qui précède le point est une abréviation connue ou une initiale.
fn is_abbreviation(before: &[char]) -> bool {
    let word: String = before
        .iter()
        .rev()
        .take_while(|c| !c.is_whitespace() && !matches!(c, '(' | '«' | '"' | '“'))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if word.is_empty() {
        return false;
    }
    // Initiale isolée en majuscule : « J. », « A. »
    let mut it = word.chars();
    if let (Some(first), None) = (it.next(), it.next()) {
        if first.is_uppercase() {
            return true;
        }
    }
    let lower = word.to_lowercase();
    ABBREVIATIONS.contains(&lower.as_str())
}

fn push_trimmed(out: &mut Vec<String>, chars: &[char]) {
    let s: String = chars.iter().collect();
    let s = s.trim();
    // On ignore les « phrases » sans aucune lettre ni chiffre (« ... », « - »).
    if s.chars().any(char::is_alphanumeric) {
        out.push(s.to_string());
    }
}

/// Coupe une phrase trop longue : d'abord sur la ponctuation faible (, ; :),
/// sinon sur le dernier espace avant la limite.
fn split_long(sentence: &str, max: usize, out: &mut Vec<String>) {
    let mut rest = sentence.trim();
    let mut max = max;
    while rest.chars().count() > max {
        // Indice en octets du max-ième caractère.
        let limit = rest.char_indices().nth(max).map_or(rest.len(), |(b, _)| b);
        let head = &rest[..limit];
        let cut = head
            .rfind([',', ';', ':'])
            .filter(|&p| p > limit / 3)
            .map(|p| p + 1)
            .or_else(|| head.rfind(' '))
            .unwrap_or(limit);
        let (a, b) = rest.split_at(cut);
        if !a.trim().is_empty() {
            out.push(a.trim().to_string());
        }
        rest = b.trim();
        max = CHUNK_MAX;
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
}

/// Devine la langue d'un texte (français par défaut en cas de doute).
pub fn detect_lang(text: &str) -> Lang {
    const FR: &[&str] = &[
        "le", "la", "les", "des", "une", "est", "et", "du", "que", "qui", "pour", "dans", "pas", "avec", "ce", "sur",
        "au", "aux", "sont", "nous", "vous", "il", "elle", "je", "mais", "ou", "un", "de", "en", "ne", "se", "son",
        "sa", "ses", "cette", "été", "être",
    ];
    const EN: &[&str] = &[
        "the", "and", "is", "are", "of", "to", "in", "that", "it", "with", "for", "you", "this", "was", "on", "be",
        "have", "not", "they", "we", "but", "or", "an", "by", "from", "at", "what", "which", "would", "there", "their",
        "can", "will", "has", "been", "i",
    ];
    let mut fr = 0i32;
    let mut en = 0i32;
    for word in text.split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| !w.is_empty()).take(400) {
        let w = word.to_lowercase();
        if w.contains(['é', 'è', 'ê', 'à', 'ç', 'ù', 'â', 'î', 'ô', 'û', 'œ', 'ë', 'ï']) {
            fr += 2;
        }
        if w.starts_with("l'") || w.starts_with("d'") || w.starts_with("qu'") || w.starts_with("c'") {
            fr += 1;
        }
        if FR.contains(&w.as_str()) {
            fr += 1;
        }
        if EN.contains(&w.as_str()) {
            en += 1;
        }
        if w.ends_with("'s") || w.ends_with("n't") {
            en += 1;
        }
    }
    if en > fr {
        Lang::En
    } else {
        Lang::Fr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_blank_give_nothing() {
        assert!(split_for_speech("").is_empty());
        assert!(split_for_speech("   \n\t  \r\n ").is_empty());
        assert!(split_for_speech("... - …").is_empty());
    }

    #[test]
    fn splits_simple_sentences() {
        let s = split_sentences("Bonjour. Comment ça va ? Très bien !");
        assert_eq!(s, vec!["Bonjour.", "Comment ça va ?", "Très bien !"]);
    }

    #[test]
    fn keeps_abbreviations_initials_and_numbers() {
        let s = split_sentences("M. Dupont est arrivé, etc. ensuite. J. K. Rowling a écrit 3.14 pages. Fin.");
        assert_eq!(s, vec!["M. Dupont est arrivé, etc. ensuite.", "J. K. Rowling a écrit 3.14 pages.", "Fin."]);
        let s = split_sentences("Mr. Smith met Dr. Who, e.g. yesterday. Then left.");
        assert_eq!(s, vec!["Mr. Smith met Dr. Who, e.g. yesterday.", "Then left."]);
    }

    #[test]
    fn handles_repeated_punctuation_and_quotes() {
        let s = split_sentences("Quoi ?! Il a dit « non. » Puis... il est parti.");
        assert_eq!(s, vec!["Quoi ?!", "Il a dit « non. »", "Puis...", "il est parti."]);
    }

    #[test]
    fn clean_joins_pdf_lines_and_hyphens() {
        assert_eq!(clean("Une ligne coupée\nen deux et un exem-\nple."), "Une ligne coupée en deux et un exemple.");
        assert_eq!(clean("Titre\n\nPremier paragraphe."), "Titre. Premier paragraphe.");
        assert_eq!(clean("a\u{00AD}b  c\r\nd"), "ab c d");
        // Un vrai tiret entre deux mots est conservé.
        assert_eq!(clean("porte-\nMonnaie"), "porte- Monnaie");
    }

    #[test]
    fn long_sentences_are_cut() {
        let long = "mot ".repeat(200);
        let chunks = split_for_speech(&long);
        assert!(chunks.len() > 2);
        assert!(chunks[0].chars().count() <= FIRST_CHUNK_MAX);
        assert!(chunks.iter().all(|c| c.chars().count() <= CHUNK_MAX));
        // Aucun mot perdu.
        let words: usize = chunks.iter().map(|c| c.split_whitespace().count()).sum();
        assert_eq!(words, 200);
    }

    #[test]
    fn long_sentence_prefers_commas() {
        let text = format!("{}, {}.", "a".repeat(60), "b ".repeat(60));
        let chunks = split_for_speech(&text);
        assert_eq!(chunks[0], format!("{},", "a".repeat(60)));
    }

    #[test]
    fn multibyte_text_is_safe() {
        let text = "é".repeat(500);
        let chunks = split_for_speech(&text);
        assert_eq!(chunks.iter().map(|c| c.chars().count()).sum::<usize>(), 500);
    }

    #[test]
    fn detects_language() {
        assert_eq!(detect_lang("Le chat est sur la table et il dort."), Lang::Fr);
        assert_eq!(detect_lang("The cat is on the table and it is sleeping."), Lang::En);
        assert_eq!(detect_lang("Où êtes-vous ?"), Lang::Fr);
        assert_eq!(detect_lang("12345"), Lang::Fr);
        assert_eq!(detect_lang("I don't know what you're talking about."), Lang::En);
    }
}
