#!/bin/sh
# Pose la dictée : programme, menu, touche Meta+M et mot « dictée » dans la barre Exécuter (Meta+R).
# Aucun service, aucun démarrage automatique : rien ne tourne tant qu'il ne dicte pas.
#   sh tools/installer.sh                 pose (compile ici)
#   sh tools/installer.sh --sans-compiler pose ce qui est déjà compilé
#   sh tools/installer.sh --retirer       enlève tout, sauf le modèle de 574 Mo (--retirer --tout : lui aussi)
set -eu
cd "$(dirname "$(readlink -f "$0")")/.."
bin=$HOME/.local/bin/dictee
menu=$HOME/.local/share/applications/org.glime.dictee.desktop
modele=$HOME/.local/share/dictee/large-v3-turbo-q5_0.bin
mots=${XDG_CONFIG_HOME:-$HOME/.config}/executer/mots
kga="busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel"
META_M=268435533
id='4 org.glime.dictee.desktop _launch Dictée Dictée'

# le relais de provisoire.sh, s'il est posé
sans_relais() {
	r=$HOME/.local/share/dictee/provisoire
	[ -d "$r" ] || return 0
	rm "$r/dictee" "$r/doublure/ecran-noir"
	rmdir "$r/doublure" "$r"
}

if [ "${1:-}" = --retirer ]; then
	sans_relais
	$kga setShortcutKeys 'asa(ai)u' $id 0 6 >/dev/null || true
	$kga unregister ss org.glime.dictee.desktop _launch >/dev/null || true
	[ ! -e "$bin" ] || rm "$bin"
	[ ! -e "$menu" ] || rm "$menu"
	if [ -e "$mots" ] && grep -qx 'dictée = dictee' "$mots"; then
		grep -vx 'dictée = dictee' "$mots" > "$mots.neuf" && mv "$mots.neuf" "$mots"
	fi
	if [ "${2:-}" = --tout ] && [ -e "$modele" ]; then
		rm "$modele" && rmdir "$(dirname "$modele")"
	fi
	echo "dictée retirée"
	exit 0
fi

if [ "${1:-}" != --sans-compiler ]; then
	nice -n 19 cargo build --release
fi
# révision figée et somme publiée par Hugging Face pour ce fichier
revision=5359861c739e955e79d9a303bcbc70fb988958b1
somme=394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2
conforme() { echo "$somme  $1" | sha256sum --status -c -; }
if [ ! -s "$modele" ]; then
	mkdir -p "$(dirname "$modele")"
	curl -L --fail --limit-rate 5M -o "$modele.neuf" \
		"https://huggingface.co/ggerganov/whisper.cpp/resolve/$revision/ggml-large-v3-turbo-q5_0.bin"
	conforme "$modele.neuf" || { rm "$modele.neuf"; echo "modèle téléchargé différent de celui prévu : effacé, rien n'est posé" >&2; exit 1; }
	mv "$modele.neuf" "$modele"
elif ! conforme "$modele"; then
	echo "le modèle présent n'est pas celui prévu, rien n'est posé : $modele" >&2
	exit 1
fi
# la touche d'abord : si une autre appli l'a prise depuis, on ne la lui enlève pas
pris=$($kga globalShortcutsByKey '(ai)(i)' 4 $META_M 0 0 0 0)
case $pris in
*' 0' | *org.glime.dictee*) ;;
*) echo "Meta+M est déjà pris : $pris" >&2; exit 1 ;;
esac
mkdir -p "$(dirname "$bin")" "$(dirname "$menu")"
install -m 755 target/release/dictee "$bin.neuf"
mv "$bin.neuf" "$bin"
sans_relais
cat > "$menu" <<FIN
[Desktop Entry]
Type=Application
Name=Dictée
GenericName=Parler à une fenêtre Claude
Comment=« Violet, relance le test » : le texte se colle dans la fenêtre violette, sans Entrée
Exec=$bin
Icon=audio-input-microphone
Categories=Utility;
Keywords=dictée;dicter;voix;micro;parler;
StartupNotify=false
X-KDE-Shortcuts=Meta+M
FIN
$kga doRegister as $id >/dev/null
$kga setShortcutKeys 'asa(ai)u' $id 1 1 $META_M 6 >/dev/null
if [ -e "$mots" ] && ! grep -qx 'dictée = dictee' "$mots"; then
	[ -z "$(tail -c 1 "$mots")" ] || echo >> "$mots"
	echo 'dictée = dictee' >> "$mots"
fi
echo "posé : Meta+M, ou « dictée » dans Meta+R"
