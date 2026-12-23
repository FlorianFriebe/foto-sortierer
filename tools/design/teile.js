// Erzeugt die Vorlage für die Bauteile aus dem Prototyp: jedes Bauteil in jedem Zustand an einer festen Stelle,
// als Bild (hell und dunkel) und als Maßliste. crates/oberflaeche/tests/teile zeichnet dasselbe nach.
// Aufruf: node tools/design/teile.js
// Braucht Node und Playwright mit Chromium.
const { chromium } = require('playwright');
const fs = require('fs');
const http = require('http');
const path = require('path');

const WURZEL = path.join(__dirname, '../../docs/design');
const PROTOTYP = path.join(WURZEL, 'prototyp');
const ZIEL = path.join(WURZEL, 'teile');
const TYP = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.jpg': 'image/jpeg' };
const BREITE = 1240;

// Zustände über die Pseudoklassen des Browsers
const STAND = { normal: [], ueber: ['hover'], druck: ['hover', 'active'], tasten: ['focus', 'focus-visible'] };
// Eine Zeile je Bauteil: Name, Höhe, Zellenbreite, Hülle, HTML (Ausdruck im Prototyp, N ist die Kennung), Zustände
const KNOPF = ['normal', 'ueber', 'druck', 'tasten', 'aus'];
const DOCK = h => `<div class="bar unten dock hoch" style="position:static;width:auto;padding:0;background:none;box-shadow:none"><div class="zus" style="display:block;min-height:0;padding:12px;height:100%">${h}</div></div>`;
const TEXTLEISTE = h => DOCK(`<div class="ts" style="display:block">${h}</div>`);
const TEILE = [
  ['still', 64, 200, '', "B(N,'Weiter',{i:'haus',k:'R'})", KNOPF],
  ['normal', 64, 200, '', "B(N,'Vergleichen',{c:'n',i:'serie'})", KNOPF],
  ['haupt', 64, 200, '', "B(N,'Merken',{c:'p'})", KNOPF],
  ['gross', 72, 240, '', "B(N,'Bilder ansehen',{c:'p gr',i:'ordnero',k:'↵'})", KNOPF],
  ['feld', 72, 200, DOCK, "`<button class=\"fc\" data-a=\"${N}\" aria-pressed=\"false\">${I('zauber')}<span>Automatisch</span>${K('E')}</button>`", KNOPF],
  ['feldan', 72, 200, DOCK, "`<button class=\"fc\" data-a=\"${N}\" aria-pressed=\"true\">${I('zauber')}<span>Automatisch</span>${K('E')}</button>`", KNOPF],
  ['rund', 72, 120, '', "`<button class=\"bar knopf rund\" data-a=\"${N}\">${I('haus')}</button>`", KNOPF],
  ['werkzeug', 80, 120, '', "W(N,'Zuschnitt','crop','Z',{x:'aria-pressed=\"false\"'})", KNOPF],
  ['werkzeugan', 80, 120, '', "W(N,'Text','text','T',{x:'aria-pressed=\"true\"'})", KNOPF],
  ['haken', 72, 140, h => TEXTLEISTE(`<div class="tab3" style="width:92px;grid-template-columns:1fr">${h}</div>`), "`<button class=\"fc\" data-a=\"${N}\" aria-pressed=\"false\" data-feld=\"false\"><i class=\"hkn\"></i><span>Datum</span></button>`", KNOPF],
  ['hakenan', 72, 140, h => TEXTLEISTE(`<div class="tab3" style="width:92px;grid-template-columns:1fr">${h}</div>`), "`<button class=\"fc\" data-a=\"${N}\" aria-pressed=\"true\" data-feld=\"true\"><i class=\"hkn\"></i><span>Datum</span></button>`", KNOPF],
  ['umschaltung', 64, 300, '', "`<div style=\"width:260px\">${Seg(N,['Alle','Quer','Hochkant'],'Quer')}</div>`", ['normal']],
  ['symbole', 64, 300, '', "`<div style=\"width:152px\">${SegI(N,[['a','Haus','haus'],['b','Ordner','ordner'],['c','Bild','bild']],'c')}</div>`", ['normal']],
  ['schalter', 64, 240, '', "`<div style=\"width:200px\">${Sw(N,'Zielmenge',false)}</div>`", ['normal', 'tasten', 'aus']],
  ['schalteran', 64, 240, '', "`<div style=\"width:200px\">${Sw(N,'Zielmenge',true)}</div>`", ['normal', 'tasten', 'aus']],
  ['regler', 80, 260, '', "`<div style=\"width:220px\">${Sl(N,'JPEG-Qualität',40,100,92,'%')}</div>`", ['normal', 'ueber', 'druck', 'tasten']],
  ['reglermitte', 88, 260, DOCK, "`<div style=\"width:198px\">${Sl(N,'Helligkeit',-50,50,20)}</div>`", ['normal', 'druck', 'tasten']],
  ['reglertext', 72, 260, TEXTLEISTE, "`<div style=\"width:152px\">${Sl(N,'Größe',50,300,100,'%',5)}</div>`", ['normal', 'druck', 'tasten']],
  ['zahl', 64, 200, '', "Step(N,8)", ['normal', 'tasten']],
  ['textfeld', 88, 260, '', "`<label class=\"ein\" style=\"width:220px\">Name der Auswahl<input value=\"Wohnzimmer\"></label>`", ['normal', 'tasten']],
  ['mehrzeilig', 144, 280, TEXTLEISTE, "`<div class=\"ts eins\" style=\"display:block;width:236px\"><textarea class=\"tfe tno\">Unser erster Tag auf der Insel. Wir sind früh los.</textarea></div>`", ['normal', 'tasten']],
  ['liste', 72, 200, TEXTLEISTE, "`<div style=\"width:160px\"><button class=\"ausw\" data-a=\"${N}\"><span>Schatten</span>${I('pfeil',2)}</button></div>`", KNOPF],
  ['karte', 104, 240, '', "`<div class=\"opts\" style=\"width:200px\"><button data-a=\"${N}\" aria-pressed=\"false\">${form(16,9)}<span><b>Full HD</b><small>1920 × 1080</small></span></button></div>`", KNOPF],
  ['kartean', 104, 240, '', "`<div class=\"opts\" style=\"width:200px\"><button data-a=\"${N}\" aria-pressed=\"true\">${form(16,9)}<span><b>Full HD</b><small>1920 × 1080</small></span></button></div>`", KNOPF],
  ['fortschritt', 40, 260, '', "`<span class=\"strich\" style=\"width:220px\"><i style=\"width:40%\"></i></span>`", ['normal']],
  ['fortschrittgross', 40, 260, '', "`<span class=\"strich gr\" style=\"width:220px\"><i style=\"width:40%\"></i></span>`", ['normal']],
  ['ring', 56, 100, '', "ring()", ['normal']],
  ['faecher', 160, 220, '', "`<div class=\"pk\" style=\"all:unset;display:block;width:200px;--flaeche:light-dark(#fbfbfa,#262626)\">${fan(['bilder/ballon.jpg','bilder/dorf.jpg','bilder/sonne.jpg'])}</div>`", ['normal', 'ueber']],
  ['mini', 160, 220, '', "`<div style=\"width:160px;border-radius:14px\">${mini(0)}</div>`", ['normal']],
];

const messen = () => {
  const r = x => Math.round(x * 10) / 10, raus = [], farbe = c => (c === 'rgba(0, 0, 0, 0)' ? undefined : c);
  for (const zelle of document.querySelectorAll('.zelle')) for (const e of zelle.querySelectorAll('*')) {
    if (e.closest('svg') && e.tagName !== 'svg') continue;
    const b = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (!b.width || !b.height || s.visibility === 'hidden' || +s.opacity === 0 || e.matches('.dock')) continue;
    const eigen = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.data.trim()).join(' ').trim();
    const bg = farbe(s.backgroundColor), form = /^(BUTTON|TEXTAREA|IMG|svg)$/.test(e.tagName) || (e.tagName === 'INPUT' && e.type !== 'range');
    if (!eigen && !bg && !form && s.boxShadow === 'none') continue;
    const o = { zelle: zelle.id, teil: e.dataset?.a || (e.getAttribute('class') || e.tagName).trim(), lage: [r(b.x), r(b.y), r(b.width), r(b.height)] };
    if (eigen || e.value) Object.assign(o, { text: eigen || e.value, schrift: `${s.fontSize} ${s.fontWeight} ${s.fontFamily.split(',')[0].replace(/"/g, '')}`, farbe: s.color });
    if (bg) o.grund = bg;
    if (s.borderRadius !== '0px') o.ecken = s.borderRadius;
    raus.push(o);
  }
  return raus;
};

(async () => {
  const server = http.createServer((q, a) => {
    const f = path.join(PROTOTYP, path.normalize(decodeURIComponent(q.url.split('?')[0])));
    if (!f.startsWith(PROTOTYP) || !fs.existsSync(f)) return a.writeHead(404).end();
    let inhalt = fs.readFileSync(f);
    if (f.endsWith('app.js')) inhalt = inhalt.toString().trim().replace(/;?\}$/, ';window.ev=x=>eval(x)}');
    a.writeHead(200, { 'content-type': TYP[path.extname(f)] || 'application/octet-stream' }).end(inhalt);
  }).listen(0);
  const browser = await chromium.launch();
  fs.mkdirSync(ZIEL, { recursive: true });
  const hoehe = TEILE.reduce((s, t) => s + t[1], 0);
  await Promise.all(['hell', 'dunkel'].map(async art => {
    const p = await browser.newPage({ viewport: { width: BREITE, height: hoehe }, colorScheme: art === 'dunkel' ? 'dark' : 'light' });
    await p.goto(`http://127.0.0.1:${server.address().port}/index.html`);
    await p.evaluate(async () => { await document.fonts.ready; window.ev('p=PR[0];p.ziel=true;p.zahl=5;groesse()'); });
    let y = 0, zellen = '';
    for (const [name, h, w, huelle, js, zustaende] of TEILE) {
      for (const [i, z] of zustaende.entries()) {
        const html = await p.evaluate(x => window.ev(x), js.replace(/\bN\b/g, `'${name}-${z}'`));
        zellen += `<div class="zelle" id="${name}-${z}" style="position:absolute;left:${20 + i * w}px;top:${y + 12}px">${huelle ? huelle(html) : html}</div>`;
      }
      y += h;
    }
    await p.evaluate(h => {
      const win = document.querySelector('#win');
      win.removeAttribute('data-still');
      document.body.replaceChildren(win);
      win.innerHTML = h;
      win.querySelectorAll('[id$="-aus"] button').forEach(b => { b.disabled = true; });
    }, zellen);
    await p.addStyleTag({ content: `body{display:block!important;margin:0!important}#win{border-radius:0!important;width:${BREITE}px!important;height:${hoehe}px!important;transform:none!important;display:block!important}.ring,.tfe{display:block!important}*{transition:none!important;caret-color:transparent!important}` });
    await p.evaluate(() => window.ev('segs()'));
    const cdp = await p.context().newCDPSession(p);
    await cdp.send('DOM.enable'); await cdp.send('CSS.enable');
    const { root } = await cdp.send('DOM.getDocument', { depth: -1 });
    for (const [name, , , , , zustaende] of TEILE) for (const z of zustaende) {
      if (!STAND[z]?.length) continue;
      const wo = `#${name}-${z} :is(button,input,textarea,.pk)`;
      const { nodeIds } = await cdp.send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: name.startsWith('regler') ? `#${name}-${z} input[type=range]` : wo });
      for (const nodeId of nodeIds) await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: STAND[z] });
    }
    await p.waitForTimeout(400);
    await p.screenshot({ path: path.join(ZIEL, `teile-${art}.png`) });
    const teile = await p.evaluate(messen);
    fs.writeFileSync(path.join(ZIEL, `teile-${art}.json`), `{"fenster":[${BREITE},${hoehe}],"teile":[\n${teile.map(t => JSON.stringify(t)).join(',\n')}\n]}\n`);
  }));
  await browser.close();
  server.close();
})();
