'use strict';
// ---- الطباعة: وصل حراري وملصقات باركود ----
async function printPage(html, page) {
  const root = $('#print'); root.innerHTML = `<style>@page{${page}}</style>${html}`;
  await Promise.all($$('img', root).map(i => i.decode().catch(() => 0)));
  window.print();
}
/** لوحة رسم بعرض الطابعة: 384 نقطة لورق 58 مم، و576 لورق 80 مم */
function paper(height) {
  const W = pref.get('width', '80') === '58' ? 384 : 576, c = document.createElement('canvas'), pad = 6;
  c.width = W; c.height = height; const g = c.getContext('2d', { willReadFrequently: true }); g.fillStyle = '#fff'; g.fillRect(0, 0, W, height); g.fillStyle = '#000'; g.textBaseline = 'top';
  const o = { W, g, fs: W < 500 ? 21 : 26, y: 8 };
  const font = (z, b) => { g.font = `${b ? '700' : '500'} ${Math.round(z)}px "Segoe UI",Tahoma,"DejaVu Sans",sans-serif`; };
  const put = (t, x, al, dir = 'rtl') => { g.direction = dir; g.textAlign = al; g.fillText(t, x, o.y); };
  const wrap = (t, w) => { const out = []; let l = ''; for (let word of String(t).split(/\s+/)) { while (g.measureText(word).width > w && word.length > 1) { let n = word.length - 1; while (n > 1 && g.measureText(word.slice(0, n)).width > w) n--; if (l) { out.push(l); l = ''; } out.push(word.slice(0, n)); word = word.slice(n); } const k = l ? l + ' ' + word : word; if (g.measureText(k).width > w && l) { out.push(l); l = word; } else l = k; } if (l) out.push(l); return out; };
  o.center = (t, z = o.fs, b) => { font(z, b); for (const l of wrap(t, W - 2 * pad)) { put(l, W / 2, 'center'); o.y += z * 1.4; } };
  o.right = (t, z = o.fs, b) => { font(z, b); for (const l of wrap(t, W - 2 * pad)) { put(l, W - pad, 'right'); o.y += z * 1.4; } };
  o.pair = (a, b, z = o.fs, bold) => { font(z, bold); put(a, W - pad, 'right'); put(b, pad, 'left', /[\u0600-\u06ff]/.test(b) ? 'rtl' : 'ltr'); o.y += z * 1.45; };
  o.rule = () => { o.y += 5; g.fillRect(0, o.y, W, 2); o.y += 9; };
  o.done = () => { const out = document.createElement('canvas'); out.width = W; out.height = Math.min(height, Math.ceil(o.y + 10)); out.getContext('2d', { willReadFrequently: true }).drawImage(c, 0, 0); return out; };
  return o;
}
function receiptHead(o) {
  const s = S.set; o.center(s.store_name || '', o.fs * 1.5, true);
  if (s.store_sub) o.center(s.store_sub, o.fs * .85);
  if (s.store_address) o.center(s.store_address, o.fs * .9);
  if (s.store_phone) o.center('\u2066' + s.store_phone.replace(/ /g, '\u00a0') + '\u2069', o.fs * .95);
  o.rule();
}
function receiptFoot(o) { o.rule(); if (S.set.footer) o.center(S.set.footer, o.fs * .95); return o.done(); }
function drawSale(v) {
  const o = paper(1400 + v.items.length * 260 + (S.set.footer || '').length * 6), rest = v.items.filter(i => i.qty > i.returned);
  receiptHead(o);
  o.center('وصل شراء رقم ' + v.id, o.fs * 1.1, true);
  o.pair('التاريخ', v.at.slice(0, 10)); o.pair('الوقت', clock(v.at)); o.pair('البائع', v.user);
  if (v.name) o.right('الزبون: ' + v.name, o.fs, true); if (v.phone) o.pair('الهاتف', v.phone);
  o.rule();
  for (const i of rest) { const q = i.qty - i.returned; o.right(i.name, o.fs, true); o.pair(`${fmt(q)} × ${fmt(i.price)}`, fmt(q * i.price)); }
  if (!rest.length) o.center('فاتورة مرتجعة بالكامل', o.fs, true);
  o.rule();
  o.pair('عدد القطع', fmt(rest.reduce((a, i) => a + i.qty - i.returned, 0)));
  if (v.returned) { o.pair('مبلغ المرتجع', fmt(v.returned)); if (v.discount) o.pair('خصم الفاتورة الأصلية', fmt(v.discount)); }
  if (v.discount && !v.returned) { o.pair('قبل الخصم', fmt(v.total + v.discount)); o.pair('الخصم', fmt(v.discount)); }
  o.pair(`المجموع (${S.set.currency})`, fmt(v.total - v.returned), o.fs * 1.3, true);
  if (v.debt) { o.pair('المدفوع', fmt(v.paid)); o.pair('الباقي دين', fmt(v.debt), o.fs * 1.1, true); if (v.balance) o.pair('مجموع ديون الزبون الآن', fmt(v.balance)); }
  return receiptFoot(o);
}
function drawPayment(v) {
  const o = paper(1500); receiptHead(o);
  o.center(v.amount < 0 ? 'وصل تسديد دين' : 'وصل تسجيل دين', o.fs * 1.15, true);
  o.pair('التاريخ', v.at.slice(0, 10)); o.pair('الوقت', clock(v.at)); o.pair('المستلم', v.user); o.right('الزبون: ' + v.name, o.fs, true);
  if (v.note) o.right('ملاحظة: ' + v.note, o.fs * .9);
  o.rule(); o.pair('المبلغ', fmt(Math.abs(v.amount)), o.fs * 1.3, true); o.pair('الدين المتبقي', fmt(v.balance), o.fs * 1.1, true);
  return receiptFoot(o);
}
/** صورة إلى نقاط: بت لكل نقطة، 1 = أسود */
function dots(cv) {
  const W = cv.width / 8, H = cv.height, px = cv.getContext('2d').getImageData(0, 0, cv.width, H).data, out = [];
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { let b = 0; for (let k = 0; k < 8; k++) { const i = (y * cv.width + x * 8 + k) * 4; if (px[i] * .3 + px[i + 1] * .59 + px[i + 2] * .11 < 150) b |= 128 >> k; } out.push(b); }
  return out;
}
/** نقاط إلى أوامر ESC/POS مع القص في النهاية */
function escpos(width, d) {
  const W = width / 8, H = d.length / W, out = [0x1b, 0x40];
  for (let top = 0; top < H; top += 128) { const n = Math.min(128, H - top); out.push(0x1d, 0x76, 0x30, 0, W & 255, W >> 8, n & 255, n >> 8); for (let i = top * W; i < (top + n) * W; i++) out.push(d[i]); }
  out.push(0x1b, 0x64, 3, 0x1d, 0x56, 66, 0); return out;
}
const NO_PRINT = '-', printOff = () => pref.get('printer') === NO_PRINT;
/** الطابعة المختارة. إن لم تُختر وكانت في ويندوز طابعة حرارية واحدة معروفة تُعتمد تلقائياً */
async function thePrinter() {
  if (printOff()) throw 'الطباعة موقوفة من الإعدادات';
  if (pref.get('printer')) return pref.get('printer');
  const list = (await native('printers').catch(() => [])).filter(p => /thermal|receipt|xprinter|rongta|bixolon|sunmi|(^|[^a-z])(xp|pos|tm|rp|zj|gp|sp|hop|tsp|srp)[-_ ]?[a-z]?\d|(^|\D)(58|80)(mm|[^\d]|$)/i.test(p));
  if (list.length !== 1) throw 'اختر الطابعة الحرارية من صفحة الإعدادات';
  pref.set('printer', list[0]); return list[0];
}
/** كل الأوصال تُطبع مباشرة بلا نافذة */
async function printDots(width, d) {
  const printer = await thePrinter();
  return pref.get('method', 'raw') === 'driver' ? native('print_image', { printer, width, data: d }) : native('print_raw', { printer, data: escpos(width, d) });
}
const printCanvas = cv => printDots(cv.width, dots(cv));
const printSale = v => printCanvas(drawSale(v));

// ---- ملصقات الباركود ----
const bars = code => { const w = Code128.widths(code); return { w, n: [...w].reduce((a, x) => a + +x, 0) }; };
const labelSize = () => { const [w, l] = pref.get('label', '40x30').split('x').map(Number); return { w, l }; };
/** عرض الخط الواحد يساوي عدداً صحيحاً من نقاط الطابعة (0.125 مم) حتى يقرأه السكنر بسهولة */
function labelHtml(p) {
  const { w, l } = labelSize(), b = bars(p.barcode), dots = Math.max(1, Math.min(3, Math.floor((w - 1) * 8 / (b.n + 20)))), hgt = Math.max(6, l - 17);
  let x = 10, r = ''; [...b.w].forEach((k, i) => { if (i % 2 === 0) r += `<rect x="${x}" y="0" width="${k}" height="10"/>`; x += +k; });
  return `<div class="lab" style="width:${w}mm;height:${l - .3}mm"><b>${h(p.name)}</b><svg shape-rendering="crispEdges" preserveAspectRatio="none" viewBox="0 0 ${b.n + 20} 10" style="width:${(b.n + 20) * dots * .125}mm;height:${hgt}mm;flex:none">${r}</svg><i>${h(p.barcode)}</i><strong>${fmt(p.price)} ${h(S.set.currency)}</strong></div>`;
}
function labelCanvas(p) {
  const o = paper(500), b = bars(p.barcode), k = Math.max(1, Math.min(4, Math.floor(o.W / (b.n + 20)))); let x = Math.floor((o.W - b.n * k) / 2);
  o.center(p.name, o.fs, true); [...b.w].forEach((n, i) => { if (i % 2 === 0) o.g.fillRect(x, o.y, n * k, 90); x += n * k; }); o.y += 94;
  o.center('\u2066' + p.barcode + '\u2069', o.fs * .8); o.center(`${fmt(p.price)} ${S.set.currency}`, o.fs * 1.1, true); o.y += 14; return o.done();
}
/** items: مواد مع عدد النسخ المقترح */
function labelsDialog(items) {
  modal({
    title: '🏷️ طباعة الباركود', wide: items.length > 1, ok: '🖨️ طباعة',
    body: `${table(['المادة', 'الباركود', 'السعر', 'عدد الملصقات'], items.map((p, i) => tr([h(p.name), X(p.barcode), N(p.price), `<input type="text" inputmode="numeric" name="n${i}" value="${p.copies || 1}" aria-label="عدد الملصقات" ${i ? '' : 'autofocus'}>`])))}
      <div class="g2" style="margin-top:12px">${sel('حجم الملصق', 'label', [['40x30', '40 × 30 مم'], ['50x25', '50 × 25 مم'], ['50x30', '50 × 30 مم'], ['58x40', '58 × 40 مم'], ['38x25', '38 × 25 مم']], pref.get('label', '40x30'))}${sel('الطابعة', 'lmode', [['win', 'طابعة ملصقات (نافذة ويندوز)'], ...(pref.get('printer') && !printOff() ? [['raw', 'طابعة الوصل الحرارية']] : [])], pref.get('lmode', 'win'))}</div>`,
    onOk: async m => {
      pref.set('label', val(m.el, 'label')); pref.set('lmode', val(m.el, 'lmode'));
      const all = items.flatMap((p, i) => { const n = int(val(m.el, 'n' + i), 'عدد الملصقات'); if (n < 0 || n > 500) throw 'عدد الملصقات بين 0 و500'; return Array(n).fill(p); });
      if (!all.length) throw 'حدد عدد الملصقات';
      if (all.length > 2000) throw 'اطبع 2000 ملصق كحد أقصى في المرة الواحدة';
      if (val(m.el, 'lmode') === 'raw') { const seen = new Map(), data = []; let width; for (const p of all) { if (!seen.has(p)) { const cv = labelCanvas(p); width = cv.width; seen.set(p, dots(cv)); } for (const b of seen.get(p)) data.push(b); } await printDots(width, data); return toast('أُرسلت الملصقات'); }
      const { w, l } = labelSize(); await printPage(all.map(labelHtml).join(''), `size:${w}mm ${l}mm;margin:0`);
    },
  });
}
