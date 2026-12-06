// Exemple : "C'est quoi, une archive ?" (Emma Spinelli, Phonothèque MMSH, CC0, archive.org/details/av-017). Look plein écran dynamique.
// Beats (temps SOURCE) :
//  0.00-0.50  carte d'accroche : le titre en grand sur fond noir, déjà écrit à la première image (pre), couvre le fondu d'ouverture du rush
//  0.50-2.55  accroche : visage plein cadre, titre blanc en haut, puce jaune « Emma, étudiante en musicologie » juste dessous
//  2.55-7.78  carte chapitre 1 "DÉFINITION" (couvre le fondu au noir du rush, hold du silence avant 7.32)
//  7.78-16.3  réponse 1 : coup de zoom sur "trace", icône parchemin sur "passé", zoom out 11.74, zoom sur "témoin", sablier sur "époque"
//  20.9-22.35 carte chapitre 2 "EN PRATIQUE" (couvre le fondu d'entrée)
//  22.35-38.0 réponse 2 : manuscrit, partition (zoom), vérifier (loupe), compositeur (zoom), opéra (note)
window.SPEC = {
  title: "C'est quoi, une archive ?",
  media: {
    manuscrit: { src: 'assets/manuscrit.mov', width: 1080, alpha: true },
  },
  cam: { crop: [242, 0, 800, 720], eyes: [400, 326] },
  cut: [[38.0, 38.68]],
  hold: [[6.85, 7.32], [20.9, 21.44]],

  layout: { keys: [[0, 1920], [0.5, 0, 400], [2.55, 1920, 400], [7.78, 0, 400], [20.9, 1920, 400], [22.35, 0, 400]] },
  zoom: { keys: [[0, 1], [10.59, 1.12, 400], [11.74, 1, 400], [13.80, 1.12, 400], [20.9, 1, 400], [28.50, 1.12, 400], [29.24, 1, 400], [33.53, 1.12, 400], [35.56, 1, 400], [37.22, 1.15, 400]] },

  actors: [],

  scenes: [
    { type: 'board', from: 0, to: 0.5, hard: true, push: .04, items: [
      { k: 'label', text: "C'est quoi,\nune archive ?", size: 170, y: 900, pre: .5 },
    ] },
    { type: 'board', layer: 'over', from: 0.5, to: 2.55, hard: true, push: 0, items: [
      { k: 'label', text: "C'est quoi,\nune archive ?", size: 104, y: 330, at: .5 },
      { k: 'chip', text: 'Emma, étudiante en musicologie', size: 42, blue: true, y: 540, at: .8 },
    ] },
    { type: 'board', from: 2.55, to: 7.78, hard: true, push: .04, items: [
      { k: 'chip', text: '1 / 2', size: 46, blue: true, y: 700, pre: .3 },
      { k: 'label', text: 'Définition', size: 190, y: 900, pre: .3 },
    ] },
    { type: 'board', layer: 'over', from: 10.83, to: 16.3, hard: true, push: 0, items: [
      { k: 'img', img: 'assets/icons/script.png', s: 250, x: 880, y: 420, at: 10.83, to: 13.0, pop: .6, rot: .1, shadow: false },
      { k: 'img', img: 'assets/icons/hourglass.png', s: 250, x: 200, y: 420, at: 14.48, to: 16.3, pop: .6, rot: -.1, shadow: false },
    ] },
    { type: 'board', from: 20.9, to: 22.35, hard: true, push: .04, items: [
      { k: 'chip', text: '2 / 2', size: 46, blue: true, y: 700, pre: .3 },
      { k: 'label', text: 'En pratique', size: 190, y: 900, pre: .3 },
    ] },
    { type: 'overlay', layer: 'over', media: 'manuscrit', from: 22.60, to: 27.24 },
    { type: 'board', layer: 'over', from: 28.50, hard: true, push: 0, items: [
      { k: 'img', img: 'assets/icons/music.png', s: 250, x: 200, y: 420, at: 28.50, to: 30.2, pop: .6, rot: -.1, shadow: false },
      { k: 'img', img: 'assets/icons/search.png', s: 250, x: 880, y: 420, at: 30.36, to: 33.0, pop: .6, rot: .1, shadow: false },
      { k: 'img', img: 'assets/icons/violin.png', s: 250, x: 200, y: 420, at: 34.99, to: 37.0, pop: .6, rot: -.1, shadow: false },
    ] },
  ],

  music: { bed: 'enquete', offset: 10.7 },
  sfx: {
    files: [
      { at: 2.55, src: 'assets/sfx/zhhh.mp3', peak: true, gain: -8 },
      { at: 20.9, src: 'assets/sfx/zhhh.mp3', peak: true, gain: -8 },
    ],
    extra: [[22.71, 'pop', -8], [25.69, 'pop', -6]],
  },
  glitch: { keys: [[2.55, .3, .8], [20.9, .3, .8]] },

  captions: {
    replace: [],
    emph: ['trace', 'passé', 'témoin', 'époque', 'manuscrit', 'partition', 'opéra', 'compositeur'],
    hide: [[2.55, 7.78], [20.9, 22.35]],
  },
};
