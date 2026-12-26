'use strict';
// ---- نقطة البيع ----
const lineTotal = l => l.price * l.qty;
const cartSum = () => S.cart.reduce((a, l) => a + lineTotal(l), 0);

PAGES.pos = async el => {
  el.classList.add('flush');
  let dep = 0, items = [];
  const deps = await call('departments');
  el.innerHTML = `<div class="pos"><section class="pos-l">
    <div class="find">${ic('search')}<input class="in" id="q" placeholder="امسح الباركود أو ابحث بالاسم (F2)" autocomplete="off" aria-label="بحث"></div>
    <div class="chips"><button class="chip on" data-dep="0">الكل</button>${deps.filter(d => d.products).map(d => `<button class="chip" data-dep="${d.id}">${h(d.name)}</button>`).join('')}</div>
    <div class="tiles" id="tiles"></div></section><aside class="cart" id="cart"></aside></div>`;
  const q = $('#q', el);
  const load = async () => {
    items = await call('products', { q: digits(q.value), department_id: dep });
    $('#tiles', el).innerHTML = items.length ? items.map(p => {
      const bal = p.kind === 'balance', left = bal ? p.wallet : p.qty;
      return `<button class="tile${left > 0 ? '' : ' off'}" data-id="${p.id}"><span class="nm">${h(p.name)}</span><span class="row sm">${p.kind === 'serial' ? '<span class="tag gold">أرقام</span>' : bal ? '<span class="tag gold">رصيد</span>' : ''}${p.condition === 'used' ? '<span class="tag">مستعمل</span>' : ''}</span>
      <span class="pr">${bal ? '<span class="sm mute">رصيدك</span>' : `<span>${M(p.price)}</span>`}<span class="sm ${left > 0 ? 'mute' : 'red'}">${bal ? N(left / 10 ** dec()) : left > 0 ? N(left) : 'نفد'}</span></span></button>`;
    }).join('') : `<div class="empty" style="grid-column:1/-1">${q.value ? 'لا توجد نتائج لهذا البحث' : 'لا توجد مواد بعد. أضف موادك من صفحة المخزن.'}</div>`;
  };
  const add = (p, serial) => {
    if (p.kind === 'balance') return balanceDialog(p, draw);
    if (p.kind === 'serial' && !serial) return serialDialog(p, draw);
    if (serial) {
      if (S.cart.some(l => l.serial_id === serial.id)) throw 'هذه القطعة في السلة';
      const base = serial.price ?? p.price;
      S.cart.push({ product_id: p.id, kind: p.kind, name: p.name, serial_id: serial.id, serial: serial.serial, qty: 1, price: base, base });
    } else {
      const l = S.cart.find(l => l.product_id === p.id);
      if ((l ? l.qty : 0) + 1 > p.qty) throw `الكمية المتوفرة من ${p.name} هي ${p.qty}`;
      if (l) l.qty++; else S.cart.push({ product_id: p.id, kind: p.kind, name: p.name, qty: 1, max: p.qty, price: p.price, base: p.price });
    }
    draw();
  };
  const draw = () => {
    const sum = cartSum(); if (S.discount > sum) S.discount = 0;
    const c = $('#cart', el); if (!c) return;
    c.innerHTML = `<div class="cart-h"><button class="btn s" data-a="cust">${ic('customers')}${S.customer ? h(S.customer.name) : 'زبون نقدي'}</button>${S.customer ? `<button class="btn s" data-a="nocust" aria-label="إزالة الزبون">${ic('x')}</button>` : ''}<span class="sp"></span>${S.cart.length ? '<button class="btn s dan" data-a="clear">إفراغ</button>' : ''}</div>
    <div class="lines">${S.cart.length ? S.cart.map((l, i) => `<div class="ln" data-i="${i}"><div><div class="b">${h(l.name)}</div>${l.serial ? `<div class="num sm mute">${h(l.serial)}</div>` : ''}${l.note ? `<div class="sm mute">${h(l.note)}</div>` : ''}</div>
      <button class="x" data-a="del" aria-label="حذف">${ic('x')}</button>
      <div>${l.kind === 'normal' ? `<span class="stp"><button data-a="inc" aria-label="زيادة">+</button><input class="num" data-qty value="${l.qty}" aria-label="العدد"><button data-a="dec" aria-label="إنقاص">−</button></span>` : l.kind === 'balance' ? `<span class="sm mute">الرصيد ${M(l.amount)}</span>` : ''}
      ${l.kind !== 'balance' ? (can('discount') ? `<button class="lnk" data-a="price">${M(l.price)}</button>` : `<span class="mute">${M(l.price)}</span>`) : ''}</div><div class="b">${M(lineTotal(l))}</div></div>`).join('') : empty('السلة فارغة<br>امسح باركود أو اضغط على مادة')}</div>
    <div class="tot">${can('discount') && S.cart.length ? `<div class="row" style="justify-content:space-between"><button class="lnk" data-a="disc">${S.discount ? 'الخصم' : 'إضافة خصم'}</button>${S.discount ? `<span class="red">−${M(S.discount)}</span>` : ''}</div>` : ''}
      <div class="gr"><span>الإجمالي</span><span>${M(sum - S.discount)}</span></div>
      ${can('cashier') ? `<button class="btn gold big" data-a="pay" ${S.cart.length ? '' : 'disabled'}>دفع الآن (F9)</button>` : ''}
      <button class="btn ${can('cashier') ? '' : 'pri big'}" data-a="send" ${S.cart.length ? '' : 'disabled'}>إرسال إلى الكاشير</button></div>`;
    const ls = $('.lines', c); ls.scrollTop = ls.scrollHeight;
  };
  const payload = () => ({ customer_id: S.customer ? S.customer.id : 0, discount: S.discount, items: S.cart.map(l => ({ product_id: l.product_id, qty: l.qty, serial_id: l.serial_id, amount: l.amount, price: l.price, note: l.note })) });
  const done = async () => { S.cart = []; S.customer = null; S.discount = 0; draw(); await load(); refreshBell(); q.focus(); };
  const pay = () => S.cart.length && payDialog(cartSum() - S.discount, async p => {
    const inv = await call('sale_create', { ...payload(), ...p, pay: true });
    await done(); afterPay(inv);
  });
  const acts = {
    cust: () => customerDialog(c => { S.customer = c; draw(); }), nocust: () => { S.customer = null; draw(); },
    clear: () => ask('إفراغ السلة', 'سيتم حذف كل المواد من السلة.', 'إفراغ', () => { S.cart = []; S.discount = 0; draw(); }, true),
    del: i => { S.cart.splice(i, 1); draw(); },
    inc: i => { const l = S.cart[i]; if (l.qty + 1 > l.max) throw `الكمية المتوفرة هي ${l.max}`; l.qty++; draw(); },
    dec: i => { if (S.cart[i].qty > 1) S.cart[i].qty--; else S.cart.splice(i, 1); draw(); },
    price: i => amountDialog('سعر المادة', S.cart[i].price, v => { S.cart[i].price = v; draw(); }),
    disc: () => amountDialog('الخصم من الفاتورة', S.discount, v => { if (v > cartSum()) throw 'الخصم أكبر من المجموع'; S.discount = v; draw(); }),
    pay, send: async () => { const inv = await call('sale_create', payload()); toast(`أُرسلت الفاتورة ${inv.id} إلى الكاشير`); await done(); },
  };
  on(el, 'click', '[data-a]', b => run(() => acts[b.dataset.a](+(b.closest('.ln') || { dataset: {} }).dataset.i), b.classList.contains('btn') ? b : null));
  on(el, 'change', '[data-qty]', t => run(() => { const l = S.cart[+t.closest('.ln').dataset.i]; try { const n = toInt(t.value); if (n < 1) throw 'العدد غير صحيح'; if (n > l.max) throw `الكمية المتوفرة هي ${l.max}`; l.qty = n; } finally { draw(); } }));
  on(el, 'click', '[data-dep]', b => { dep = +b.dataset.dep; $$('.chip', el).forEach(c => c.classList.toggle('on', c === b)); run(load); });
  on(el, 'click', '.tile', b => run(() => add(items.find(p => p.id === +b.dataset.id))));
  const lazy = debounce(() => run(load));
  q.addEventListener('input', lazy);
  q.addEventListener('keydown', e => {
    if (e.key !== 'Enter' || !q.value.trim()) return;
    e.preventDefault();
    const code = q.value.trim(); q.value = '';
    run(async () => {
      let r;
      try { r = await call('lookup', { code: latin(code) }); }
      catch (err) { q.value = code; await load(); if (items.length !== 1) { q.select(); throw items.length ? 'اختر المادة من القائمة' : err; } q.value = ''; r = { product: items[0] }; }
      add(r.product, r.serial); await load();
    });
  });
  PAGES.pos.key = e => {
    if (e.key === 'F2') { e.preventDefault(); q.focus(); q.select(); }
    else if (e.key === 'F9' && can('cashier')) { e.preventDefault(); run(pay); }
    else if (e.key.length === 1 && !e.ctrlKey && !e.altKey && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) q.focus();
  };
  draw(); await load(); q.focus();
};

function amountDialog(title, v, fn) {
  modal({ title, ok: 'حفظ', body: fld(`المبلغ (${h(S.settings.currency)})`, inp('v', plain(v), 'inputmode="decimal" class="in ltr"')), onOk: m => { const n = toMoney(val(m.el, 'v')); if (n < 0) throw 'المبلغ غير صحيح'; return fn(n); } });
}

async function serialDialog(p, draw) {
  const all = (await call('serials', { product_id: p.id })).filter(s => !S.cart.some(l => l.serial_id === s.id));
  modal({
    title: p.name, wide: true, body: `${inp('q', '', 'placeholder="امسح الرقم أو اكتب جزءاً منه"')}<div class="tbl" style="max-height:380px"><table><tbody></tbody></table></div>`,
    onOpen: m => {
      const show = () => { const k = latin(val(m.el, 'q')); const r = all.filter(s => s.serial.includes(k)); $('tbody', m.el).innerHTML = r.slice(0, 300).map(s => `<tr class="go" data-id="${s.id}"><td class="num b">${h(s.serial)}</td><td>${M(s.price ?? p.price)}</td><td class="act"><button type="button" class="btn s">اختيار</button></td></tr>`).join('') || `<tr><td>${empty('لا توجد قطع مطابقة')}</td></tr>`; return r; };
      const pick = s => { const base = s.price ?? p.price; S.cart.push({ product_id: p.id, kind: 'serial', name: p.name, serial_id: s.id, serial: s.serial, qty: 1, price: base, base }); m.close(); draw(); };
      show(); $('[name=q]', m.el).addEventListener('input', show);
      $('[name=q]', m.el).addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); const r = show(); if (r.length === 1) pick(r[0]); } });
      on(m.el, 'click', 'tr[data-id]', t => pick(all.find(s => s.id === +t.dataset.id)));
    },
  });
}

function balanceDialog(p, draw) {
  const used = S.cart.filter(l => l.product_id === p.id).reduce((a, l) => a + l.amount, 0), left = (p.wallet || 0) - used;
  if (left <= 0) throw 'لا يوجد لديك رصيد من هذه البطاقة. اطلب من مدير القسم توزيع رصيد لك.';
  const base = a => a + (p.markup_type === 'fixed' ? p.markup : Math.floor(a * p.markup / 100));
  modal({
    title: p.name, ok: 'إضافة للسلة', body: `<p class="mute">رصيدك المتوفر: <b>${M(left)}</b></p><div class="g2">${fld('مبلغ الرصيد', inp('a', '', 'inputmode="decimal"'))}${fld('سعر البيع للزبون', inp('p', '', 'inputmode="decimal"'))}</div>${fld('ملاحظة (مطلوبة)', inp('n', '', 'placeholder="رقم الهاتف أو اسم المستلم"'))}`,
    onOpen: m => $('[name=a]', m.el).addEventListener('input', () => { try { $('[name=p]', m.el).value = plain(base(toMoney(val(m.el, 'a')))); } catch { } }),
    onOk: m => {
      const a = toMoney(val(m.el, 'a')), pr = toMoney(val(m.el, 'p')), note = val(m.el, 'n').trim();
      if (a <= 0) throw 'أدخل مبلغ الرصيد'; if (a > left) throw 'المبلغ أكبر من رصيدك'; if (!note) throw 'اكتب الملاحظة';
      if (pr < base(a) && !can('discount')) throw 'السعر أقل من المحدد';
      S.cart.push({ product_id: p.id, kind: 'balance', name: p.name, amount: a, qty: 1, price: pr, note }); draw();
    },
  });
}

function customerDialog(fn) {
  modal({
    title: 'اختيار الزبون', ok: 'إضافة زبون جديد', body: `${inp('q', '', 'placeholder="ابحث بالاسم أو الهاتف"')}<div class="tbl" style="max-height:240px"><table><tbody></tbody></table></div><div class="g2">${fld('زبون جديد', inp('name'))}${fld('الهاتف', inp('phone', '', 'inputmode="tel" dir="ltr" style="text-align:right"'))}</div>`,
    onOpen: m => {
      let list = [];
      const show = async () => { list = await call('customers', { q: digits(val(m.el, 'q')) }); $('tbody', m.el).innerHTML = list.map(c => `<tr class="go" data-id="${c.id}"><td class="b">${h(c.name)}</td><td class="num">${h(c.phone)}</td></tr>`).join('') || `<tr><td class="mute">لا يوجد زبائن مطابقون</td></tr>`; };
      run(show); $('[name=q]', m.el).addEventListener('input', debounce(() => run(show)));
      on(m.el, 'click', 'tr[data-id]', t => { fn(list.find(c => c.id === +t.dataset.id)); m.close(); });
    },
    onOk: async m => { const c = { name: val(m.el, 'name'), phone: latin(val(m.el, 'phone')) }; c.id = await call('customer_save', c); fn(c); },
  });
}

function payDialog(total, fn) {
  let method = 'cash';
  modal({
    title: 'استلام المبلغ', ok: 'تأكيد الدفع', okClass: 'gold big', body: `<div class="big-total"><small>المطلوب</small>${M(total)}</div><div class="seg"><button type="button" class="on" data-m="cash">نقداً</button><button type="button" data-m="card">بطاقة</button></div>
      <div id="cash">${fld('المبلغ المستلم', inp('r', plain(total), 'inputmode="decimal" autofocus'))}</div><div class="row" style="justify-content:space-between" id="chg"><span class="b">الباقي للزبون</span><span class="b" style="font-size:20px"></span></div>`,
    onOpen: m => {
      const r = $('[name=r]', m.el), upd = () => { let t = '—'; try { const d = toMoney(r.value) - total; t = d >= 0 ? M(d) : `<span class="red">ناقص ${M(-d)}</span>`; } catch { } $('#chg span:last-child', m.el).innerHTML = t; };
      r.addEventListener('input', upd); upd();
      on(m.el, 'click', '[data-m]', b => { method = b.dataset.m; $$('[data-m]', m.el).forEach(x => x.classList.toggle('on', x === b)); $('#cash', m.el).hidden = $('#chg', m.el).hidden = method === 'card'; });
    },
    onOk: m => { const p = { method }; if (method === 'cash') { p.received = toMoney(val(m.el, 'r')); if (p.received < total) throw 'المبلغ المستلم أقل من المطلوب'; } return fn(p); },
  });
}

/** بعد الدفع: الإيصال تلقائياً، مع عرض الباقي وخيار فاتورة A5 */
function afterPay(inv) {
  modal({
    title: `تم دفع الفاتورة ${inv.id}`, body: inv.received > inv.total ? `<div class="big-total"><small>الباقي للزبون</small>${M(inv.received - inv.total)}</div>` : `<div class="big-total"><small>المدفوع</small>${M(inv.total)}</div>`,
    extra: `<button type="button" class="btn pri" data-p="r">${ic('print')}الإيصال</button><button type="button" class="btn" data-p="i">${ic('print')}فاتورة ${h(S.settings.invoice_paper || 'A5')}</button>`,
    onOpen: m => { on(m.el, 'click', '[data-p]', b => run(() => b.dataset.p === 'r' ? printReceipt(inv) : printInvoice(inv), b)); $('header [data-x]', m.el).setAttribute('autofocus', ''); },
  });
  if (S.settings.auto_print === '1') run(() => printReceipt(inv, inv.method === 'cash'));
}

// ---- الكاشير ----
PAGES.cashier = async el => {
  const [wait, paid] = await Promise.all([call('invoices', { status: 'pending' }), call('invoices', { status: 'paid', from: day() })]);
  el.innerHTML = `<div class="head"><h1>الكاشير</h1><span class="sp"></span><button class="btn" id="re">تحديث</button></div><div class="two"><section class="col"><h2>بانتظار الدفع (${wait.length})</h2>
    ${wait.length ? `<div class="tbl"><table><thead><tr><th>الفاتورة</th><th>البائع</th><th>الزبون</th><th>المبلغ</th><th></th></tr></thead><tbody>${wait.map(i => `<tr class="go" data-id="${i.id}"><td class="b">${i.id}</td><td>${h(i.seller)}</td><td>${h(i.customer || 'نقدي')}</td><td class="b">${M(i.total)}</td><td class="act"><button class="btn s gold" data-pay="${i.id}">قبض</button></td></tr>`).join('')}</tbody></table></div>` : `<div class="card">${empty('لا توجد فواتير بانتظار الدفع')}</div>`}</section>
    <section class="col"><h2>مدفوعة اليوم (${paid.length})</h2>${invTable(paid)}</section></div>`;
  $('#re', el).onclick = () => go('cashier');
  on(el, 'click', '[data-pay]', (b, e) => { e.stopPropagation(); const i = wait.find(x => x.id === +b.dataset.pay); payDialog(i.total, async p => { const inv = await call('sale_pay', { id: i.id, ...p }); await go('cashier'); afterPay(inv); }); });
  on(el, 'click', 'tr[data-id]', (t, e) => e.target.closest('[data-pay]') || invoiceDialog(+t.dataset.id, () => go('cashier')));
};

const invTable = l => l.length ? `<div class="tbl"><table><thead><tr><th>الفاتورة</th><th>الوقت</th><th>البائع</th><th>الزبون</th><th>المبلغ</th><th>الحالة</th></tr></thead><tbody>${l.map(i => `<tr class="go" data-id="${i.id}"><td class="b">${i.id}</td><td>${D(i.paid_at || i.created_at)}</td><td>${h(i.seller)}</td><td>${h(i.customer || 'نقدي')}</td><td class="b">${M(i.total)}</td><td>${STATUS[i.status]}${i.returned_total ? ' <span class="tag red">فيها مرتجع</span>' : ''}</td></tr>`).join('')}</tbody></table></div>` : `<div class="card">${empty('لا توجد فواتير')}</div>`;

async function invoiceDialog(id, changed) {
  const v = await run(() => call('invoice', { id }));
  if (!v) return;
  modal({
    title: `فاتورة ${v.id}`, wide: true,
    body: `<div class="row wrap">${STATUS[v.status]}<span class="mute">البائع: ${h(v.seller)}</span>${v.cashier ? `<span class="mute">الكاشير: ${h(v.cashier)}</span>` : ''}<span class="mute">الزبون: ${h(v.customer || 'نقدي')}</span>${D(v.paid_at || v.created_at)}</div>
      <div class="tbl"><table><thead><tr><th>المادة</th><th>العدد</th><th>السعر</th><th>المجموع</th></tr></thead><tbody>${v.items.map(i => `<tr><td><b>${h(lineText(i))}</b>${lineSub(i) ? `<div class="sm mute sel">${h(lineSub(i))}</div>` : ''}</td><td>${N(i.qty)}${i.returned ? ` <span class="tag red">أُرجع ${i.returned}</span>` : ''}</td><td>${M(i.price)}</td><td>${M(i.price * i.qty)}</td></tr>`).join('')}</tbody></table></div>
      <div class="row" style="justify-content:space-between"><span class="mute">${v.discount ? `الخصم ${M(v.discount)}` : ''} ${v.status === 'paid' ? METHOD[v.method] : ''}</span><b style="font-size:20px">${M(v.total)}</b></div>`,
    extra: `${v.status !== 'cancelled' ? `<button type="button" class="btn pri" data-p="r">${ic('print')}الإيصال</button><button type="button" class="btn" data-p="i">${ic('print')}فاتورة ${h(S.settings.invoice_paper || 'A5')}</button>` : ''}${v.status === 'paid' && can('returns') ? '<button type="button" class="btn" data-p="ret">إرجاع</button>' : ''}${v.status === 'pending' ? '<button type="button" class="btn dan" data-p="cancel">إلغاء الفاتورة</button>' : ''}`,
    onOpen: m => on(m.el, 'click', '[data-p]', b => run(async () => {
      const a = b.dataset.p;
      if (a === 'r') return printReceipt(v);
      if (a === 'i') return printInvoice(v);
      if (a === 'ret') { m.close(); return returnDialog(v, changed); }
      ask('إلغاء الفاتورة', 'ستعود المواد إلى المخزن.', 'إلغاء الفاتورة', async () => { await call('sale_cancel', { id }); toast('أُلغيت الفاتورة'); m.close(); refreshBell(); if (changed) changed(); }, true);
    }, b)),
  });
}

function returnDialog(v, changed) {
  const items = v.items.filter(i => i.qty > i.returned);
  if (!items.length) return toast('كل مواد الفاتورة أُرجعت سابقاً', true);
  modal({
    title: `إرجاع من فاتورة ${v.id}`, wide: true, ok: 'تأكيد الإرجاع', okClass: 'gold',
    body: `<div class="tbl"><table><thead><tr><th>المادة</th><th>المتبقي</th><th style="width:120px">كمية الإرجاع</th></tr></thead><tbody>${items.map(i => `<tr><td><b>${h(lineText(i))}</b> <span class="sm mute">${h(i.serial)}</span></td><td>${N(i.qty - i.returned)}</td><td>${inp('i' + i.id, items.length === 1 && i.qty === 1 ? 1 : 0, 'inputmode="numeric"')}</td></tr>`).join('')}</tbody></table></div>
      <label class="chk"><input type="checkbox" name="restock" checked>المواد سليمة وتعود إلى المخزن (أو رصيد الموظف)</label>${fld('سبب الإرجاع', inp('note'))}${v.discount ? '<p class="mute sm">يُحسب المبلغ المسترد بعد توزيع خصم الفاتورة.</p>' : ''}`,
    onOk: async m => {
      const r = await call('return_save', { invoice_id: v.id, restock: val(m.el, 'restock'), note: val(m.el, 'note'), items: items.map(i => ({ item_id: i.id, qty: toInt(val(m.el, 'i' + i.id)) })) });
      if (changed) await changed();
      modal({ title: 'تم الإرجاع', body: `<div class="big-total"><small>أعد للزبون</small>${M(r.total)}</div>` });
    },
  });
}

// ---- سجل الفواتير ----
PAGES.invoices = async el => {
  el.innerHTML = `<div class="head"><h1>الفواتير</h1><span class="sp"></span><div style="width:250px">${inp('q', '', 'placeholder="رقم، زبون، مادة، رقم تسلسلي"')}</div>${sel('st', [['', 'كل الحالات'], ['paid', 'مدفوعة'], ['pending', 'بانتظار الدفع'], ['cancelled', 'ملغاة']], '', 'style="width:150px"')}<input type="date" class="in" name="from" style="width:160px" value="${day(30)}" aria-label="من"><input type="date" class="in" name="to" style="width:160px" value="${day()}" aria-label="إلى"></div><div id="l"></div>`;
  const load = async () => { $('#l', el).innerHTML = invTable(await call('invoices', { q: digits(val(el, 'q')), status: val(el, 'st'), from: val(el, 'from'), to: val(el, 'to') })); };
  el.addEventListener('input', debounce(() => run(load)));
  on(el, 'click', 'tr[data-id]', t => invoiceDialog(+t.dataset.id, load));
  await load();
};

// ---- المرتجعات ----
PAGES.returns = async el => {
  el.innerHTML = `<div class="head"><h1>المرتجعات</h1></div><div class="card" style="margin-bottom:16px"><form class="row"><div class="sp">${inp('q', '', 'placeholder="رقم الفاتورة أو الرقم التسلسلي للقطعة أو اسم الزبون"')}</div><button class="btn pri">بحث عن الفاتورة</button></form><div id="f"></div></div><h2 style="margin-bottom:10px">آخر المرتجعات</h2><div id="l"></div>`;
  const load = async () => { const l = await call('returns'); $('#l', el).innerHTML = l.length ? `<div class="tbl"><table><thead><tr><th>الوقت</th><th>الفاتورة</th><th>المواد</th><th>المبلغ المعاد</th><th>البضاعة</th><th>السبب</th><th>الموظف</th></tr></thead><tbody>${l.map(r => `<tr class="go" data-id="${r.invoice_id}"><td>${D(r.at)}</td><td class="b">${r.invoice_id}</td><td>${h(r.items)}</td><td class="b">${M(r.total)}</td><td>${r.restock ? '<span class="tag">عادت للمخزن</span>' : '<span class="tag red">تالفة</span>'}</td><td>${h(r.note)}</td><td>${h(r.user)}</td></tr>`).join('')}</tbody></table></div>` : `<div class="card">${empty('لا توجد مرتجعات')}</div>`; };
  $('form', el).onsubmit = e => {
    e.preventDefault();
    run(async () => {
      const q = val(el, 'q').trim(); if (!q) throw 'اكتب رقم الفاتورة';
      const l = await call('invoices', { q: digits(q), status: 'paid' });
      const open = async id => returnDialog(await call('invoice', { id }), load);
      const exact = l.find(i => String(i.id) === latin(q));
      if (l.length === 1 || exact) return open((exact || l[0]).id);
      $('#f', el).innerHTML = `<div style="margin-top:12px">${invTable(l)}</div>`;
      $$('#f tr[data-id]', el).forEach(t => t.onclick = ev => { ev.stopPropagation(); run(() => open(+t.dataset.id)); });
    });
  };
  on($('#l', el), 'click', 'tr[data-id]', t => invoiceDialog(+t.dataset.id, load));
  await load(); $('[name=q]', el).focus();
};

// ---- الزبائن ----
PAGES.customers = async el => {
  el.innerHTML = `<div class="head"><h1>الزبائن</h1><span class="sp"></span><div style="width:280px">${inp('q', '', 'placeholder="ابحث بالاسم أو الهاتف"')}</div><button class="btn pri" id="n">إضافة زبون</button></div><div id="l"></div>`;
  let list = [];
  const load = async () => { list = await call('customers', { q: digits(val(el, 'q')) }); $('#l', el).innerHTML = list.length ? `<div class="tbl"><table><thead><tr><th>الاسم</th><th>الهاتف</th><th>الفواتير</th><th>المشتريات</th><th>المرتجعات</th><th>ملاحظة</th><th></th></tr></thead><tbody>${list.map(c => `<tr class="go" data-id="${c.id}"><td class="b">${h(c.name)}</td><td class="num">${h(c.phone)}</td><td>${N(c.invoices)}</td><td>${M(c.sales)}</td><td>${M(c.returns)}</td><td>${h(c.note)}</td><td class="act"><button class="btn s" data-e="${c.id}">تعديل</button></td></tr>`).join('')}</tbody></table></div>` : `<div class="card">${empty(val(el, 'q') ? 'لا توجد نتائج' : 'لا يوجد زبائن بعد')}</div>`; };
  const edit = c => modal({
    title: c.id ? 'تعديل زبون' : 'زبون جديد', ok: 'حفظ', body: `${fld('الاسم', inp('name', c.name))}${fld('الهاتف', inp('phone', c.phone, 'inputmode="tel" dir="ltr" style="text-align:right"'))}${fld('ملاحظة', inp('note', c.note))}`,
    extra: c.id ? '<button type="button" class="btn dan" data-del>حذف</button>' : '',
    onOpen: m => on(m.el, 'click', '[data-del]', () => ask('حذف الزبون', 'تبقى فواتيره السابقة محفوظة.', 'حذف', async () => { await call('customer_save', { id: c.id, remove: true }); m.close(); await load(); }, true)),
    onOk: async m => { await call('customer_save', { id: c.id || 0, name: val(m.el, 'name'), phone: latin(val(m.el, 'phone')), note: val(m.el, 'note') }); toast('حُفظ الزبون'); await load(); },
  });
  $('#n', el).onclick = () => edit({});
  $('[name=q]', el).addEventListener('input', debounce(() => run(load)));
  on(el, 'click', 'tr[data-id]', (t, e) => {
    const b = e.target.closest('[data-e]'), c = list.find(x => x.id === +t.dataset.id);
    if (b) return edit(c);
    run(async () => { const l = await call('invoices', { customer_id: c.id }); modal({ title: `فواتير ${c.name}`, wide: true, body: invTable(l), onOpen: m => on(m.el, 'click', 'tr[data-id]', r => invoiceDialog(+r.dataset.id)) }); });
  });
  await load();
};
