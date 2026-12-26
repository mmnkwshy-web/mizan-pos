'use strict';
// ---- الطباعة: فاتورة A5، إيصال حراري (مباشر أو عبر ويندوز)، تقارير، ملصقات ----
const itemSub = i => [i.serial && 'SN: ' + i.serial, i.imei && 'IMEI: ' + i.imei].filter(Boolean).join(' | ');
const itemName = i => i.name + (i.face ? ` — رصيد ${i.cur === 'usd' ? '$' : ''}${amt(i.face, i.cur)}` : '');
const place = v => v.method === 'delivery' ? v.location || 'توصيل' : 'استلام من المتجر';

async function printPage(html, page) {
  const root = $('#print'); root.innerHTML = `<style>@page{${page}}</style>${html}`;
  await Promise.all($$('img', root).map(i => i.decode().catch(() => 0)));
  window.print();
}
const printHead = () => { const s = S.settings; return `<div class="hd"><div><h1>${h(s.store_name)}</h1><div>${h(s.store_subtitle)}</div><div>${[h(s.store_address), s.store_phone && X(s.store_phone)].filter(Boolean).join(' | ')}</div></div>${s.logo ? `<img src="${h(s.logo)}">` : ''}</div>`; };
/** تقرير A4 من محتوى جاهز */
const printReport = (title, html) => printPage(`<div class="rep"><h1>${h(S.settings.store_name)} — ${h(title)}</h1>${html}</div>`, 'size:A4;margin:0');

function printInvoice(v) {
  const left = i => i.qty - i.returned;
  return printPage(`<div class="inv">${printHead()}<div class="mt"><div><b>رقم الفاتورة:</b> ${X(v.number)}</div><div><b>التاريخ والوقت:</b> ${T(v.paid_at || v.at)}</div><div><b>الزبون:</b> ${h(v.customer)}</div><div><b>البائع:</b> ${h(v.seller)}</div><div><b>الهاتف:</b> ${X(v.phone)}</div><div><b>العنوان:</b> ${h(place(v))}</div>${v.status === 'debt' ? '<div><b>بيع آجل (دين)</b></div>' : v.status === 'pending' ? '<div><b>غير مدفوعة</b></div>' : ''}</div>
    <table><thead><tr><th>#</th><th>المادة</th><th>الكمية</th><th>سعر المفرد</th><th>المجموع</th></tr></thead><tbody>${v.items.filter(i => left(i) > 0).map((i, n) => tr([n + 1, h(itemName(i)) + (itemSub(i) ? `<br><small>${X(itemSub(i))}</small>` : ''), N(left(i)), M(i.price, i.cur), `<b>${M(i.price * left(i), i.cur)}</b>`])).join('')}</tbody></table>
    <div class="tt">${(v.refunds || []).length ? `<div>المرتجع: <b>${v.refunds.map(r => M(r.amount, r.cur)).join(' + ')}</b></div>` : ''}${allBack(v) ? '<div><b>فاتورة مرتجعة بالكامل</b></div>' : ''}${v.delivery ? `<div>أجور التوصيل: <b>${M(v.delivery)}</b></div>` : ''}${net(v).main || !net(v).usd ? `<div>الإجمالي: <b>${M(net(v).main)}</b></div>` : ''}${net(v).usd ? `<div>الإجمالي بالدولار: <b>${M(net(v).usd, 'usd')}</b></div>` : ''}</div>
    ${v.notes ? `<div>ملاحظات: ${h(v.notes)}</div>` : ''}<div class="ft">${h(S.settings.footer_note)}</div></div>`, 'size:A5;margin:0');
}
/** أُرجعت كل موادها */
const allBack = v => v.items.length > 0 && v.items.every(i => i.returned >= i.qty);
/** صافي الفاتورة بعد المرتجعات */
function net(v) { const o = { main: v.main, usd: v.usd }; for (const r of v.refunds || []) o[r.cur] -= r.amount; return o; }

function printPurchase(p, archive) {
  return printPage(`<div class="inv">${printHead()}<h2 style="text-align:center;margin:0 0 6px;font-size:16px">${archive ? 'سجل شراء (أرشيف)' : 'وصل استلام بضاعة (شراء)'}${p.status === 'active' ? '' : ' — ملغاة'}</h2><div class="mt"><div>الرقم: <b>${X(p.number)}</b></div><div>التاريخ: <b>${archive ? X(p.day) : T(p.at)}</b></div><div>البائع: <b>${h(p.seller)}</b></div><div>الهاتف: ${X(p.phone)}</div>${p.id_no ? `<div>رقم الهوية: ${X(p.id_no)}</div>` : ''}<div>المستلم: ${h(p.user)}</div></div>
    <table><thead><tr><th>#</th><th>المادة</th><th>الحالة</th><th>الكمية</th><th>سعر القطعة</th><th>المجموع</th></tr></thead><tbody>${p.items.map((i, n) => tr([n + 1, h(i.name) + (i.imei ? `<br><small>${X('IMEI: ' + i.imei)}</small>` : ''), i.used ? 'مستعمل' : 'جديد', N(i.qty), M(i.cost, i.cur), `<b>${M(i.cost * i.qty, i.cur)}</b>`])).join('')}</tbody></table>
    ${p.items.filter(i => i.serials).map(i => `<div class="sns"><b>سيريالات ${h(i.name)} (${i.qty}):</b><div>${i.serials.split('\n').map(s => `<span>${h(s)}</span>`).join('')}</div></div>`).join('')}<div class="tt">الإجمالي: <b>${MM(p.main, p.usd)}</b></div>${p.notes ? `<div>ملاحظات: ${h(p.notes)}</div>` : ''}<div class="sg"><div>توقيع البائع</div><div>توقيع المستلم</div></div></div>`, 'size:A5;margin:0');
}

/** يرسم الإيصال بعرض الطابعة: 384 نقطة لورق 58 مم، و576 لورق 80 مم */
async function drawReceipt(v) {
  const s = S.settings, W = pref.get('width', '80') === '58' ? 384 : 576, fs = W < 500 ? 20 : 25, pad = 6;
  const c = document.createElement('canvas'); c.width = W; c.height = 1100 + v.items.length * 320 + (s.footer_note || '').length * 6 + (v.notes || '').length * 8;
  const g = c.getContext('2d'); g.fillStyle = '#fff'; g.fillRect(0, 0, W, c.height); g.fillStyle = '#000'; g.textBaseline = 'top';
  let y = 8;
  const font = (z, b) => { g.font = `${b ? '700' : '500'} ${z}px "Segoe UI",Tahoma,"DejaVu Sans",sans-serif`; };
  const put = (t, x, al, dir = 'rtl') => { g.direction = dir; g.textAlign = al; g.fillText(t, x, y); };
  const wrap = (t, w) => { const out = []; let l = ''; for (let word of String(t).split(/[ \n\t]+/)) { while (g.measureText(word).width > w && word.length > 1) { let n = word.length - 1; while (n > 1 && g.measureText(word.slice(0, n)).width > w) n--; if (l) { out.push(l); l = ''; } out.push(word.slice(0, n)); word = word.slice(n); } const k = l ? l + ' ' + word : word; if (g.measureText(k).width > w && l) { out.push(l); l = word; } else l = k; } if (l) out.push(l); return out; };
  const center = (t, z, b) => { font(z, b); for (const l of wrap(t, W - 2 * pad)) { put(l, W / 2, 'center'); y += z * 1.4; } };
  const right = (t, z, b) => { font(z, b); for (const l of wrap(t, W - 2 * pad)) { put(l, W - pad, 'right'); y += z * 1.35; } };
  const pair = (a, b, z = fs, bold) => { font(z, bold); put(a, W - pad, 'right'); put(b, pad, 'left', 'ltr'); y += z * 1.45; };
  const rule = () => { y += 6; g.fillRect(0, y, W, 2); y += 10; };
  const cash = (n, cu) => cu === 'usd' ? '$' + amt(n, 'usd') : amt(n), time = v.paid_at || v.at, hr = +time.slice(11, 13);
  if (s.logo) { const im = new Image(); im.src = s.logo; if (await im.decode().then(() => 1, () => 0)) { const k = Math.min(W * .5 / im.width, 130 / im.height); g.drawImage(im, (W - im.width * k) / 2, y, im.width * k, im.height * k); y += im.height * k + 8; } }
  center(s.store_name || '', fs * 1.5, true);
  if (s.store_subtitle) center(s.store_subtitle, fs * .85);
  if (s.store_address) center(s.store_address, fs * .9);
  if (s.store_phone) center('\u2066' + s.store_phone.replace(/ /g, '\u00a0') + '\u2069', fs * .9);
  rule();
  font(fs, true); put(v.number, W / 2, 'center', 'ltr'); y += fs * 1.45;
  pair('التاريخ', time.slice(0, 10)); font(fs); y -= 0; pair('الوقت', `${String(hr % 12 || 12).padStart(2, '0')}:${time.slice(14, 16)} ${hr < 12 ? 'AM' : 'PM'}`);
  pair('البائع', v.seller); if (v.customer !== 'زبون نقدي') pair('الزبون', v.customer);
  if (v.method === 'delivery') right('التوصيل: ' + (v.location || ''), fs);
  rule();
  for (const i of v.items) { const q = i.qty - i.returned; if (!q) continue; right(itemName(i), fs, true); if (itemSub(i)) { font(fs * .85); put(itemSub(i), W - pad, 'right', 'ltr'); y += fs * 1.2; } pair(`${q} × ${cash(i.price, i.cur)}`, cash(q * i.price, i.cur)); }
  rule();
  const t = net(v);
  if (v.delivery) pair('أجور التوصيل', cash(v.delivery));
  if (t.main || !t.usd) pair(`الإجمالي (${s.currency})`, cash(t.main), fs * 1.3, true);
  if (t.usd) pair('الإجمالي (دولار)', cash(t.usd, 'usd'), fs * 1.3, true);
  if (v.received > v.main && !v.usd) { pair('المستلم', cash(v.received)); pair('الباقي', cash(v.received - v.main)); }
  if (allBack(v)) center('فاتورة مرتجعة بالكامل', fs * 1.1, true); else if ((v.refunds || []).length) pair('المرتجع', v.refunds.map(r => cash(r.amount, r.cur)).join(' + '));
  if (v.status === 'debt') center('بيع آجل (دين)', fs * 1.2, true);
  if (v.status === 'pending') center('غير مدفوعة', fs * 1.2, true);
  if (v.notes) right('ملاحظات: ' + v.notes, fs * .9);
  rule(); if (s.footer_note) center(s.footer_note, fs * .95);
  const out = document.createElement('canvas'); out.width = W; out.height = Math.ceil(y + 14); out.getContext('2d').drawImage(c, 0, 0); return out;
}
/** صورة الإيصال إلى أوامر ESC/POS */
function escpos(cv, drawer) {
  const W = cv.width / 8, H = cv.height, px = cv.getContext('2d').getImageData(0, 0, cv.width, H).data, out = [0x1b, 0x40];
  if (drawer) out.push(0x1b, 0x70, 0, 25, 250);
  for (let top = 0; top < H; top += 128) {
    const n = Math.min(128, H - top); out.push(0x1d, 0x76, 0x30, 0, W & 255, W >> 8, n & 255, n >> 8);
    for (let y = top; y < top + n; y++) for (let x = 0; x < W; x++) { let b = 0; for (let k = 0; k < 8; k++) { const i = (y * cv.width + x * 8 + k) * 4; if (px[i] * .3 + px[i + 1] * .59 + px[i + 2] * .11 < 150) b |= 128 >> k; } out.push(b); }
  }
  out.push(0x1b, 0x64, 3, 0x1d, 0x56, 66, 0); return out;
}
async function printReceipt(v, drawer) {
  const cv = await drawReceipt(v);
  if (pref.get('mode', 'dialog') === 'direct') {
    if (!pref.get('printer')) throw 'اختر طابعة الإيصالات من زر «إعداد الطابعة» في شاشة الكاشير';
    await native('print_raw', { printer: pref.get('printer'), data: escpos(cv, drawer && pref.get('drawer') === '1') });
    return toast('أُرسل الإيصال إلى الطابعة');
  }
  const mm = pref.get('width', '80') === '58' ? 58 : 80, inner = mm === 58 ? 48 : 72;
  return printPage(`<div style="width:${inner}mm;margin:0 auto"><img style="width:100%;display:block" src="${cv.toDataURL()}"></div>`, `size:${mm}mm ${Math.ceil(cv.height / cv.width * inner) + 6}mm;margin:0`);
}
/** ما يُطبع تلقائياً بعد الدفع حسب إعداد هذه الحاسبة */
const printDefault = (v, drawer) => pref.get('doc', 'receipt') === 'a5' ? printInvoice(v) : printReceipt(v, drawer);
const printButtons = '<button type="button" class="btn-primary" data-pr="r">🖨️ إيصال حراري</button><button type="button" class="btn-secondary" data-pr="i">🖨️ فاتورة A5</button>';
const bindPrint = (el, v) => on(el, 'click', '[data-pr]', b => run(() => b.dataset.pr === 'r' ? printReceipt(v) : printInvoice(v), b));

async function printerDialog() {
  const list = await native('printers').catch(() => []), cur = pref.get('printer'), all = list.includes(cur) || !cur ? list : [cur, ...list];
  modal({
    title: '🖨️ إعداد الطابعة على هذه الحاسبة', ok: '💾 حفظ',
    body: `${fld('المستند الذي يُطبع بعد تأكيد الدفع', sel('doc', [['receipt', 'إيصال حراري صغير'], ['a5', 'فاتورة A5']], pref.get('doc', 'receipt')))}${fld('طريقة طباعة الإيصال الحراري', sel('mode', [['dialog', 'عبر نافذة طباعة ويندوز'], ['direct', 'مباشرة بلا نافذة (ESC/POS)']], pref.get('mode', 'dialog')))}
      ${fld('عرض ورق الإيصال', sel('width', [['80', '80 مم'], ['58', '58 مم']], pref.get('width', '80')))}<div id="dr">${fld('طابعة الإيصالات', sel('printer', [['', 'اختر الطابعة'], ...all.map(p => [p, p])], cur))}${chk('drawer', 'فتح درج النقود عند تأكيد الدفع', pref.get('drawer') === '1')}</div><p class="muted sm">طابعة فاتورة A5 تختارها من نافذة الطباعة.</p>`,
    extra: '<button type="button" class="btn-secondary" id="tst">تجربة</button>',
    onOpen: m => {
      const sy = () => $('#dr', m.el).hidden = val(m.el, 'mode') !== 'direct'; $('[name=mode]', m.el).onchange = sy; sy();
      const save = m.save = () => { for (const k of ['doc', 'mode', 'width', 'printer']) pref.set(k, val(m.el, k)); pref.set('drawer', val(m.el, 'drawer') ? '1' : '0'); };
      $('#tst', m.el).onclick = e => run(async () => { save(); await printDefault({ number: 'TEST', customer: 'زبون نقدي', seller: S.me.name, at: today() + ' 12:00:00', main: toMoney('25000'), usd: 0, delivery: 0, method: 'cash', status: 'paid', items: [{ name: 'إيصال تجريبي', qty: 1, returned: 0, price: toMoney('25000'), cur: 'main' }] }, true); }, e.currentTarget);
    },
    onOk: m => { m.save(); toast('حُفظ إعداد الطابعة'); },
  });
}
