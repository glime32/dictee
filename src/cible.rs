//! « Violet, relance le test » : la couleur dite au début choisit la fenêtre Claude.

/// Ce que la dictée écrit à la place d'une couleur. Une fenêtre ouverte de ce nom passe toujours avant.
const ENTENDU: &[(&str, &str)] = &[
    ("verre", "vert"), ("verts", "vert"), ("vers", "vert"), ("verte", "vert"),
    ("rosee", "rose"), ("roses", "rose"), ("bleue", "bleu"), ("bleus", "bleu"),
    ("blanche", "blanc"), ("blancs", "blanc"), ("oranges", "orange"), ("violette", "violet"), ("violets", "violet"),
    ("peches", "peche"), ("pecher", "peche"), ("rouges", "rouge"), ("jaunes", "jaune"),
    ("sien", "cyan"), ("sian", "cyan"), ("cian", "cyan"), ("cyanne", "cyan"), ("ciel", "ciel"), ("corails", "corail"), ("coraille", "corail"),
    ("lim", "lime"), ("limes", "lime"), ("mente", "menthe"), ("mante", "menthe"), ("menthes", "menthe"),
    ("fixia", "fuchsia"), ("fuschia", "fuchsia"), ("fushia", "fuchsia"), ("fucsia", "fuchsia"),
    ("marrons", "marron"), ("turquoises", "turquoise"), ("lavandes", "lavande"), ("emeraudes", "emeraude"),
];
const NOMBRES: [&str; 20] = [
    "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize",
    "quatorze", "quinze", "seize", "dixsept", "dixhuit", "dixneuf", "vingt",
];
const AVANT: [&str; 9] = ["a", "pour", "la", "le", "fenetre", "dis", "envoie", "au", "claude"];

fn net(mot: &str) -> String {
    mot.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => Some('e'),
            'à' | 'â' => Some('a'),
            'î' | 'ï' => Some('i'),
            'û' | 'ù' | 'ü' => Some('u'),
            'ô' => Some('o'),
            'ç' => Some('c'),
            c if c.is_ascii_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// « 7 », « sept », « vingt-trois », « trente et un » : le nombre, et combien de mots il prend.
fn nombre(mots: &[&str]) -> Option<(usize, usize)> {
    let simple = |m: &str| m.parse().ok().or_else(|| NOMBRES.iter().position(|n| *n == m).map(|n| n + 1));
    let mot = |i: usize| mots.get(i).map(|m| net(m)).unwrap_or_default();
    // une virgule ferme le nombre : « contour vingt, trois fichiers manquent »
    let colle = |i: usize| mots.get(i).is_some_and(|m| m.ends_with(char::is_alphanumeric));
    let premier = mot(0);
    for (dizaine, n) in [("vingt", 20), ("trente", 30), ("quarante", 40)] {
        let Some(reste) = premier.strip_prefix(dizaine) else { continue };
        if !reste.is_empty() {
            return simple(reste.strip_prefix("et").unwrap_or(reste)).filter(|u| *u < 10).map(|u| (n + u, 1));
        }
        let et = (colle(0) && mot(1) == "et") as usize;
        let unite = simple(&mot(1 + et)).filter(|u| *u < 10 && colle(0) && (et == 0 || *u == 1));
        return Some(unite.map_or((n, 1), |u| (n + u, 2 + et)));
    }
    if premier == "dix" && colle(0) {
        if let Some(u) = simple(&mot(1)).filter(|u| (7..10).contains(u)) {
            return Some((10 + u, 2));
        }
    }
    simple(&premier).map(|n| (n, 1))
}

/// Rend la fenêtre et le texte à y coller, ou rien s'il n'y a pas de couleur ouverte au début.
pub fn trouver(phrase: &str, ouvertes: &[String]) -> Option<(String, String)> {
    let mots: Vec<&str> = phrase.split_whitespace().collect();
    let mut i = 0;
    while i < 4 && mots.get(i).is_some_and(|m| AVANT.contains(&net(m).as_str())) {
        i += 1;
    }
    let dit = net(mots.get(i)?);
    let ouverte = |nom: &str| ouvertes.iter().find(|o| net(o) == net(nom)).cloned();
    let (fenetre, suite) = if let Some(numero) = dit.strip_prefix("contours").or(dit.strip_prefix("contour")) {
        // « contour 7 », « contour-7 », « contour sept »
        let ((numero, pris), debut) = if numero.is_empty() { (nombre(&mots[i + 1..])?, i + 1) } else { (nombre(&[numero])?, i) };
        (ouverte(&format!("contour-{numero}"))?, debut + pris)
    } else {
        let nom = ouverte(&dit).or_else(|| {
            ENTENDU.iter().find(|(entendu, _)| *entendu == dit).and_then(|(_, couleur)| ouverte(couleur))
        })?;
        (nom, i + 1)
    };
    let reste = mots.get(suite..)?.join(" ");
    let reste = reste.trim_start_matches([',', ':', '.', ' ', '-']);
    let mut lettres = reste.chars();
    let premiere = lettres.next()?;
    Some((fenetre, premiere.to_uppercase().chain(lettres).collect()))
}

#[cfg(test)]
mod tests {
    use super::trouver;

    #[test]
    fn couleur_au_debut() {
        let ouvertes: Vec<String> = ["vert", "violet", "contour-7", "contour-12", "contour-18", "contour-20", "contour-23", "contour-31", "peche", "cyan", "lime", "menthe", "fuchsia"].map(String::from).to_vec();
        for (phrase, fenetre, texte) in [
            ("Violet, relance le test.", "violet", "Relance le test."),
            ("Verre, montre-moi le journal.", "vert", "Montre-moi le journal."),
            ("Contour 7, continue.", "contour-7", "Continue."),
            ("Contour-7 : pousse sur GitHub", "contour-7", "Pousse sur GitHub"),
            ("Contour douze, arrête.", "contour-12", "Arrête."),
            ("Contour vingt-trois, continue.", "contour-23", "Continue."),
            ("Contour vingt trois, continue.", "contour-23", "Continue."),
            ("Contour vingt, trois fichiers manquent.", "contour-20", "Trois fichiers manquent."),
            ("Contour trente et un, continue.", "contour-31", "Continue."),
            ("Contour trente-et-un, continue.", "contour-31", "Continue."),
            ("Contour dix-huit, continue.", "contour-18", "Continue."),
            ("Contour dix huit, continue.", "contour-18", "Continue."),
            ("Dis à la fenêtre pêche, où en es-tu ?", "peche", "Où en es-tu ?"),
            ("Violette. Refais l'image.", "violet", "Refais l'image."),
            ("Sian, ouvre le fichier.", "cyan", "Ouvre le fichier."),
            ("LIM, montre-moi le journal.", "lime", "Montre-moi le journal."),
            ("Mente, pousse le commit.", "menthe", "Pousse le commit."),
            ("FIXIA, où en es-tu ?", "fuchsia", "Où en es-tu ?"),
        ] {
            assert_eq!(trouver(phrase, &ouvertes), Some((fenetre.into(), texte.into())), "{phrase}");
        }
        for phrase in ["Bleu, relance.", "Relance le test violet.", "Contour 9, continue.", "Violet.", "Contour", ""] {
            assert_eq!(trouver(phrase, &ouvertes), None, "{phrase}");
        }
    }
}
