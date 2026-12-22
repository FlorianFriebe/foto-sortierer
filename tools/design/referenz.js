// Erzeugt die Referenz für den Nachbau aus dem Prototyp:
// je Zustand ein Bild (hell und dunkel) und eine Maßliste mit Lage, Schrift und Farben.
// Aufruf: node tools/design/referenz.js [zustand,zustand]
// Braucht Node und Playwright mit Chromium.
const { chromium } = require('playwright');
const fs = require('fs');
const http = require('http');
const path = require('path');

const WURZEL = path.join(__dirname, '../../docs/design');
const PROTOTYP = path.join(WURZEL, 'prototyp');
const ZIEL = path.join(WURZEL, 'zustaende');
const TYP = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.jpg': 'image/jpeg' };

// Jeder Zustand ist eine Folge von Schritten ab der Startseite.
// a: Knopf mit data-a, k: Taste, e: Ausdruck im Prototyp, f: Feld füllen, z: Maus ziehen (bleibt gedrückt)
const auf = [{ a: 'weiter:0' }];
const notiz = 'Unser erster Tag auf der Insel. Wir sind früh los und haben am Hafen gefrühstückt.';
const neu = [{ a: 'neu' }, ...[0, 1, 3].flatMap(i => [{ a: 'pop:dazu' }, { a: `dazu:${i}` }])];
const serie = [...auf, { e: "zeige(L().find(i=>F[i].s&&!p.dec[i]))" }];
const text = [...auf, { k: 't' }, { a: 'chip:datum' }];
const ZUSTAENDE = {
  start: [],
  'ordner-leer': [{ a: 'neu' }],
  'ordner-auswahl': neu,
  'ordner-rahmen': [...neu, { a: 'gtab:bild' }],
  'ordner-ablage': [...neu, { a: 'gtab:ablage' }],
  'ordner-qualitaet': [...neu, { a: 'gtab:quali' }],
  aussuchen: auf,
  'aussuchen-wischen-ja': [...auf, { z: ['.karte:not(.hinten)', 90, 0] }],
  'aussuchen-wischen-nein': [...auf, { z: ['.karte:not(.hinten)', -90, 0] }],
  'aussuchen-hinweis': serie,
  'aussuchen-ordnerliste': [...auf, { a: 'pop:ordner' }],
  'aussuchen-ohne-vorschau': [...auf, { k: 'b' }],
  'aussuchen-fertig': [...auf, { e: "for(const i of L())p.dec[i]??='nein';p.cur=null;render()" }],
  'zuschnitt-quer': [...auf, { k: 'z' }],
  'zuschnitt-hoch': [...auf, { k: 'z' }, { a: 'richt:Hochkant' }],
  'zuschnitt-eigenes': [...auf, { k: 'z' }, { a: 'efneu' }],
  'zuschnitt-horizont': [...auf, { k: 'z' }, { k: 'x' }, { z: ['.karte:not(.hinten)', 300, 30] }],
  anpassen: [...auf, { k: 'l' }],
  'anpassen-vorher': [...auf, { k: 'l' }, { k: 'o' }],
  'text-datum': text,
  'text-ort': [...text, { a: 'chip:ort' }],
  'text-notiz': [...text, { a: 'chip:notiz' }, { f: ['.tno', notiz] }],
  'text-schriftart': [...text, { a: 'pop:schriftart' }],
  'text-stile': [...text, { a: 'pop:stile' }],
  'text-hintergrund': [...text, { a: 'pop:tgrund' }],
  'text-umbruch': [...text, { a: 'pop:tumbr' }],
  'text-farbe': [...text, { a: 'pop:farbe_tf' }],
  vollansicht: [...auf, { k: 'v' }],
  'vollansicht-zuschnitt': [...auf, { k: 'v' }, { k: 'z' }],
  aehnliche: [...serie, { k: 's' }, { k: '1' }],
  'aehnliche-gross': [...serie, { k: 's' }, { e: 'sGross(serie.l[0],null)' }],
  ansehen: [...auf, { k: 'g' }],
  'ansehen-gross': [...auf, { k: 'g' }, { e: "$('.gb button',win).click()" }],
  ...Object.fromEntries(['aussehen', 'bedien', 'hilfe', 'tasten', 'neue', 'ueber'].map(x => [`einstellungen-${x}`, [{ a: 'einst' }, { a: `ek:${x}` }]])),
};
const KLEIN = ['start', 'ordner-auswahl', 'aussuchen', 'zuschnitt-quer', 'anpassen', 'text-notiz', 'aehnliche', 'ansehen', 'einstellungen-aussehen'];

const messen = () => {
  const w = document.querySelector('#win'), wb = w.getBoundingClientRect(), r = x => Math.round(x * 10) / 10, raus = [];
  const farbe = c => (c === 'rgba(0, 0, 0, 0)' ? undefined : c);
  for (const e of w.querySelectorAll('*')) {
    if (e.closest('svg') && e.tagName !== 'svg') continue;
    const b = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (!b.width || !b.height || s.visibility === 'hidden' || +s.opacity === 0) continue;
    if (b.right < wb.left || b.left > wb.right || b.bottom < wb.top || b.top > wb.bottom) continue;
    const eigen = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.data.trim()).join(' ').trim();
    const bg = farbe(s.backgroundColor), form = /^(BUTTON|INPUT|SELECT|TEXTAREA|IMG|svg)$/.test(e.tagName);
    if (!eigen && !bg && !form && s.boxShadow === 'none' && s.backgroundImage === 'none') continue;
    const o = { teil: e.dataset?.a || (e.getAttribute('class') || e.tagName).trim(), lage: [r(b.x - wb.x), r(b.y - wb.y), r(b.width), r(b.height)] };
    if (eigen || e.value) Object.assign(o, { text: (eigen || e.value).slice(0, 120), schrift: `${s.fontSize} ${s.fontWeight} ${s.fontFamily.split(',')[0].replace(/"/g, '')}`, farbe: s.color });
    if (bg) o.grund = bg;
    if (s.borderRadius !== '0px') o.ecken = s.borderRadius;
    if (s.boxShadow !== 'none') o.schatten = s.boxShadow;
    if (s.opacity !== '1') o.deckkraft = +s.opacity;
    raus.push(o);
  }
  return raus;
};

(async () => {
  const server = http.createServer((q, a) => {
    const f = path.join(PROTOTYP, path.normalize(decodeURIComponent(q.url.split('?')[0])));
    if (!f.startsWith(PROTOTYP) || !fs.existsSync(f)) return a.writeHead(404).end();
    let inhalt = fs.readFileSync(f);
    // Der Prototyp kapselt alles. Für die Schritte wird ein Zugang ergänzt.
    if (f.endsWith('app.js')) inhalt = inhalt.toString().trim().replace(/;?\}$/, ';window.ev=x=>eval(x)}');
    a.writeHead(200, { 'content-type': TYP[path.extname(f)] || 'application/octet-stream' }).end(inhalt);
  }).listen(0);
  const url = `http://127.0.0.1:${server.address().port}/index.html`;
  const browser = await chromium.launch();
  const nur = process.argv[2]?.split(',');
  fs.mkdirSync(ZIEL, { recursive: true });
  const bilder = Object.keys(ZUSTAENDE).filter(n => !nur || nur.includes(n)).flatMap(n =>
    [['hell', 1280, 800], ['dunkel', 1280, 800], ...(KLEIN.includes(n) ? [['klein', 980, 620]] : [])].map(x => [n, ...x]));
  let fehler = 0;
  const arbeiter = async () => {
    for (let auftrag; (auftrag = bilder.shift());) {
      const [n, art, breite, hoehe] = auftrag;
      const p = await browser.newPage({ viewport: { width: breite, height: hoehe }, colorScheme: art === 'dunkel' ? 'dark' : 'light' });
      p.setDefaultTimeout(8000);
      try {
        await p.goto(url);
        await p.addStyleTag({ content: '#top,#vote{display:none!important}body{display:block!important;margin:0!important;padding:0!important}#stage{position:fixed!important;inset:0!important;width:auto!important;height:auto!important;margin:0!important;border-radius:0!important}#win{border-radius:0!important}' });
        await p.evaluate(async () => { await document.fonts.ready; window.ev('groesse();render()'); });
        await p.waitForTimeout(300);
        for (const s of ZUSTAENDE[n]) {
          if (s.a) await p.click(`#win [data-a="${s.a}"]`);
          if (s.k) await p.keyboard.press(s.k);
          if (s.e) await p.evaluate(x => { window.ev(x); }, s.e);
          if (s.f) await p.fill(s.f[0], s.f[1]);
          if (s.z) {
            const b = await p.locator(s.z[0]).boundingBox(), x = b.x + b.width * 0.35, y = b.y + b.height / 2;
            await p.mouse.move(x, y); await p.mouse.down(); await p.mouse.move(x + s.z[1], y + s.z[2], { steps: 6 });
          }
          await p.waitForTimeout(650);
        }
        await p.evaluate(() => document.querySelector('.toast')?.remove());
        await p.waitForTimeout(300);
        await p.screenshot({ path: path.join(ZIEL, `${n}-${art}.jpg`), quality: 86, type: 'jpeg' });
        if (art !== 'dunkel') {
          const teile = await p.evaluate(messen);
          const kopf = `{"zustand":"${n}","fenster":[${breite},${hoehe}],"teile":[\n`;
          fs.writeFileSync(path.join(ZIEL, `${n}-${art}.json`), kopf + teile.map(t => JSON.stringify(t)).join(',\n') + '\n]}\n');
        }
      } catch (f) { fehler++; console.log('FEHLER', n, art, f.message.split('\n')[0]); }
      await p.close();
    }
  };
  await Promise.all([1, 2, 3].map(arbeiter));
  await browser.close();
  server.close();
  console.log(`${Object.keys(ZUSTAENDE).length} Zustände beschrieben, ${fehler} Fehler`);
  process.exit(fehler ? 1 : 0);
})();
