"use strict";
const T = window.__TAURI__;
const inv = (nom, args) => T.core.invoke(nom, args);
const $ = (id) => document.getElementById(id);
const surtout = (s) => Array.from(document.querySelectorAll(s));

let etat = null;
let styleChoisi = null; // Écran Styles
let outilChoisi = null;
let occupe = false;

function dire(texte, genre) {
  const b = $("bandeau");
  b.className = "bandeau" + (genre === "info" ? " info" : "");
  $("bandeau-texte").textContent = texte;
  b.hidden = !texte;
}
$("bandeau-fermer").onclick = () => dire("");

async function sur(promesse) {
  try { return await promesse; } catch (e) { dire(typeof e === "string" ? e : (e && e.message) || "Une erreur est survenue."); throw e; }
}

// ---- Navigation
function aller(nom) {
  surtout(".onglet").forEach((b) => b.classList.toggle("actif", b.dataset.ecran === nom));
  surtout(".ecran").forEach((s) => s.classList.toggle("actif", s.id === "ecran-" + nom));
  if (nom === "styles") chargerStyles();
}
surtout(".onglet").forEach((b) => (b.onclick = () => aller(b.dataset.ecran)));

// ---- Avancement
T.event.listen("progres", (e) => {
  const p = Math.round(e.payload * 100);
  $("barre-rempli").style.width = p + "%";
  $("outil-rempli").style.width = p + "%";
  $("barre").setAttribute("aria-valuenow", p);
  $("travail-pourcent").textContent = p + " %";
});

function occuper(titre, oui) {
  occupe = oui;
  $("travail").hidden = !oui || !titre;
  $("travail-titre").textContent = titre || "";
  $("barre-rempli").style.width = "0";
  $("outil-barre").hidden = !oui;
  $("outil-rempli").style.width = "0";
  majBoutons();
}
$("annuler").onclick = () => inv("annuler");

// ---- Projet
function nomSansExtension(chemin) {
  const nom = chemin.split(/[\\/]/).pop() || "video";
  return nom.replace(/\.[^.]+$/, "");
}
function dossierDe(chemin) {
  const i = Math.max(chemin.lastIndexOf("/"), chemin.lastIndexOf("\\"));
  return i < 0 ? "" : chemin.slice(0, i + 1);
}
function majBoutons() {
  const p = etat && etat.projet;
  $("faire-apercu").disabled = !p || occupe;
  $("exporter").disabled = !p || occupe;
  $("ouvrir-video").disabled = occupe;
  $("transcrire").disabled = !p || occupe;
  $("texte-zone").disabled = !p || !p.transcrit;
  $("texte-enregistrer").disabled = !p || !p.transcrit || occupe;
  $("texte-ia").disabled = !p || !p.transcrit || occupe;
  $("texte-ecrire").disabled = !p || !p.transcrit || occupe;
  $("outil-lancer").disabled = occupe;
}
function afficherProjet(p) {
  etat.projet = p;
  if (!p) { $("resume-video").textContent = "Aucune vidéo ouverte."; majBoutons(); return; }
  const d = Math.round(p.duree);
  $("resume-video").className = "resume ok";
  $("resume-video").textContent = `${p.nom} : ${Math.floor(d / 60)} min ${String(d % 60).padStart(2, "0")} s, ${p.largeur}x${p.hauteur}, ${p.a_son ? "avec son" : "sans son"}.`;
  surtout("#liste-styles .style").forEach((b) => b.classList.toggle("actif", b.dataset.id === p.style));
  surtout("#formats button").forEach((b) => b.classList.toggle("actif", b.dataset.format === p.format));
  $("titre").value = p.titre || "";
  $("appel").value = p.appel_action || "";
  $("accents").value = (p.accents || []).join(", ");
  if (!$("sortie").value || $("sortie").dataset.auto === "1") {
    const dossier = (etat.reglages.sortie || "").replace(/[\\/]?$/, "/") ;
    $("sortie").value = (etat.reglages.sortie ? dossier : dossierDe(p.chemin)) + nomSansExtension(p.chemin) + "-motivy.mp4";
    $("sortie").dataset.auto = "1";
  }
  $("texte-zone").value = p.texte || "";
  $("texte-info").textContent = p.transcrit
    ? `${p.mots} mots entendus. Corrigez le texte si besoin : les horaires sont gardés.`
    : "La voix n'est pas encore transcrite. Lancez la transcription, ou faites un aperçu.";
  $("texte-sortie").value = $("texte-sortie").value || dossierDe(p.chemin) + nomSansExtension(p.chemin) + ".srt";
  majBoutons();
}

async function ouvrir(chemin) {
  if (!chemin.trim()) return dire("Indiquez le chemin d'une vidéo.");
  dire("");
  $("resultat").hidden = true;
  occuper("Analyse de la vidéo", true);
  try {
    afficherProjet(await sur(inv("ouvrir_projet", { chemin })));
    $("chemin-video").value = chemin;
    $("lecteur").classList.remove("pret");
    $("vide-apercu").hidden = false;
  } finally { occuper("", false); }
}
$("ouvrir-video").onclick = () => ouvrir($("chemin-video").value);
$("chemin-video").addEventListener("keydown", (e) => e.key === "Enter" && ouvrir($("chemin-video").value));
$("choisir-video").onclick = async () => {
  const f = await T.dialog.open({ multiple: false, filters: [{ name: "Vidéos", extensions: ["mp4", "mov", "mkv", "avi", "webm", "m4v"] }] });
  if (f) ouvrir(f);
};
T.event.listen("tauri://drag-drop", (e) => { const p = (e.payload.paths || [])[0]; if (p) ouvrir(p); });

// ---- Styles dans l'écran Montage
function dessinerStyles() {
  const zone = $("liste-styles");
  zone.innerHTML = "";
  for (const s of etat.styles) {
    const b = document.createElement("button");
    b.className = "style"; b.dataset.id = s.id; b.setAttribute("role", "radio");
    b.innerHTML = "<strong></strong><span></span>";
    b.firstChild.textContent = s.nom; b.lastChild.textContent = s.description;
    b.onclick = async () => {
      if (!etat.projet) return dire("Ouvrez d'abord une vidéo.");
      afficherProjet(await sur(inv("choisir_style", { id: s.id })));
    };
    zone.appendChild(b);
  }
}
surtout("#formats button").forEach((b) => (b.onclick = async () => {
  if (!etat.projet) return dire("Ouvrez d'abord une vidéo.");
  afficherProjet(await sur(inv("choisir_format", { format: b.dataset.format })));
}));
async function envoyerAjouts() {
  if (!etat.projet) return;
  afficherProjet(await sur(inv("definir_ajouts", { titre: $("titre").value, appelAction: $("appel").value, accents: $("accents").value })));
}
["titre", "appel", "accents"].forEach((id) => $(id).addEventListener("change", envoyerAjouts));

// ---- Aperçu et export
$("faire-apercu").onclick = async () => {
  dire(""); await envoyerAjouts();
  occuper("Aperçu de 8 secondes", true);
  try {
    const r = await sur(inv("apercu", { secondes: 8 }));
    const v = $("lecteur"), img = $("image-apercu");
    const stamp = "?t=" + Date.now();
    $("vide-apercu").hidden = true;
    // Image fixe d'abord : toujours lisible. La vidéo prend le relais si le système sait la lire.
    if (r.image) { img.src = T.core.convertFileSrc(r.image) + stamp; img.hidden = false; }
    v.classList.remove("pret");
    v.onloadeddata = () => { v.classList.add("pret"); img.hidden = true; };
    v.onerror = () => { v.classList.remove("pret"); if (r.image) img.hidden = false; $("lecteur-note").textContent = "Cette fenêtre ne sait pas lire la vidéo d'aperçu sur ce système. Le fichier est ici : " + r.video; };
    $("lecteur-note").textContent = "";
    v.src = T.core.convertFileSrc(r.video) + stamp;
    afficherProjet(await inv("choisir_format", { format: etat.projet.format }));
    v.load();
  } finally { occuper("", false); }
};
$("choisir-sortie").onclick = async () => {
  const f = await T.dialog.save({ defaultPath: $("sortie").value, filters: [{ name: "Vidéo MP4", extensions: ["mp4"] }] });
  if (f) { $("sortie").value = f; $("sortie").dataset.auto = "0"; }
};
$("sortie").addEventListener("input", () => ($("sortie").dataset.auto = "0"));
$("exporter").onclick = async () => {
  dire(""); await envoyerAjouts();
  $("resultat").hidden = true;
  occuper("Export de la vidéo", true);
  try {
    const r = await sur(inv("exporter", { sortie: $("sortie").value }));
    $("resultat").hidden = false;
    $("resultat-texte").textContent = `${r.chemin} : ${r.largeur}x${r.hauteur}, ${r.images} images, ${r.duree.toFixed(1)} s. Image et son contrôlés.`;
    afficherProjet(await inv("choisir_format", { format: etat.projet.format }));
  } finally { occuper("", false); }
};

// ---- Texte
$("transcrire").onclick = async () => {
  dire(""); occuper("Transcription de la voix", true);
  try { afficherProjet(await sur(inv("transcrire", { forcer: false }))); } finally { occuper("", false); }
};
$("texte-enregistrer").onclick = async () => {
  afficherProjet(await sur(inv("corriger_texte", { texte: $("texte-zone").value })));
  dire("Texte corrigé. Les sous-titres suivent les nouveaux mots.", "info");
};
$("texte-ia").onclick = async () => {
  dire(""); occuper("Correction par l'IA", true);
  try { afficherProjet(await sur(inv("corriger_par_ia"))); dire("Texte corrigé par l'IA, mot à mot et sans changer les horaires.", "info"); } finally { occuper("", false); }
};
$("texte-ecrire").onclick = async () => {
  const sortie = $("texte-sortie").value.trim();
  const genre = (sortie.split(".").pop() || "srt").toLowerCase();
  const r = await sur(inv("ecrire_texte", { genre: ["srt", "vtt", "txt"].includes(genre) ? genre : "srt", sortie }));
  $("texte-message").textContent = "Fichier écrit : " + r;
};

// ---- Écran Styles
async function chargerStyles(garder) {
  const r = await sur(inv("styles"));
  const liste = $("styles-liste");
  liste.innerHTML = "";
  for (const s of r.styles) {
    const b = document.createElement("button");
    b.dataset.id = s.id;
    b.innerHTML = "<strong></strong><small></small>";
    b.firstChild.textContent = s.nom + (s.fourni ? "" : " (le vôtre)");
    b.lastChild.textContent = s.description;
    b.onclick = () => choisirStyle(s, r.styles);
    liste.appendChild(b);
  }
  const visible = r.styles.find((s) => s.id === (garder || (styleChoisi && styleChoisi.id))) || r.styles[0];
  if (visible) choisirStyle(visible);
  $("style-message").textContent = r.illisibles.length ? "Fichiers de style illisibles : " + r.illisibles.join(", ") : "";
}
function choisirStyle(s) {
  styleChoisi = s;
  surtout("#styles-liste button").forEach((b) => b.classList.toggle("actif", b.dataset.id === s.id));
  $("style-titre").textContent = s.nom + (s.fourni ? " (fourni avec Motivy, copie à enregistrer pour le modifier)" : "");
  $("style-json").value = s.json;
  $("style-enregistrer").disabled = s.fourni;
  $("style-supprimer").disabled = s.fourni;
}
$("style-enregistrer").onclick = async () => {
  const id = await sur(inv("enregistrer_style", { json: $("style-json").value }));
  $("style-message").textContent = "Style enregistré."; await rafraichir(); chargerStyles(id);
};
$("style-copie").onclick = async () => {
  let s; try { s = JSON.parse($("style-json").value); } catch { return dire("Le texte du style n'est pas lisible."); }
  s.id = ""; s.nom = (s.nom || "Style") + " (copie)";
  const id = await sur(inv("enregistrer_style", { json: JSON.stringify(s) }));
  $("style-message").textContent = "Copie enregistrée."; await rafraichir(); chargerStyles(id);
};
$("style-supprimer").onclick = async () => {
  await sur(inv("supprimer_style", { id: styleChoisi.id }));
  $("style-message").textContent = "Style supprimé."; styleChoisi = null; await rafraichir(); chargerStyles();
};
$("style-importer").onclick = async () => {
  const id = await sur(inv("importer_style", { chemin: $("style-import").value }));
  $("style-message").textContent = "Style importé."; await rafraichir(); chargerStyles(id);
};
$("style-exporter").onclick = async () => {
  await sur(inv("exporter_style", { id: styleChoisi.id, chemin: $("style-export").value }));
  $("style-message").textContent = "Style exporté.";
};

// ---- Outils rapides
const EXTENSIONS = { "couper-silences": "-sans-silences.mp4", "recadrer": "-recadre.mp4", "ameliorer-son": "-son.mp4", "extraire-audio": ".wav", "sous-titres": ".srt" };
function dessinerOutils() {
  const zone = $("outils-liste");
  zone.innerHTML = "";
  const titres = { "couper-silences": "Couper les silences", "recadrer": "Recadrer", "ameliorer-son": "Améliorer le son", "extraire-audio": "Extraire l'audio", "sous-titres": "Écrire les sous-titres" };
  for (const o of etat.outils) {
    const b = document.createElement("button");
    b.dataset.nom = o.nom; b.id = "outil-" + o.nom;
    b.innerHTML = "<strong></strong><span></span>";
    b.firstChild.textContent = titres[o.nom] || o.nom; b.lastChild.textContent = o.description;
    b.onclick = () => {
      outilChoisi = o.nom;
      surtout("#outils-liste button").forEach((x) => x.classList.toggle("actif", x === b));
      $("outil-carte").hidden = false;
      $("outil-titre").textContent = titres[o.nom] || o.nom;
      $("outil-format-ligne").hidden = o.nom !== "recadrer";
      $("outil-message").textContent = "";
      majSortieOutil();
    };
    zone.appendChild(b);
  }
}
function majSortieOutil() {
  const s = $("outil-source").value.trim();
  if (s && outilChoisi) $("outil-sortie").value = dossierDe(s) + nomSansExtension(s) + EXTENSIONS[outilChoisi];
}
$("outil-source").addEventListener("change", majSortieOutil);
$("outil-choisir").onclick = async () => { const f = await T.dialog.open({ multiple: false }); if (f) { $("outil-source").value = f; majSortieOutil(); } };
$("outil-lancer").onclick = async () => {
  dire(""); $("outil-message").textContent = "";
  occuper("", true); $("outil-barre").hidden = false;
  try {
    const r = await sur(inv("outil_rapide", { outil: outilChoisi, source: $("outil-source").value, sortie: $("outil-sortie").value, format: $("outil-format").value }));
    $("outil-message").textContent = "Fichier écrit : " + r;
  } finally { occuper("", false); $("outil-barre").hidden = true; }
};

// ---- Réglages
function majFournisseur() {
  const f = etat.fournisseurs.find((x) => x.id === $("r-fournisseur").value);
  $("r-adresse-ligne").hidden = !f.adresse_libre;
  $("r-cle-ligne").hidden = !f.cle_requise;
  $("r-adresse").placeholder = f.adresse;
  if (!$("r-ia-modele").value) $("r-ia-modele").value = f.modele;
  $("r-cle-etat").textContent = !f.cle_requise ? "Ce fournisseur ne demande pas de clé." : f.cle ? "Une clé est enregistrée dans le trousseau du système." : "Aucune clé enregistrée.";
}
function remplirReglages() {
  const r = etat.reglages;
  $("r-moteur").value = r.moteur; $("r-modele").value = r.modele; $("r-langue").value = r.langue; $("r-sortie").value = r.sortie || "";
  const sel = $("r-fournisseur"); sel.innerHTML = "";
  for (const f of etat.fournisseurs) { const o = document.createElement("option"); o.value = f.id; o.textContent = f.nom; sel.appendChild(o); }
  sel.value = r.ia.fournisseur || etat.fournisseurs[0].id;
  $("r-ia-modele").value = r.ia.modele || ""; $("r-adresse").value = r.ia.adresse || "";
  majFournisseur();
}
$("r-fournisseur").onchange = () => { $("r-ia-modele").value = ""; majFournisseur(); };
function lireReglages() {
  return { moteur: $("r-moteur").value, modele: $("r-modele").value.trim(), langue: $("r-langue").value.trim() || "fr", sortie: $("r-sortie").value.trim(),
    ia: { fournisseur: $("r-fournisseur").value, modele: $("r-ia-modele").value.trim(), adresse: $("r-adresse").value.trim() } };
}
$("r-enregistrer").onclick = async () => {
  await sur(inv("enregistrer_reglages", { reglages: lireReglages() }));
  await rafraichir(); $("r-message").textContent = "Réglages enregistrés.";
};
$("r-cle-enregistrer").onclick = async () => {
  await sur(inv("enregistrer_cle", { fournisseur: $("r-fournisseur").value, cle: $("r-cle").value }));
  $("r-cle").value = ""; await rafraichir(); majFournisseur(); $("r-cle-etat").textContent = "Clé enregistrée dans le trousseau du système.";
};
$("r-cle-supprimer").onclick = async () => {
  await sur(inv("supprimer_cle", { fournisseur: $("r-fournisseur").value }));
  await rafraichir(); majFournisseur();
};
$("r-charger").onclick = async () => {
  await sur(inv("enregistrer_reglages", { reglages: lireReglages() })); await rafraichir();
  const liste = await sur(inv("modeles_ia"));
  const dl = $("r-modeles"); dl.innerHTML = "";
  for (const m of liste) { const o = document.createElement("option"); o.value = m; dl.appendChild(o); }
  $("r-message").textContent = liste.length + " modèles disponibles.";
};

// ---- Démarrage
async function rafraichir() {
  const projet = etat && etat.projet;
  etat = await inv("etat");
  if (projet && !etat.projet) etat.projet = projet;
}
(async () => {
  await rafraichir();
  $("etat-moteur").textContent = etat.ffmpeg ? "Moteur prêt" : "FFmpeg introuvable";
  if (!etat.ffmpeg) dire("FFmpeg est introuvable. Placez-le dans le dossier « outils » à côté de Motivy.");
  dessinerStyles(); dessinerOutils(); remplirReglages();
  afficherProjet(etat.projet);
  majBoutons();
  window.motivyPret = true;
})();
