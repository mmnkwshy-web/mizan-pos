'use strict';
// ---- الطباعة: فاتورة A5 أو A4 عبر ويندوز، وإيصال حراري (مباشر أو عبر ويندوز) ----
const lineText = i => i.name + (i.kind === 'balance' ? ` (${amt(i.amount)})` : '');
const lineSub = i => [i.serial, i.note].filter(Boolean).join(' | ');

async function printPage(html, css) {
  const root = $('#print');
  root.innerHTML = `<style>@page{${css}}</style>${html}`;
  await Promise.all($$('img', root).map(i => i.decode().catch(() => 0)));
  window.print();
}

function printInvoice(v) {
  const s = S.settings;
  const paper = s.invoice_paper === 'A4' ? 'A4' : 'A5';
  return printPage(`<div class="inv"><div class="hd">${s.logo ? `<img src="${h(s.logo)}">` : ''}<div><h1>${h(s.shop_name)}</h1><div>${[h(s.shop_address), phone(s.shop_phone)].filter(Boolean).join(' | ')}</div></div></div>
   <div class="mt"><div>رقم الفاتورة: <b>${v.id}</b></div><div>التاريخ: ${D(v.paid_at || v.created_at)}</div><div>الزبون: <b>${h(v.customer || 'زبون نقدي')}</b> ${phone(v.customer_phone)}</div><div>البائع: ${h(v.seller)}</div>${v.status === 'pending' ? '<div><b>غير مدفوعة</b></div>' : ''}</div>
   <table><thead><tr class="gap"><td colspan="5"></td></tr><tr><th>#</th><th>المادة</th><th>العدد</th><th>السعر</th><th>المجموع</th></tr></thead>
   <tbody>${v.items.map((i, n) => `<tr><td>${n + 1}</td><td><b>${h(lineText(i))}</b>${lineSub(i) ? `<br><small>${h(lineSub(i))}</small>` : ''}</td><td>${N(i.qty)}</td><td>${M(i.price)}</td><td>${M(i.price * i.qty)}</td></tr>`).join('')}</tbody>
   <tfoot><tr class="gap"><td colspan="5"></td></tr></tfoot></table>
   <div class="sum">${v.discount ? `<div><span>المجموع</span><span>${M(v.subtotal)}</span></div><div><span>الخصم</span><span>${M(v.discount)}</span></div>` : ''}<div class="g"><span>الإجمالي</span><span>${M(v.total)}</span></div>${v.returned_total ? `<div><span>المرتجع</span><span>${M(v.returned_total)}</span></div>` : ''}</div>
   <div class="ft">${h(s.footer)}</div></div>`, `size:${paper};margin:0`);
}

/** يرسم الإيصال بعرض الطابعة: 384 نقطة لورق 58 مم، و576 لورق 80 مم */
async function drawReceipt(v) {
  const s = S.settings, W = s.receipt_width === '58' ? 384 : 576, small = W < 500;
  const fs = small ? 20 : 25, pad = 6;
  const c = document.createElement('canvas');
  c.width = W; c.height = 900 + v.items.length * 300 + (s.footer || '').length * 4;
  const g = c.getContext('2d');
  g.fillStyle = '#fff'; g.fillRect(0, 0, W, c.height); g.fillStyle = '#000'; g.textBaseline = 'top';
  let y = 8;
  const font = (z, b) => { g.font = `${b ? '700' : '500'} ${z}px "Segoe UI",Tahoma,"DejaVu Sans",sans-serif`; };
  const put = (t, x, al, dir = 'rtl') => { g.direction = dir; g.textAlign = al; g.fillText(t, x, y); };
  const wrap = (t, w) => { const out = []; let l = ''; for (let word of String(t).split(/[ \n\t]+/)) { while (g.measureText(word).width > w && word.length > 1) { let n = word.length - 1; while (n > 1 && g.measureText(word.slice(0, n)).width > w) n--; if (l) { out.push(l); l = ''; } out.push(word.slice(0, n)); word = word.slice(n); } const k = l ? l + ' ' + word : word; if (g.measureText(k).width > w && l) { out.push(l); l = word; } else l = k; } if (l) out.push(l); return out; };
  const center = (t, z, b) => { font(z, b); for (const l of wrap(t, W - 2 * pad)) { put(l, W / 2, 'center'); y += z * 1.4; } };
  const pair = (a, b, z = fs, bold) => { font(z, bold); put(a, W - pad, 'right'); put(b, pad, 'left', 'ltr'); y += z * 1.45; };
  const rule = () => { y += 6; g.fillRect(0, y, W, 2); y += 10; };
  const cash = n => `${amt(n)}`;
  if (s.logo) {
    const im = new Image(); im.src = s.logo;
    if (await im.decode().then(() => 1, () => 0)) { const k = Math.min(W * .5 / im.width, 130 / im.height); g.drawImage(im, (W - im.width * k) / 2, y, im.width * k, im.height * k); y += im.height * k + 8; }
  }
  center(s.shop_name || '', fs * 1.5, true);
  if (s.shop_address) center(s.shop_address, fs * .9);
  if (s.shop_phone) center('\u2066' + s.shop_phone.replace(/ /g, '\u00a0') + '\u2069', fs * .9);
  rule();
  pair('فاتورة رقم', String(v.id), fs, true);
  pair('التاريخ', (v.paid_at || v.created_at).slice(0, 16));
  pair('البائع', v.seller);
  if (v.customer) pair('الزبون', v.customer);
  rule();
  for (const i of v.items) {
    font(fs, true);
    for (const l of wrap(lineText(i), W - 2 * pad)) { put(l, W - pad, 'right'); y += fs * 1.35; }
    if (lineSub(i)) { font(fs * .85); for (const l of wrap(lineSub(i), W - 2 * pad)) { put(l, W - pad, 'right'); y += fs * 1.2; } }
    pair(`${i.qty} × ${cash(i.price)}`, cash(i.qty * i.price));
  }
  rule();
  if (v.discount) { pair('المجموع', cash(v.subtotal)); pair('الخصم', cash(v.discount)); }
  pair(`الإجمالي (${s.currency})`, cash(v.total), fs * 1.3, true);
  if (v.status === 'paid' && v.method === 'cash' && v.received > v.total) { pair('المستلم', cash(v.received)); pair('الباقي', cash(v.received - v.total)); }
  if (v.returned_total) pair('المرتجع', cash(v.returned_total));
  if (v.status === 'pending') center('غير مدفوعة', fs * 1.2, true);
  rule();
  if (s.footer) center(s.footer, fs);
  const out = document.createElement('canvas');
  out.width = W; out.height = Math.ceil(y + 14);
  out.getContext('2d').drawImage(c, 0, 0);
  return out;
}

/** صورة الإيصال إلى أوامر ESC/POS */
function escpos(cv, drawer) {
  const W = cv.width / 8, H = cv.height, px = cv.getContext('2d').getImageData(0, 0, cv.width, H).data;
  const out = [0x1b, 0x40];
  if (drawer) out.push(0x1b, 0x70, 0, 25, 250);
  for (let top = 0; top < H; top += 128) {
    const n = Math.min(128, H - top);
    out.push(0x1d, 0x76, 0x30, 0, W & 255, W >> 8, n & 255, n >> 8);
    for (let y = top; y < top + n; y++) for (let x = 0; x < W; x++) {
      let b = 0;
      for (let k = 0; k < 8; k++) { const i = (y * cv.width + x * 8 + k) * 4; if (px[i] * .3 + px[i + 1] * .59 + px[i + 2] * .11 < 150) b |= 128 >> k; }
      out.push(b);
    }
  }
  out.push(0x1b, 0x64, 3, 0x1d, 0x56, 66, 0);
  return out;
}

async function printReceipt(v, drawer) {
  const s = S.settings, cv = await drawReceipt(v);
  if (s.receipt_mode === 'direct') {
    if (!s.receipt_printer) throw 'اختر طابعة الإيصالات من الإعدادات';
    await native('print_raw', { printer: s.receipt_printer, data: escpos(cv, drawer && s.open_drawer === '1') });
    return toast('أُرسل الإيصال للطابعة');
  }
  const mm = s.receipt_width === '58' ? 58 : 80, inner = mm === 58 ? 48 : 72;
  return printPage(`<div class="rc" style="width:${inner}mm;margin:0 auto"><img src="${cv.toDataURL()}"></div>`, `size:${mm}mm ${Math.ceil(cv.height / cv.width * inner) + 6}mm;margin:0`);
}
