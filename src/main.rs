//! dictee : je parle, le texte se colle dans la fenêtre Claude dont j'ai dit la couleur, sans Entrée.
//! Sans couleur, le texte va dans le presse-papiers. Tout se passe sur ce PC, et rien ne reste ouvert après.
//!   dictee                         écoute, s'arrête seul après 1,6 s de silence (relancé : arrêt tout de suite)
//!   dictee --fichier SON.wav       lit un fichier au lieu du micro et dit ce qu'il ferait, sans rien coller
//!   dictee --micro                 dit quel micro serait pris
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Instant;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

mod cible;
mod ecoute;
mod journal;

use ecoute::{Ecoute, Etat, HZ, PAUSE, TRAME};

/// Donne à Whisper le ton et l'orthographe des mots qui reviennent.
const EXEMPLE: &str = "Violet, relance le test. Contour 7, fais un commit et pousse sur GitHub. Cyan, où en es-tu ?";

fn sortie(programme: &str, args: &[&str]) -> String {
    Command::new(programme)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Une notification muette, toujours la même, qui ne reste pas dans l'historique.
struct Mot(String);

impl Mot {
    fn dire(&mut self, titre: &str, texte: &str, ms: u32) {
        let mut c = Command::new("notify-send");
        c.args(["-a", "Dictée", "-i", "audio-input-microphone", "-e", "-p"]);
        c.args(["-h", "boolean:suppress-sound:true", "-t", &ms.to_string()]);
        if !self.0.is_empty() {
            c.args(["-r", &self.0]);
        }
        // Plasma lit le texte comme du HTML
        let texte = texte.replace('&', "&amp;").replace('<', "&lt;");
        if let Ok(o) = c.args(["--", titre, &texte]).stderr(Stdio::null()).output() {
            self.0 = String::from_utf8_lossy(&o.stdout).trim().to_string();
        }
    }
}

/// Le micro par défaut, sauf celui d'un casque Bluetooth : l'ouvrir casserait le son qu'il écoute.
fn micro() -> Option<String> {
    let bon = |nom: &str| !nom.is_empty() && !nom.starts_with("bluez") && !nom.ends_with(".monitor");
    let defaut = sortie("pactl", &["get-default-source"]).trim().to_string();
    if bon(&defaut) {
        return Some(defaut);
    }
    sortie("pactl", &["list", "short", "sources"])
        .lines()
        .filter_map(|l| l.split('\t').nth(1))
        .find(|nom| bon(nom))
        .map(str::to_string)
}

fn charger() -> Result<WhisperState, String> {
    let modele = env::var_os("DICTEE_MODELE").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share/dictee/large-v3-turbo-q5_0.bin")
    });
    let mut reglages = WhisperContextParameters::default();
    reglages.use_gpu(true).flash_attn(true);
    let contexte = WhisperContext::new_with_params(&modele, reglages).map_err(|e| format!("modèle {} : {e}", modele.display()))?;
    contexte.create_state().map_err(|e| e.to_string())
}

fn ecrire(etat: &mut WhisperState, son: &[f32]) -> Result<String, String> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some("fr"));
    p.set_initial_prompt(EXEMPLE);
    p.set_no_timestamps(true);
    p.set_single_segment(true);
    p.set_no_context(true);
    p.set_suppress_nst(true);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    p.set_n_threads(2);
    // pas de set_audio_ctx : lire moins que les 30 s va plus vite, mais fait répéter les phrases courtes
    etat.full(p, son).map_err(|e| e.to_string())?;
    let texte: String = etat.as_iter().filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned())).collect();
    Ok(texte.trim().to_string())
}

/// Écrit à part, pendant qu'il parle encore : le modèle se charge, puis lit le dernier son reçu.
/// Chaque texte revient avec la longueur du son lu ; une panne revient avec 0.
struct Plume {
    a_lire: Option<Sender<Vec<f32>>>,
    textes: Receiver<(usize, Result<String, String>)>,
    fil: Option<JoinHandle<()>>,
}

impl Drop for Plume {
    /// Sortir pendant que la carte graphique calcule fait planter Vulkan : la plume finit et range d'abord.
    fn drop(&mut self) {
        self.a_lire = None;
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

fn plume() -> Plume {
    let (a_lire, sons) = channel::<Vec<f32>>();
    let (rendre, textes) = channel();
    let fil = thread::spawn(move || {
        let mut etat = match charger() {
            Ok(etat) => etat,
            Err(e) => {
                let _ = rendre.send((0, Err(e)));
                return;
            }
        };
        // un passage à vide : le premier prépare la carte graphique, autant que ce soit avant sa phrase
        let _ = ecrire(&mut etat, &[0.0; HZ]);
        while let Ok(mut son) = sons.recv() {
            while let Ok(plus_long) = sons.try_recv() {
                son = plus_long;
            }
            if rendre.send((son.len(), ecrire(&mut etat, &son))).is_err() {
                return;
            }
        }
    });
    Plume { a_lire: Some(a_lire), textes, fil: Some(fil) }
}

fn fenetres() -> Vec<String> {
    sortie("ecran-noir", &["--fenetres"])
        .lines()
        .filter_map(|l| {
            let mut mots = l.split_whitespace();
            let nom = mots.next()?;
            (mots.next() == Some("pid")).then(|| nom.to_string())
        })
        .collect()
}

fn passer(programme: &str, args: &[&str], texte: &str) -> Result<(), String> {
    // wl-copy laisse un fils tenir le presse-papiers : ses sorties ne se ferment pas, on ne les attend pas
    let sorties = || if programme == "wl-copy" { Stdio::null() } else { Stdio::piped() };
    let mut p = Command::new(programme)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(sorties())
        .stderr(sorties())
        .spawn()
        .map_err(|e| format!("{programme} : {e}"))?;
    if let Some(mut entree) = p.stdin.take() {
        let _ = entree.write_all(texte.as_bytes());
    }
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    if o.status.success() {
        return Ok(());
    }
    if o.status.code() == Some(124) {
        return Err("sa case a déjà du texte".into());
    }
    let dit = [o.stderr, o.stdout].concat();
    Err(String::from_utf8_lossy(&dit).lines().next().unwrap_or("refusé").to_string())
}

/// Un fichier WAV 16 bits, 16 kHz, une voie : le format de pw-record.
fn lire_wav(chemin: &str) -> Result<Vec<f32>, String> {
    let o = fs::read(chemin).map_err(|e| format!("{chemin} : {e}"))?;
    let u16le = |i: usize| u16::from_le_bytes([o[i], o[i + 1]]);
    let debut = o.windows(4).position(|w| w == b"data").ok_or("pas un fichier WAV")? + 8;
    if o.len() < 44 || u16le(22) != 1 || u16le(24) as usize != HZ || u16le(34) != 16 {
        return Err("il faut du 16 bits, 16 kHz, une voie".into());
    }
    Ok(o[debut..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect())
}

struct Entendu {
    etat: Etat,
    /// Longueur du son à attendre de la plume.
    son: usize,
    secondes: f32,
    muet: bool,
}

/// Écoute le micro jusqu'au silence. Dès qu'il marque une pause, la plume commence sans attendre d'être sûre
/// que c'est la fin ; s'il reprend, elle recommence avec la suite.
fn ecouter(micro: &str, stop: &AtomicBool, plume: &Plume) -> Result<Entendu, String> {
    let lire = |son: Vec<f32>| plume.a_lire.as_ref().map(|a_lire| a_lire.send(son));
    let mut p = Command::new("pw-record")
        .args(["--target", micro, "--rate", "16000", "--channels", "1", "--format", "s16", "--raw", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("pw-record : {e}"))?;
    let mut flux = p.stdout.take().ok_or("pw-record muet")?;
    let (mut son, mut ecoute, mut octets) = (Vec::new(), Ecoute::new(), [0u8; TRAME * 2]);
    let (mut etat, mut donne, mut voix_donnee) = (Etat::Attend, 0, 0);
    while flux.read_exact(&mut octets).is_ok() {
        let trame: Vec<f32> = octets.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        son.extend_from_slice(&trame);
        etat = ecoute.trame(&trame);
        if matches!(etat, Etat::Fini | Etat::Rien) {
            break;
        }
        if etat == Etat::Parle && ecoute.silence == PAUSE {
            (donne, voix_donnee) = (son.len(), ecoute.voix);
            lire(son.clone());
        }
        if stop.load(Ordering::Relaxed) {
            // relancé avant d'avoir parlé : il renonce
            etat = if etat == Etat::Parle { Etat::Fini } else { Etat::Rien };
            break;
        }
    }
    let _ = p.kill();
    let _ = p.wait();
    let secondes = son.len() as f32 / HZ as f32;
    if etat == Etat::Fini && ecoute.voix != voix_donnee {
        donne = son.len();
        lire(son);
    }
    Ok(Entendu { etat, son: donne, secondes, muet: ecoute.muet })
}

fn essai(chemin: &str) -> Result<(), String> {
    let son = lire_wav(chemin)?;
    let t = Instant::now();
    let mut etat = charger()?;
    let charge = t.elapsed().as_millis();
    let mut texte = String::new();
    for tour in 1..=2 {
        let t = Instant::now();
        texte = ecrire(&mut etat, &son)?;
        let ms = t.elapsed().as_millis();
        eprintln!("tour {tour} : {ms} ms pour {:.1} s de voix, modèle prêt en {charge} ms", son.len() as f32 / HZ as f32);
    }
    println!("{texte}");
    match cible::trouver(&texte, &fenetres()) {
        Some((fenetre, suite)) => eprintln!("→ {fenetre} : {suite}"),
        None => eprintln!("→ presse-papiers"),
    }
    let mut e = Ecoute::new();
    let coupe = son.chunks(TRAME).position(|c| matches!(e.trame(c), Etat::Fini | Etat::Rien));
    eprintln!("fin entendue : {}", coupe.map_or("au bout du fichier".into(), |c| format!("à {:.1} s", c as f32 / 50.0)));
    Ok(())
}

fn dicter(mot: &mut Mot, stop: &AtomicBool) -> Result<(), String> {
    let nom = micro().ok_or("aucun micro (celui du casque Bluetooth n'est jamais pris)")?;
    let plume = plume();
    mot.dire("Parle…", "Commence par la couleur de la fenêtre. Un silence termine.", 40000);
    let entendu = ecouter(&nom, stop, &plume)?;
    if entendu.etat != Etat::Fini {
        mot.dire("Dictée arrêtée", if entendu.muet { "Le micro est coupé." } else { "Je n'ai rien entendu." }, 4000);
        journal::noter("rien", &[("muet", entendu.muet.into()), ("son_s", entendu.secondes.into())]);
        return Ok(());
    }
    let fini = Instant::now();
    let texte = loop {
        match plume.textes.recv().map_err(|_| "la lecture s'est arrêtée")? {
            (0, panne) => {
                panne?;
            }
            (son, texte) if son == entendu.son => break texte?,
            _ => {}
        }
    };
    let attente = fini.elapsed().as_millis() as u64;
    if texte.is_empty() {
        mot.dire("Dictée arrêtée", "Je n'ai rien compris.", 4000);
        return Ok(());
    }
    let mut vers = "presse-papiers".to_string();
    match cible::trouver(&texte, &fenetres()) {
        // ecran-noir attend 10 min qu'une case pleine se vide : ici, 4 s, puis le presse-papiers
        Some((fenetre, suite)) => match passer("timeout", &["4", "ecran-noir", "--envoyer", &fenetre, "--sans-entree"], &suite) {
            Ok(()) => {
                mot.dire(&format!("Collé dans {fenetre}"), &format!("{suite}\nRelis, puis Entrée."), 7000);
                vers = fenetre;
            }
            Err(e) => {
                passer("wl-copy", &[], &suite)?;
                mot.dire(&format!("Pas collé dans {fenetre}, copié"), &format!("{suite}\n{e}"), 9000);
                journal::alerte("refus", &[("fenetre", fenetre.into()), ("cause", e.into())]);
            }
        },
        None => {
            passer("wl-copy", &[], &texte)?;
            mot.dire("Copié, Ctrl+V pour coller", &texte, 7000);
        }
    }
    // jamais ce qu'il a dit : seulement les durées et la fenêtre
    let mots = texte.split_whitespace().count();
    journal::noter(
        "dictee",
        &[("son_s", entendu.secondes.into()), ("attente_ms", attente.into()), ("vers", vers.into()), ("mots", mots.into())],
    );
    Ok(())
}

/// Une seule dictée à la fois : un deuxième appel dit « j'ai fini » au premier.
fn depuis_le_micro() -> Result<(), String> {
    let prise = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into())).join("dictee.sock");
    if UnixStream::connect(&prise).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(&prise);
    let ecoute = UnixListener::bind(&prise).map_err(|e| format!("{} : {e}", prise.display()))?;
    let stop = Arc::new(AtomicBool::new(false));
    let appel = stop.clone();
    thread::spawn(move || {
        if ecoute.accept().is_ok() {
            appel.store(true, Ordering::Relaxed);
        }
    });
    journal::ouvrir("dictee", env!("CARGO_PKG_VERSION"));
    let mut mot = Mot(String::new());
    let rendu = dicter(&mut mot, &stop);
    let _ = fs::remove_file(&prise);
    if let Err(e) = &rendu {
        journal::erreur("panne", &[("cause", e.as_str().into())]);
        mot.dire("Dictée en panne", e, 9000);
    }
    rendu
}

fn main() -> ExitCode {
    whisper_rs::install_logging_hooks();
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let rendu = match args[..] {
        [] => depuis_le_micro(),
        ["--fichier", chemin] => essai(chemin),
        ["--micro"] => {
            println!("{}", micro().unwrap_or_else(|| "aucun".into()));
            Ok(())
        }
        _ => Err("usage : dictee [--fichier SON.wav | --micro]".into()),
    };
    match rendu {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dictee : {e}");
            ExitCode::FAILURE
        }
    }
}
