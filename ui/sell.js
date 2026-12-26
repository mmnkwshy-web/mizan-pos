'use strict';
// ---- نقطة البيع ونقطة بيع الخطوط ----
PAGES.pos = el => posPage(el, false);
PAGES.lines_pos = el => posPage(el, true);

async function posPage(el, lines) {
  const cart = S.carts[lines] = S.carts[lines] || [];
  let D = {}, shown = 48, hits = [];
  el.innerHTML = `<div id="bal"></div><div class="income-banner"><div><div class="sm" style="color:#a9c0b3">صندوق مبيعاتك المحاسَبة اليوم (${h(S.me.name)})</div><div class="sm" style="color:#e6c65c">⏳ بانتظار الكاشير حالياً: <strong data-live="mine">0</strong></div></div>
    <div class="row"><div class="inc-pill">المبيعات: <strong style="color:#7fd6a0" data-live="main"></strong></div><div class="inc-pill">الدولار: <strong style="color:#e6c65c" data-live="usd"></strong></div><div class="inc-pill">الفواتير: <strong data-live="count"></strong></div></div></div>
    <div class="pos-layout"><div><div class="card row" style="padding:10px;margin-bottom:12px"><input type="text" id="q" class="grow" autocomplete="off" placeholder="${lines ? '🔍 امسح السيريال أو الباركود أو اكتب الاسم...' : '🔍 ابحث بالاسم أو امسح الباركود... (F2)'}"><select id="dep" class="grow"></select></div>
    <div class="products-grid" id="grid"></div><div id="info" class="muted sm" style="text-align:center;margin-top:10px"></div><div style="text-align:center"><button class="btn-secondary" id="more" style="margin-top:10px">عرض المزيد ▼</button></div></div>
    <div class="cart-card" id="cart"></div></div>`;
  const q = $('#q', el), dep = $('#dep', el);
  const freeOf = id => (D.products.find(p => p.id === id) || {}).free || 0;
  const inCart = id => cart.reduce((a, x) => a + (x.id === id ? x.qty : 0), 0);
  const has = s => cart.some(x => x.serial && x.serial.toLowerCase() === s.toLowerCase());
  const serialsOf = id => D.serials.filter(s => s.product_id === id && !has(s.serial));

  const load = async () => {
    D = await call('pos', { lines });
    dep.innerHTML = opt([['', 'كل الأقسام'], ...D.departments.map(d => [d.id, d.name])], dep.value);
    $('#bal', el).innerHTML = D.cards && D.cards.length ? `<div class="card row" style="padding:12px 16px"><div class="sp"><strong>💳 بطاقات الرصيد</strong><div class="sm muted">${D.cards.map(c => `${h(c.name)}: ${M(c.balance, c.cur)}`).join(' | ')}</div></div><button class="btn-success" id="sb">💳 بيع رصيد</button></div>` : '';
    if ($('#sb', el)) $('#sb', el).onclick = () => balanceDialog(D.cards, reload);
    draw();
  };
  const reload = async () => { await load(); await pulse(); };
  const draw = () => {
    const k = digits(q.value).toLowerCase();
    hits = D.products.filter(p => (!dep.value || p.dept === +dep.value) && (!k || p.name.toLowerCase().includes(k) || p.barcode.toLowerCase().includes(k) || (lines && D.serials.some(s => s.product_id === p.id && s.serial.toLowerCase().includes(k)))));
    const list = hits.slice(0, shown);
    $('#grid', el).innerHTML = list.map(p => { const tiers = p.prices ? [{ label: 'الأساسي', price: p.sell }, ...p.prices.map(x => ({ label: x.label || 'سعر آخر', price: x.price }))] : null; return `<div class="prod-card" data-id="${p.id}">${p.img ? `<img class="prod-img" alt="" data-img="${p.id}:${p.img}">` : ''}<div class="row" style="justify-content:space-between">${badge(h(p.department))}<span class="sm grn"><b>المتاح: ${N(p.free)}</b></span></div><div class="prod-name">${h(p.name)}</div><div class="sm muted num" style="text-align:right">${h(p.barcode)}</div>
      ${tiers ? `<select aria-label="السعر">${tiers.map((t, i) => `<option value="${i}">${h(t.label)} — ${t.price ? (p.cur === 'usd' ? '$' : '') + amt(t.price, p.cur) : 0}</option>`).join('')}</select>` : ''}<div class="prod-price">${M(p.sell, p.cur)}</div>
      ${lines ? '<button data-a="pick">🔢 اختيار سيريال</button>' : '<div class="card-actions"><button data-a="add">➕ سلة</button><button class="btn-success" data-a="direct">⚡ بيع مباشر</button></div>'}</div>`; }).join('') || `<div class="empty" style="grid-column:1/-1">${D.products.length ? 'لا توجد مواد مطابقة.' : lines ? 'لا توجد خطوط متوفرة. أضفها من «مخزن الخطوط».' : 'لا توجد مواد متوفرة. أضفها من «إدارة المواد».'}</div>`;
    $('#info', el).textContent = hits.length ? `عرض ${list.length} من ${hits.length} مادة` : ''; $('#more', el).hidden = hits.length <= shown;
    run(() => loadImages($('#grid', el)));
  };
  /** المادة بالسعر المختار من البطاقة */
  const picked = id => { const p = D.products.find(x => x.id === id), s = $(`.prod-card[data-id="${id}"] select`, el), i = s ? +s.value : 0; const t = i ? p.prices[i - 1] : null; return { id, name: p.name, cur: p.cur, label: t ? t.label || 'سعر آخر' : '', list: t ? t.price : p.sell, price: t ? t.price : p.sell, qty: 1 }; };
  const add = it => {
    if (inCart(it.id) >= freeOf(it.id)) throw 'لا توجد كمية إضافية متاحة في المخزن.';
    const e = cart.find(x => x.id === it.id && x.list === it.list && x.price === it.price && !x.serial);
    if (e) e.qty++; else cart.push(it); drawCart();
  };
  const addSerial = s => { if (has(s.serial)) throw 'هذا السيريال في السلة'; cart.push({ ...picked(s.product_id), serial: s.serial }); drawCart(); };
  const pick = id => modal({
    title: `🔢 اختيار السيريال — ${D.products.find(p => p.id === id).name}`, wide: true, body: `${inp('q', '', 'dir="ltr" placeholder="🔍 امسح السيريال أو اكتب جزءاً منه..."')}<div id="i" class="sm muted" style="margin-bottom:6px"></div><div class="serials"></div>`, extra: '<button type="button" class="btn-success" data-x style="flex:1">تم</button>',
    onOpen: m => {
      const i = $('[name=q]', m.el); let list = [];
      const show = () => { const k = digits(i.value).toLowerCase(), all = serialsOf(id); list = all.filter(s => s.serial.toLowerCase().includes(k)); $('#i', m.el).textContent = `المتوفر: ${all.length}${k ? ` — المطابق: ${list.length}` : ''}${list.length > 150 ? ' (يُعرض أول 150)' : ''}`; $('.serials', m.el).innerHTML = list.slice(0, 150).map((s, n) => `<button type="button" class="btn-secondary" data-n="${n}">${h(s.serial)}</button>`).join('') || '<div class="empty" style="grid-column:1/-1">لا توجد سيريالات مطابقة.</div>'; };
      show(); i.oninput = show; on(m.el, 'click', '[data-n]', b => run(() => { addSerial(list[+b.dataset.n]); show(); }));
      enter(i, () => run(() => { const k = digits(i.value).toLowerCase(); if (!k) return; const s = list.find(x => x.serial.toLowerCase() === k) || (list.length === 1 && list[0]); if (!s) { beep('bad'); throw 'لا يوجد سيريال مطابق'; } addSerial(s); beep(); i.value = ''; show(); }));
    },
  });
  const sums = l => l.reduce((a, x) => (a[x.cur] += x.price * x.qty, a), { main: 0, usd: 0 });
  const drawCart = () => {
    const t = sums(cart), c = $('#cart', el);
    c.innerHTML = `<div class="row" style="justify-content:space-between;margin-bottom:8px"><strong>🛒 السلة (${cart.reduce((a, x) => a + x.qty, 0)})</strong><button data-c="clear" class="lnk red sm" ${cart.length ? '' : 'hidden'}>تفريغ</button></div><div class="cart-items">${cart.map((x, i) => `<div class="cart-item" data-i="${i}"><div class="row" style="flex-wrap:nowrap"><b class="sp" style="min-width:0">${h(x.name)}</b>${x.serial ? '<button class="qty-btn" data-c="del" aria-label="حذف">✕</button>' : `<button class="qty-btn" data-c="dec" aria-label="إنقاص">-</button><strong>${x.qty}</strong><button class="qty-btn" data-c="inc" aria-label="زيادة">+</button>`}</div>
      <div class="row sm" style="justify-content:space-between;margin-top:4px"><span>السعر: <input type="text" inputmode="decimal" value="${plain(x.price, x.cur)}" aria-label="السعر"></span><strong>${M(x.price * x.qty, x.cur)}</strong></div><div class="sm">${x.serial ? `<b class="num grn">SN: ${h(x.serial)}</b> ` : ''}${x.label ? `<span class="gld">${h(x.label)}</span> ` : ''}${x.price < x.list ? badge('تخفيض', 'r') : ''}</div></div>`).join('') || '<div class="empty sm">السلة فارغة</div>'}</div>
      <div class="sum sm"><div><span>المجموع:</span><strong class="grn">${M(t.main)}</strong></div><div><span>الدولار:</span><strong>${M(t.usd, 'usd')}</strong></div></div><button class="btn-success" data-c="go" style="width:100%" ${cart.length ? '' : 'disabled'}>✅ تأكيد الطلب${lines ? '' : ' (F9)'}</button>`;
    const b = $('.cart-items', c); b.scrollTop = b.scrollHeight;
  };
  const confirm = direct => {
    const items = direct ? [direct] : cart, pays = [['cash', 'استلام من المتجر'], ['delivery', 'توصيل'], ['credit', '💳 دين (آجل)']], id = rid();
    modal({
      title: direct ? '⚡ بيع مباشر — إرسال للكاشير' : '🧾 تأكيد السلة وإرسالها للكاشير', ok: '📤 إرسال للكاشير الآن',
      body: `${direct ? `<div class="sum"><b>${h(direct.name)}</b>${fld(`الكمية المطلوبة (المتاح: ${freeOf(direct.id)})`, inp('qty', 1, 'inputmode="numeric"'))}${fld('سعر المفرد <span class="muted">(يمكن تخفيضه فقط)</span>', inp('price', plain(direct.price, direct.cur), 'inputmode="decimal"'))}</div>` : ''}<div class="sum"><div><span>المجموع:</span><strong class="grn" id="tm"></strong></div><div><span>المجموع بالدولار:</span><strong id="tu"></strong></div></div>
        ${fld('اسم الزبون', inp('customer', '', 'list="cl" placeholder="زبون نقدي"'))}<datalist id="cl">${[...new Set(D.customers.map(c => c.name))].map(c => `<option value="${h(c)}">`).join('')}</datalist>${fld('رقم الهاتف (اختياري)', inp('phone', '', LTR + ' placeholder="07..."'))}${fld('طريقة الاستلام', sel('method', pays))}<div id="dl" hidden>${fld('عنوان التوصيل', inp('location', '', 'placeholder="المحافظة / الحي"'))}${fld('أجور التوصيل', inp('delivery', '0', 'inputmode="decimal"'))}</div>${fld('ملاحظات للكاشير (اختياري)', inp('notes'))}`,
      onOpen: m => {
        const up = m.up = () => { try { if (direct) { direct.qty = toInt(val(m.el, 'qty')); direct.price = toMoney(val(m.el, 'price'), direct.cur); } const t = sums(items), dv = val(m.el, 'method') === 'delivery'; $('#dl', m.el).hidden = !dv; $('#tm', m.el).innerHTML = M(t.main + (dv ? toMoney(val(m.el, 'delivery')) : 0)); $('#tu', m.el).innerHTML = M(t.usd, 'usd'); } catch { } };
        $('form', m.el).addEventListener('input', up); up();
        $('[name=customer]', m.el).addEventListener('input', e => { const c = D.customers.find(c => c.name === e.target.value.trim()); if (c) { $('[name=phone]', m.el).value = c.phone; $('[name=location]', m.el).value = c.location; } });
      },
      onOk: async m => {
        if (direct) { direct.qty = toInt(val(m.el, 'qty')); direct.price = toMoney(val(m.el, 'price'), direct.cur); if (direct.qty < 1) throw 'الكمية غير صالحة.'; if (direct.price > direct.list) throw 'السعر غير صالح. يمكنك التخفيض فقط عن السعر الأصلي.'; }
        const method = val(m.el, 'method');
        const r = await call('checkout', { rid: id, customer: val(m.el, 'customer'), phone: digits(val(m.el, 'phone')), method, location: val(m.el, 'location'), delivery: method === 'delivery' ? toMoney(val(m.el, 'delivery')) : 0, notes: val(m.el, 'notes'), items: items.map(x => ({ id: x.id, qty: x.qty, price: x.price, list: x.list, serial: x.serial || '' })) });
        toast(`أُرسلت الفاتورة ${r.number} إلى الكاشير. سيصلك إشعار فور تأكيد الدفع.`);
        if (!direct) { cart.length = 0; drawCart(); } q.value = ''; await reload();
      },
    });
  };
  on($('#cart', el), 'click', '[data-c]', b => run(() => {
    const i = +(b.closest('.cart-item') || { dataset: {} }).dataset.i, x = cart[i];
    ({ clear: () => { cart.length = 0; }, del: () => cart.splice(i, 1), dec: () => { if (--x.qty < 1) cart.splice(i, 1); }, inc: () => { if (inCart(x.id) >= freeOf(x.id)) throw 'لا توجد كمية إضافية متاحة في المخزن.'; x.qty++; }, go: () => confirm() })[b.dataset.c]();
    if (b.dataset.c !== 'go') drawCart();
  }));
  on($('#cart', el), 'change', 'input', t => run(() => { const x = cart[+t.closest('.cart-item').dataset.i]; try { const v = toMoney(t.value, x.cur); if (v > x.list) throw 'لا يمكن رفع السعر. يمكنك التخفيض فقط.'; x.price = v; } finally { drawCart(); } }));
  on($('#grid', el), 'click', '[data-a]', b => run(() => { const id = +b.closest('.prod-card').dataset.id; ({ add: () => add(picked(id)), direct: () => confirm(picked(id)), pick: () => pick(id) })[b.dataset.a](); }));
  on($('#grid', el), 'change', 'select', s => { const p = picked(+s.closest('.prod-card').dataset.id); $('.prod-price', s.closest('.prod-card')).innerHTML = M(p.price, p.cur); });
  $('#more', el).onclick = () => { shown += 48; draw(); };
  dep.onchange = () => { shown = 48; draw(); }; q.addEventListener('input', debounce(() => { shown = 48; draw(); }, 120));
  enter(q, () => run(() => {
    const k = digits(q.value).toLowerCase(); if (!k) return;
    const s = lines && D.serials.find(x => x.serial.toLowerCase() === k);
    if (s) { addSerial(s); q.value = ''; draw(); return beep(); }
    draw(); const p = hits.find(x => x.barcode.toLowerCase() === k) || (hits.length === 1 && hits[0]);
    if (!p) { beep('bad'); q.select(); throw hits.length ? 'اختر المادة من القائمة' : 'لا توجد مادة متوفرة بهذا الباركود'; }
    if (lines) pick(p.id); else add(picked(p.id)); q.value = ''; draw(); beep();
  }));
  el.refresh = load; el.keys = e => { if (e.key === 'F2') { e.preventDefault(); q.focus(); q.select(); } else if (e.key === 'F9' && cart.length) { e.preventDefault(); confirm(); } else if (e.key.length === 1 && !e.ctrlKey && !e.altKey && !/INPUT|SELECT|TEXTAREA/.test(document.activeElement.tagName)) q.focus(); };
  el.first = q; await load(); drawCart();
}

function balanceDialog(cards, done) {
  const id = rid(), profit = (c, a) => c.markup_type === 'fixed' ? c.markup : Math.floor((a * c.markup + 5000) / 10000);
  modal({
    title: '💳 بيع رصيد', ok: 'إرسال إلى الكاشير', body: `${fld('البطاقة', sel('card', cards.map(c => [c.id, c.name])))}<div id="w" class="grn" style="margin:-6px 0 10px"></div>${fld('مبلغ الرصيد المراد بيعه', inp('amount', '', 'inputmode="decimal" autofocus'))}<div class="sum" id="s"></div>${fld('اسم الزبون (اختياري)', inp('customer', '', 'placeholder="زبون نقدي"'))}${fld('رقم الهاتف (اختياري)', inp('phone', '', LTR))}${fld('ملاحظة (مطلوبة)', inp('note', '', 'placeholder="مثال: شحن رقم 0770xxxxxxx"'))}`,
    onOpen: m => { const up = () => { const c = m.card = cards.find(c => c.id === +val(m.el, 'card')); let a = 0; try { a = toMoney(val(m.el, 'amount'), c.cur); } catch { } const p = a ? profit(c, a) : 0; $('#w', m.el).innerHTML = `رصيدك: <b>${M(c.balance, c.cur)}</b>`; $('#s', m.el).innerHTML = `<div><span>قيمة الرصيد</span><span>${M(a, c.cur)}</span></div><div><span>الربح</span><span>${M(p, c.cur)}</span></div><div class="t"><span>المطلوب من الزبون</span><span>${M(a + p, c.cur)}</span></div>`; }; $('form', m.el).addEventListener('input', up); up(); },
    onOk: async m => { const r = await call('sell_balance', { rid: id, id: m.card.id, amount: toMoney(val(m.el, 'amount'), m.card.cur), customer: val(m.el, 'customer'), phone: digits(val(m.el, 'phone')), note: val(m.el, 'note') }); toast(`أُرسل بيع الرصيد إلى الكاشير. المطلوب من الزبون: ${r.cur === 'usd' ? '$' : ''}${amt(r.price, r.cur)}`); await done(); },
  });
}

// ---- عرض فاتورة ----
async function invoiceDialog(id) {
  const v = await run(() => call('invoice', { id })); if (!v) return;
  const st = { paid: badge('مدفوعة'), debt: badge('دين', 'g'), pending: badge('بانتظار الكاشير', 'g'), cancelled: badge('ملغاة', 'r') };
  modal({
    title: `فاتورة ${v.number}`, wide: true, extra: v.status === 'cancelled' ? '' : printButtons, onOpen: m => bindPrint(m.el, v),
    body: `<div class="row" style="margin-bottom:10px">${st[v.status]}<span>الزبون: <b>${h(v.customer)}</b> ${v.phone ? X(v.phone) : ''}</span><span class="muted">البائع: ${h(v.seller)}</span>${v.cashier ? `<span class="muted">الكاشير: ${h(v.cashier)}</span>` : ''}<span class="muted">${T(v.paid_at || v.at)}</span></div>
      ${table(['المادة', 'الكمية', 'سعر المفرد', 'المجموع'], v.items.map(i => tr([`<b>${h(itemName(i))}</b>${i.serial ? `<div class="sm muted sel num">SN: ${h(i.serial)}</div>` : ''}`, N(i.qty) + (i.returned ? ' ' + badge(`أُرجع ${i.returned}`, 'r') : ''), M(i.price, i.cur) + (i.price < i.list ? ' ' + badge('تخفيض', 'r') : ''), `<b>${M(i.price * i.qty, i.cur)}</b>`])))}
      <div class="sum" style="margin-top:12px">${v.delivery ? `<div><span>أجور التوصيل</span><b>${M(v.delivery)}</b></div>` : ''}<div class="t"><span>الإجمالي</span><b>${MM(v.main, v.usd)}</b></div>${v.received != null ? `<div><span>المستلم</span><b>${M(v.received)}</b></div>` : ''}${v.refunds.length ? `<div class="red"><span>المرتجع</span><b>${v.refunds.map(r => M(r.amount, r.cur)).join(' + ')}</b></div>` : ''}</div>${v.notes ? `<p>ملاحظات: ${h(v.notes)}</p>` : ''}${v.cashier_note ? `<p>ملاحظة الكاشير: ${h(v.cashier_note)}</p>` : ''}${v.edit_log ? `<p class="sm muted" style="white-space:pre-line">${h(v.edit_log)}</p>` : ''}`,
  });
}
