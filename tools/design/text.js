// Setzt 24 Texte mit den Formeln des Prototyps im Browser und schreibt, wo sie umbrechen und wie
// groß die Textbox ist. Der Test crates/bild/tests/text.rs vergleicht das Programm damit.
//
// Aufruf: node tools/design/text.js [Ordner für Bilder]
// Braucht playwright mit Chromium.
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const wurzel = path.resolve(__dirname, '../..');
const ziel = path.join(wurzel, 'crates/bild/tests/text/prototyp.json');
const bilder = process.argv[2];
const code = fs.readFileSync(path.join(wurzel, 'docs/design/prototyp/app.js'), 'utf8').split('\n');
const css = fs.readFileSync(path.join(wurzel, 'docs/design/prototyp/style.css'), 'utf8');
// Eine Formel reicht im Prototyp bis zur nächsten Vereinbarung oder Bemerkung
const formel = name => {
  const ab = code.findIndex(z => z.startsWith(`const ${name}=`));
  if (ab < 0) throw new Error(`${name} fehlt im Prototyp`);
  const laenge = code.slice(ab + 1).findIndex(z => /^(const |let |function |\/\*)/.test(z));
  return code.slice(ab, ab + 1 + laenge).join('\n');
};

const kurz = '12. Juli 2025 · Sankt Peter-Ording';
const lang = `${kurz}\nAbends am Strand mit Oma und Opa, danach gab es noch Eis für alle.`;
// Einzelne Wörter trennt der Browser mit älteren Mustern anders als hypher, etwa „Großmut-ter“
const silben = [
  'Sonnenuntergangsspaziergang am Strand mit Großeltern und Geschwistern, danach Abendessen im Leuchtturmrestaurant',
  'Geburtstagsüberraschung für Annelieses Urgroßeltern im Schrebergarten',
];
const trennen = { umbruch: 'MitSilbentrennung' };
const quer = 16 / 9;
const hoch = 9 / 16;
const faelle = [
  ['klar', quer, [0, 1], kurz, {}],
  ['elegant', quer, [0, 1], kurz, { schriftart: 'Elegant' }],
  ['handschrift', quer, [0, 1], kurz, { schriftart: 'Handschrift' }],
  ['schmal', quer, [0, 1], kurz, { schriftart: 'Schmal' }],
  ['links', quer, [0.1, 0.1], lang, { breite: 40, hintergrund: 'Ohne' }],
  ['mitte', quer, [0.5, 0.5], lang, { breite: 40, hintergrund: 'Ohne' }],
  ['rechts', quer, [1, 0], lang, { breite: 40, hintergrund: 'Ohne' }],
  ['block', quer, [0, 1], lang, { breite: 45, ausrichtung: 'Block', hintergrund: 'Ohne' }],
  ['block-elegant', 4 / 3, [0.5, 1], lang, { breite: 55, ausrichtung: 'Block', schriftart: 'Elegant' }],
  ['rechts-gewaehlt', quer, [0, 0], lang, { breite: 35, ausrichtung: 'Rechts' }],
  ['hochkant', hoch, [0, 1], lang, {}],
  ['hochkant-gross', hoch, [0.5, 1], lang, { groesse: 200, schriftart: 'Handschrift' }],
  ['silben', quer, [0, 1], silben[0], { ...trennen, breite: 30 }],
  ['silben-block', quer, [0, 0], silben[0], { ...trennen, breite: 35, ausrichtung: 'Block', schriftart: 'Elegant' }],
  ['silben-schmal', hoch, [0.5, 0.5], silben[1], { ...trennen, breite: 60, groesse: 180, schriftart: 'Schmal' }],
  ['silben-handschrift', 1, [1, 1], silben[1], { ...trennen, breite: 25, schriftart: 'Handschrift' }],
  ['enter', quer, [0, 1], lang, { umbruch: 'NurBeiEnter' }],
  ['enter-kleiner', hoch, [0, 1], lang, { umbruch: 'NurBeiEnter', groesse: 150 }],
  ['enter-kasten', 1, [0.5, 0.5], lang, { umbruch: 'NurBeiEnter', groesse: 200, hintergrund: 'Kasten' }],
  ['verlauf-unten', quer, [0, 1], kurz, { hintergrund: 'Verlauf', staerke: 80, hoehe: 50 }],
  ['verlauf-mitte', quer, [0.5, 0.5], lang, { hintergrund: 'Verlauf', breite: 60, hintergrundfarbe: [20, 60, 120] }],
  ['unschaerfe', 4 / 3, [0.5, 1], lang, { hintergrund: 'Unschaerfe', staerke: 80, schriftart: 'Elegant' }],
  ['kasten', quer, [0.5, 0.9], lang, { hintergrund: 'Kasten', breite: 50, farbe: [255, 230, 150] }],
  ['wort-zu-lang', hoch, [0, 0], 'Donaudampfschifffahrtsgesellschaft in Wien', { groesse: 220, breite: 80 }],
];

const seite = `<!doctype html><html lang="de"><meta charset="utf-8"><style>
${['Inter', 'Playfair Display', 'Caveat', 'Oswald'].map((name, i) => `@font-face{font-family:"${name}";src:url(data:font/ttf;base64,${fs.readFileSync(path.join(wurzel, 'crates/bild/schriften', `${name.replace(' ', '')}.ttf`), 'base64')});font-weight:${[600, 600, 700, 500][i]};font-variation-settings:${i ? 'normal' : '"opsz" 14'}}`).join('\n')}
*{box-sizing:border-box}body{margin:0}
${css.split('\n').filter(z => /^(\.vl|\.aufdruck)\{/.test(z)).join('\n')}
#bild{position:relative;overflow:hidden;container-type:size;font-optical-sizing:none;background:conic-gradient(from 45deg,#7a8c5a,#c9b58c,#5a7a9c,#30404a,#7a8c5a)}
#bild::before{content:"";position:absolute;inset:0;background:repeating-linear-gradient(90deg,#0003 0 6px,#fff2 6px 12px)}
.tg{display:none}</style><div id="bild" class="karte"></div>`;

(async () => {
  const browser = await chromium.launch({ args: ['--font-render-hinting=none', '--disable-lcd-text'] });
  const blatt = await browser.newPage({ viewport: { width: 1400, height: 1400 } });
  blatt.on('pageerror', fehler => { throw fehler; });
  await blatt.setContent(seite);
  await blatt.addScriptTag({
    content: `const $=(q,w=document)=>w.querySelector(q),esc=s=>s,E=()=>({notiz:NOTIZ}),F=[{}],O=[],tpos=()=>p.txt;let NOTIZ='',p={};
${['ARTEN', 'MONL', 'DF', 'alig', 'textH', 'passT'].map(formel).join('\n')}
window.setze=(fall)=>{p={txt:fall.txt};NOTIZ=fall.text;const b=$('#bild');b.style.width=fall.b+'px';b.style.height=fall.h+'px';b.innerHTML=textH(0);passT(b)}`,
  });
  await blatt.evaluate(() => document.fonts.ready);
  await blatt.evaluate(() => Promise.all(['600 20px Inter', '600 20px "Playfair Display"', '700 20px Caveat', '500 20px Oswald'].map(s => document.fonts.load(s))));
  const farbe = f => '#' + f.map(w => w.toString(16).padStart(2, '0')).join('');
  const ergebnis = [];
  for (const [name, verhaeltnis, platz, text, stil] of faelle) {
    const b = Math.round(1200 * Math.min(1, verhaeltnis));
    const h = Math.round(1200 * Math.min(1, 1 / verhaeltnis));
    const txt = {
      an: true, datum: false, ort: false, notiz: true, df: 0, x: platz[0], y: platz[1],
      art: stil.schriftart || 'Klar', g: stil.groesse || 100, f: farbe(stil.farbe || [255, 255, 255]),
      bg: { Unschaerfe: 'Unschärfe' }[stil.hintergrund] || stil.hintergrund || 'Schatten',
      bf: farbe(stil.hintergrundfarbe || [0, 0, 0]), st: stil.staerke ?? 60, ho: stil.hoehe ?? 40,
      br: stil.breite || 100, al: stil.ausrichtung || null,
      um: { MitSilbentrennung: 'Mit Silbentrennung', NurBeiEnter: 'Nur bei Enter' }[stil.umbruch] || 'An Wörtern',
    };
    const gefunden = await blatt.evaluate(fall => {
      setze(fall);
      const bild = document.querySelector('#bild').getBoundingClientRect();
      const kasten = document.querySelector('.aufdruck');
      const k = kasten.getBoundingClientRect();
      const knoten = kasten.querySelector('span').firstChild;
      const zeilen = [];
      let hoehe = null;
      for (let i = 0; i < knoten.length; i++) {
        const stelle = document.createRange();
        stelle.setStart(knoten, i);
        stelle.setEnd(knoten, i + 1);
        const r = [...stelle.getClientRects()].at(-1);
        const z = knoten.data[i];
        if (z !== '\n' && z !== ' ' && r && (hoehe === null || Math.abs(r.top - hoehe) > 2)) {
          hoehe = r.top;
          zeilen.push('');
        }
        if (zeilen.length && z !== '\n') zeilen[zeilen.length - 1] += z;
      }
      return {
        zeilen: zeilen.map(z => z.trimEnd()),
        kasten: [k.left / bild.width, k.top / bild.height, k.width / bild.width, k.height / bild.height].map(w => +w.toFixed(5)),
      };
    }, { txt, b, h, text });
    ergebnis.push({ name, verhaeltnis: b / h, platz, text, stil, ...gefunden });
    if (bilder) {
      await blatt.locator('#bild').screenshot({ path: path.join(bilder, `${name}.png`) });
      // Dasselbe ohne Text als Grundlage zum Danebenlegen
      await blatt.evaluate(() => { document.querySelector('#bild').innerHTML = ''; });
      await blatt.locator('#bild').screenshot({ path: path.join(bilder, `${name}-leer.png`) });
    }
  }
  fs.writeFileSync(ziel, `[\n${ergebnis.map(e => `  ${JSON.stringify(e)}`).join(',\n')}\n]\n`);
  await browser.close();
  console.log(`${ergebnis.length} Fälle geschrieben`);
})();
