// Rechnet Vergleichswerte für den Zuschnitt mit der Formel aus dem Prototyp.
// Aufruf: node tools/design/zuschnitt.js > crates/kern/tests/zuschnitt_prototyp.json
const fs = require('fs'), path = require('path');
const app = fs.readFileSync(path.join(__dirname, '../../docs/design/prototyp/app.js'), 'utf8');
const zeile = app.split('\n').find(z => z.startsWith('const lage=i=>'));
const vergr = app.match(/scale\(\$\{f\.z\*(.*?)\}\)/)[1];
const faelle = [];
const fotos = [[6000, 4000], [4000, 6000], [4032, 3024], [2000, 2000], [8000, 1000]];
const formen = [null, [16, 9], [4, 3], [1, 1], [10, 1], [21, 9]];
const rahmen = [[1920, 1080], [1024, 768], [1280, 800]];
const arten = ['Quer', 'Hochkant', 'Ganz'];
for (let n = 0; n < 40; n++) {
  const [b, h] = fotos[n % 5], [rb, rh] = rahmen[n % 3];
  const e = { rot: (n * 3) % 7 - 3, fein: Math.round(((n * 137) % 901) - 450) / 10, art: arten[(n * 5 + (n >> 2)) % 3],
    form: formen[(n * 7 + (n >> 1)) % 6], z: 1 + (n * 11) % 71 / 10, px: (n * 13) % 21 / 20, py: (n * 17) % 21 / 20 };
  if (e.art == 'Ganz') e.z = 1;
  const f = { a: b / h };
  const l = new Function('f', 'e', 'rb', 'rh', `const F=[f],E=()=>e,quer=()=>Math.max(rb,rh)/Math.min(rb,rh);${zeile}
    const r=Math.abs(e.fein)*Math.PI/180;return{...lage(0),s:${vergr}}`)(f, e, rb, rh);
  faelle.push(JSON.stringify({ foto: [b, h], rahmen: [rb, rh], ein: e, aus: l }));
}
console.log('[\n' + faelle.join(',\n') + '\n]');
