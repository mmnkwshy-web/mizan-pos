'use strict';
// ---- المخزن ----
const depOpts = d => [['', 'بلا قسم'], ...d.map(x => [x.id, x.name])];
const codes = s => [...new Set(latin(s.replace(/\s*[\n,،;]\s*/g, '\u0001')).split('\u0001').map(x => x.trim()).filter(Boolean))];

/** حقول المادة المشتركة بين المخزن والشراء */
const productFields = (p, deps, inPurchase) => {
  const cost = can('cost') || !p.id;
  return `${fld('نوع المادة', sel('kind', Object.entries(KIND).filter(([k]) => !(inPurchase && k === 'balance')), p.kind || 'normal', p.id ? 'disabled' : ''))}
  ${fld('اسم المادة', inp('name', p.name))}
  ${fld('القسم', sel('department_id', depOpts(deps), p.id ? p.department_id : p.department_id ?? (deps[0] || {}).id))}
  <div data-k="normal serial">${fld('الباركود', inp('barcode', p.barcode, 'placeholder="اتركه فارغاً لتوليده تلقائياً"'))}</div>
  <div class="g2" data-k="normal serial">${cost && !inPurchase ? fld('سعر الكلفة', inp('cost', p.id ? plain(p.cost) : '', 'inputmode="decimal"')) : ''}${fld('سعر البيع', inp('price', p.id ? plain(p.price) : '', 'inputmode="decimal"'))}</div>
  <div class="g2" data-k="normal serial">${fld('الحالة', sel('condition', [['new', 'جديد'], ['used', 'مستعمل']], p.condition))}${fld('نبّهني عندما تصل الكمية إلى', inp('min_qty', p.min_qty ?? 0, 'inputmode="numeric"'))}</div>
  <div data-k="balance" class="g2">${fld('طريقة الربح', sel('markup_type', [['percent', 'نسبة %'], ['fixed', 'مبلغ ثابت']], p.markup_type))}${fld('الربح', inp('markup', p.id ? (p.markup_type === 'fixed' ? plain(p.markup) : p.markup) : '', 'inputmode="decimal"'))}</div>
  ${p.id || inPurchase ? '' : `<div data-k="normal balance">${fld('<span data-q>الكمية الحالية</span>', inp('qty', '', 'inputmode="decimal"'))}</div><p class="mute sm" data-k="serial">بعد الحفظ أضف أرقام القطع بقارئ الباركود.</p>`}`;
};
const syncKind = r => { const k = val(r, 'kind'); $$('[data-k]', r).forEach(e => e.hidden = !e.dataset.k.split(' ').includes(k)); const q = $('[data-q]', r); if (q) q.textContent = k === 'balance' ? 'رصيد البطاقة الكلي' : 'الكمية الحالية'; };
const readProduct = r => {
  const kind = val(r, 'kind'), o = { kind, name: val(r, 'name'), department_id: +val(r, 'department_id') || 0, barcode: latin(val(r, 'barcode')), condition: val(r, 'condition'), price: toMoney(val(r, 'price')), min_qty: toInt(val(r, 'min_qty')), markup_type: val(r, 'markup_type') };
  o.markup = o.markup_type === 'fixed' ? toMoney(val(r, 'markup')) : toInt(val(r, 'markup'));
  if ($('[name=cost]', r)) o.cost = toMoney(val(r, 'cost'));
  if ($('[name=qty]', r)) o.qty = kind === 'balance' ? toMoney(val(r, 'qty')) : kind === 'normal' ? toInt(val(r, 'qty')) : 0;
  return o;
};

PAGES.products = async el => {
  const deps = await call('departments');
  let list = [], cur = {}, low = false;
  el.innerHTML = `<div class="head"><h1>المخزن</h1><span class="sp"></span><div style="width:270px">${inp('q', '', 'placeholder="اسم، باركود، رقم تسلسلي"')}</div>${sel('dep', [['0', 'كل الأقسام'], ...deps.map(d => [d.id, d.name])], 0, 'style="width:170px"')}<button class="btn" id="low" aria-pressed="false">الكميات القليلة</button></div>
    <div class="split"><form class="card col" id="f"></form><div id="l"></div></div>`;
  const form = (p = {}) => { cur = p; const f = $('#f', el); f.innerHTML = `<h2>${p.id ? 'تعديل مادة' : 'إضافة مادة'}</h2>${productFields(p, deps)}<div class="row"><button class="btn pri sp">${p.id ? 'حفظ التعديل' : 'إضافة'}</button>${p.id ? '<button type="button" class="btn" id="new">إلغاء</button>' : ''}</div>`; syncKind(f); if (p.id) $('#new', f).onclick = () => form(); };
  const load = async () => {
    list = await call('products', { q: digits(val(el, 'q')), department_id: +val(el, 'dep'), low });
    $('#l', el).innerHTML = list.length ? `<div class="tbl"><table><thead><tr><th>المادة</th><th>القسم</th><th>الكمية</th>${can('cost') ? '<th>الكلفة</th>' : ''}<th>البيع</th><th></th></tr></thead><tbody>${list.map(p => { const b = p.kind === 'balance'; return `<tr data-id="${p.id}"><td><b>${h(p.name)}</b> ${p.kind !== 'normal' ? `<span class="tag gold">${KIND[p.kind]}</span>` : ''}${p.condition === 'used' ? ' <span class="tag">مستعمل</span>' : ''}<div class="num sm mute sel">${h(p.barcode)}</div></td><td>${h(p.department)}</td><td class="b ${!b && p.qty <= p.min_qty ? 'red' : ''}">${b ? M(p.qty) : N(p.qty)}</td>${can('cost') ? `<td>${b ? '' : M(p.cost)}</td>` : ''}<td>${b ? `+${p.markup_type === 'fixed' ? M(p.markup) : `<span class="num">${p.markup}%</span>`}` : M(p.price)}</td>
      <td class="act">${p.kind === 'serial' ? '<button class="btn s" data-a="ser">الأرقام</button>' : '<button class="btn s" data-a="qty">الكمية</button>'} <button class="btn s" data-a="edit">تعديل</button> <button class="btn s" data-a="log">الحركة</button> <button class="btn s dan" data-a="del" aria-label="حذف">${ic('x')}</button></td></tr>`; }).join('')}</tbody></table></div>` : `<div class="card">${empty(val(el, 'q') || low ? 'لا توجد مواد مطابقة' : 'المخزن فارغ. أضف أول مادة من النموذج.')}</div>`;
  };
  el.addEventListener('change', e => { if (e.target.name === 'kind') syncKind($('#f', el)); if (e.target.name === 'dep') run(load); });
  $('[name=q]', el).addEventListener('input', debounce(() => run(load)));
  $('#low', el).onclick = e => { low = !low; e.currentTarget.classList.toggle('pri', low); e.currentTarget.setAttribute('aria-pressed', low); run(load); };
  $('#f', el).onsubmit = e => {
    e.preventDefault();
    run(async () => {
      const o = readProduct(e.target); if (cur.id) o.id = cur.id;
      const id = await call('product_save', o); toast(cur.id ? 'حُفظ التعديل' : 'أُضيفت المادة');
      const isNew = !cur.id; form(isNew ? { kind: o.kind, department_id: o.department_id } : {}); await load();
      if (isNew && o.kind === 'serial') serialsDialog({ ...o, id }, load); else $('[name=name]', el).focus();
    }, $('.btn.pri', e.target));
  };
  on($('#l', el), 'click', '[data-a]', b => {
    const p = list.find(x => x.id === +b.closest('tr').dataset.id);
    ({ edit: () => { form(p); $('[name=name]', el).focus(); }, ser: () => serialsDialog(p, load), qty: () => qtyDialog(p, load), log: () => run(() => movesDialog(p)), del: () => ask('حذف المادة', `حذف "${p.name}" من المخزن؟ تبقى في الفواتير السابقة.`, 'حذف', async () => { await call('product_archive', { id: p.id }); await load(); }, true) })[b.dataset.a]();
  });
  form(); await load();
};

function qtyDialog(p, load) {
  const b = p.kind === 'balance', rd = b ? toMoney : toInt;
  let sign = 1;
  modal({
    title: p.name, ok: 'حفظ', body: `<p>المتوفر: <b>${b ? M(p.qty) : N(p.qty)}</b></p><div class="seg"><button type="button" class="on" data-s="1">إضافة</button><button type="button" data-s="-1">إنقاص</button></div>${fld(b ? 'المبلغ' : 'الكمية', inp('d', '', 'inputmode="decimal"'))}<div id="c">${!b && can('cost') ? fld('كلفة القطعة المضافة', inp('cost', plain(p.cost), 'inputmode="decimal"')) : ''}</div>${fld('السبب', inp('note'))}`,
    onOpen: m => on(m.el, 'click', '[data-s]', t => { sign = +t.dataset.s; $$('[data-s]', m.el).forEach(x => x.classList.toggle('on', x === t)); $('#c', m.el).hidden = sign < 0; }),
    onOk: async m => { const d = rd(val(m.el, 'd')); if (d <= 0) throw 'أدخل الكمية'; const o = { id: p.id, delta: d * sign, note: val(m.el, 'note') }; if (sign > 0 && $('[name=cost]', m.el)) o.cost = toMoney(val(m.el, 'cost')); await call('stock_adjust', o); toast('تم تعديل الكمية'); await load(); },
  });
}

const MOVE = { initial: 'رصيد أول', adjust: 'تعديل يدوي', sale: 'بيع', cancel: 'إلغاء فاتورة', return: 'مرتجع', purchase: 'شراء', serials: 'إضافة أرقام', stocktake: 'جرد', allocate: 'توزيع لموظف', withdraw: 'سحب من موظف' };
const movesTable = (l, money) => l.length ? `<div class="tbl"><table><thead><tr><th>الوقت</th><th>الحركة</th><th>المقدار</th><th>ملاحظة</th><th>الموظف</th></tr></thead><tbody>${l.map(m => `<tr><td>${D(m.at)}</td><td>${MOVE[m.kind] || h(m.kind)}${m.ref && /sale|cancel/.test(m.kind) ? ` (فاتورة ${m.ref})` : ''}</td><td class="b ${m.delta < 0 ? 'red' : 'grn'}">${m.delta > 0 ? '+' : '−'}${money ? M(Math.abs(m.delta)) : N(Math.abs(m.delta))}</td><td>${h(m.note)}</td><td>${h(m.user || m.by_name)}</td></tr>`).join('')}</tbody></table></div>` : empty('لا توجد حركات');
async function movesDialog(p) { const l = await call('stock_moves', { id: p.id }); modal({ title: `حركة ${p.name}`, wide: true, body: movesTable(l, p.kind === 'balance') }); }

const countCodes = r => { const n = codes(val(r, 'serials')).length; $('#n', r).innerHTML = `عدد القطع: <b>${n}</b>`; };
function serialsDialog(p, load) {
  const ST = { in_stock: '<span class="tag">متوفر</span>', sold: '<span class="tag gold">مباع</span>', removed: '<span class="tag red">محذوف</span>', missing: '<span class="tag red">مفقود</span>', damaged: '<span class="tag red">تالف</span>' };
  const m = modal({
    title: `أرقام ${p.name}`, wide: true, ok: 'حفظ الأرقام',
    body: `<div class="two"><div class="col">${fld('امسح القطع واحدة بعد الأخرى', '<textarea class="in ltr" name="serials" rows="9" autofocus></textarea>')}<span id="n" class="mute">عدد القطع: <b>0</b></span><div class="g2">${can('cost') ? fld('كلفة القطعة', inp('cost', p.cost != null ? plain(p.cost) : '', 'inputmode="decimal"')) : ''}${fld('سعر خاص (اختياري)', inp('price', '', 'inputmode="decimal"'))}</div></div>
      <div class="col">${inp('q', '', 'placeholder="بحث في الأرقام"')}<div class="tbl" style="max-height:330px"><table><tbody></tbody></table></div></div></div>`,
    onOk: async m => {
      const s = codes(val(m.el, 'serials')); if (!s.length) throw 'امسح أو اكتب رقماً واحداً على الأقل';
      const o = { product_id: p.id, serials: s }; if (can('cost')) o.cost = toMoney(val(m.el, 'cost')); if (val(m.el, 'price').trim()) o.price = toMoney(val(m.el, 'price'));
      const r = await call('serials_add', o); toast(`أُضيفت ${r.added} قطعة`); if (r.skipped.length) toast(`لم تُضف لأنها موجودة: ${r.skipped.slice(0, 5).join('، ')}${r.skipped.length > 5 ? ` و${r.skipped.length - 5} غيرها` : ''}`, true);
      $('[name=serials]', m.el).value = ''; countCodes(m.el); await show(); await load(); return false;
    },
  });
  let all = [];
  const paint = () => { const k = latin(val(m.el, 'q')); $('tbody', m.el).innerHTML = all.filter(s => s.serial.includes(k)).slice(0, 300).map(s => `<tr><td><span class="num b sel">${h(s.serial)}</span>${s.price != null ? `<div class="sm mute">${M(s.price)}</div>` : ''}</td><td>${ST[s.status]}</td><td class="act">${s.status === 'in_stock' ? `<button type="button" class="btn s" data-pr="${s.id}">السعر</button> <button type="button" class="btn s dan" data-rm="${s.id}" aria-label="حذف">${ic('x')}</button>` : s.invoice_id ? `<span class="sm mute">فاتورة ${s.invoice_id}</span>` : ''}</td></tr>`).join('') || '<tr><td class="mute">لا توجد أرقام</td></tr>'; };
  const show = async () => { all = await call('serials', { product_id: p.id, all: true }); paint(); };
  $('[name=serials]', m.el).addEventListener('input', () => countCodes(m.el));
  $('[name=q]', m.el).addEventListener('input', paint);
  on(m.el, 'click', '[data-rm]', b => ask('حذف القطعة', 'إخراج هذه القطعة من المخزن؟', 'حذف', async () => { await call('serial_edit', { id: +b.dataset.rm, remove: true }); await show(); await load(); }, true));
  on(m.el, 'click', '[data-pr]', b => { const s = all.find(x => x.id === +b.dataset.pr); amountDialog('سعر خاص لهذه القطعة', s.price ?? p.price ?? 0, async v => { await call('serial_edit', { id: s.id, price: v }); await show(); }); });
  run(show);
}

// ---- الشراء ----
PAGES.purchase = async el => {
  const deps = await call('departments');
  let items = [];
  el.innerHTML = `<div class="head"><h1>الشراء</h1><span class="mute">أجهزة ومواد جديدة أو مستعملة تدخل المخزن مباشرة</span><span class="sp"></span><button class="btn" id="hist">المشتريات السابقة</button></div>
    <div class="split"><div class="card col"><h2>البائع</h2>${fld('الاسم', inp('seller_name'))}${fld('الهاتف', inp('seller_phone', '', 'inputmode="tel" dir="ltr" style="text-align:right"'))}${fld('ملاحظة', '<textarea class="in" name="note"></textarea>')}</div>
    <div class="col"><div class="row"><button class="btn pri" id="ex">إضافة مادة موجودة</button><button class="btn" id="nw">إضافة مادة جديدة</button></div><div id="l"></div></div></div>`;
  const draw = () => {
    $('#l', el).innerHTML = items.length ? `<div class="tbl"><table><thead><tr><th>المادة</th><th>العدد</th><th>سعر الشراء</th><th>المجموع</th><th></th></tr></thead><tbody>${items.map((i, n) => `<tr><td><b>${h(i.name)}</b>${i.new ? ' <span class="tag gold">جديدة</span>' : ''}${i.serials ? `<div class="num sm mute">${h(i.serials.slice(0, 4).join(', '))}${i.serials.length > 4 ? ' …' : ''}</div>` : ''}</td><td>${N(i.qty)}</td><td>${M(i.cost)}</td><td class="b">${M(i.cost * i.qty)}</td><td class="act"><button class="btn s dan" data-del="${n}" aria-label="حذف">${ic('x')}</button></td></tr>`).join('')}</tbody></table></div>
      <div class="card row" style="margin-top:12px"><span>المبلغ المدفوع للبائع</span><b style="font-size:23px">${M(items.reduce((a, i) => a + i.cost * i.qty, 0))}</b><span class="sp"></span><button class="btn gold big" id="save">حفظ وإدخال للمخزن</button></div>` : `<div class="card">${empty('أضف المواد التي اشتريتها')}</div>`;
    const s = $('#save', el); if (s) s.onclick = () => run(async () => { const r = await call('purchase_save', { seller_name: val(el, 'seller_name'), seller_phone: latin(val(el, 'seller_phone')), note: val(el, 'note'), items }); toast(`حُفظت عملية الشراء ${r.id}`); await go('purchase'); }, s);
  };
  const more = kind => kind === 'serial' ? `${fld('الأرقام التسلسلية (امسح كل قطعة)', '<textarea class="in ltr" name="serials" rows="4"></textarea>')}<span id="n" class="mute">عدد القطع: <b>0</b></span>` : fld('العدد', inp('n2', '1', 'inputmode="numeric"'));
  const read = (m, kind) => { const o = { cost: toMoney(val(m.el, 'buy')) }; if (!val(m.el, 'buy').trim()) throw 'أدخل سعر الشراء'; if (kind === 'serial') { o.serials = codes(val(m.el, 'serials')); o.qty = o.serials.length; if (!o.qty) throw 'أدخل الأرقام التسلسلية'; const dup = o.serials.find(s => items.some(i => i.serials && i.serials.includes(s))); if (dup) throw `الرقم ${dup} مضاف مسبقاً`; } else { o.qty = toInt(val(m.el, 'n2')); if (o.qty < 1) throw 'العدد غير صحيح'; } return o; };
  $('#ex', el).onclick = () => {
    let pick, list = [];
    modal({
      title: 'مادة موجودة', ok: 'إضافة', body: `${inp('q', '', 'placeholder="ابحث أو امسح الباركود"')}<div class="tbl" style="max-height:210px"><table><tbody></tbody></table></div><div id="d" class="col"></div>`,
      onOpen: m => {
        const choose = p => { pick = p; $('.tbl', m.el).hidden = true; $('#d', m.el).innerHTML = `<h3>${h(p.name)}</h3>${more(p.kind)}${fld('سعر شراء القطعة', inp('buy', p.cost != null ? plain(p.cost) : '', 'inputmode="decimal"'))}`; ($('textarea', m.el) || $('[name=n2]', m.el)).focus(); };
        const show = async () => { pick = null; $('#d', m.el).innerHTML = ''; $('.tbl', m.el).hidden = false; list = (await call('products', { q: digits(val(m.el, 'q')) })).filter(p => p.kind !== 'balance'); $('tbody', m.el).innerHTML = list.slice(0, 50).map(p => `<tr class="go" data-id="${p.id}"><td class="b">${h(p.name)}</td><td class="num mute">${h(p.barcode)}</td></tr>`).join('') || '<tr><td class="mute">لا توجد مادة مطابقة</td></tr>'; };
        run(show); $('[name=q]', m.el).addEventListener('input', debounce(() => run(show)));
        $('[name=q]', m.el).addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); run(async () => { await show(); if (list.length === 1) choose(list[0]); }); } });
        on(m.el, 'click', 'tr[data-id]', t => choose(list.find(p => p.id === +t.dataset.id)));
        on(m.el, 'input', '[name=serials]', () => countCodes(m.el));
      },
      onOk: m => { if (!pick) throw 'اختر المادة'; items.push({ product_id: pick.id, name: pick.name, ...read(m, pick.kind) }); draw(); },
    });
  };
  $('#nw', el).onclick = () => modal({
    title: 'مادة جديدة', ok: 'إضافة', body: `${productFields({ condition: 'used', kind: 'serial' }, deps, true)}<div id="d" class="col">${more('serial')}</div>${fld('سعر شراء القطعة', inp('buy', '', 'inputmode="decimal"'))}`,
    onOpen: m => { syncKind(m.el); $('[name=kind]', m.el).onchange = () => { syncKind(m.el); $('#d', m.el).innerHTML = more(val(m.el, 'kind')); }; on(m.el, 'input', '[name=serials]', () => countCodes(m.el)); },
    onOk: m => { const o = readProduct(m.el); if (!o.name.trim()) throw 'أدخل اسم المادة'; if (!o.price) throw 'أدخل سعر البيع'; items.push({ new: o, name: o.name, ...read(m, o.kind) }); draw(); },
  });
  on(el, 'click', '[data-del]', b => { items.splice(+b.dataset.del, 1); draw(); });
  $('#hist', el).onclick = () => run(async () => { const l = await call('purchases'); modal({ title: 'المشتريات السابقة', wide: true, body: l.length ? `<div class="tbl"><table><thead><tr><th>#</th><th>الوقت</th><th>البائع</th><th>المواد</th><th>المبلغ</th><th>الموظف</th></tr></thead><tbody>${l.map(p => `<tr><td class="b">${p.id}</td><td>${D(p.at)}</td><td>${h(p.seller_name)}<div class="num sm mute">${h(p.seller_phone)}</div></td><td>${p.items.map(i => `${h(i.name)} × ${i.qty}${i.serials ? `<div class="num sm mute sel">${h(i.serials)}</div>` : ''}`).join('<br>')}</td><td class="b">${M(p.total)}</td><td>${h(p.user)}</td></tr>`).join('')}</tbody></table></div>` : empty('لا توجد مشتريات') }); });
  draw();
};

// ---- الجرد ----
PAGES.stocktake = async el => {
  const [deps, past] = await Promise.all([call('departments'), call('stocktakes')]);
  const label = { open: '<span class="tag gold">مفتوح</span>', applied: '<span class="tag">مطبق</span>', discarded: '<span class="tag red">ملغى</span>' };
  el.innerHTML = `<div class="head"><h1>الجرد</h1><span class="mute">اختر القسم ثم امسح المواد بالباركود</span></div><div class="row wrap" style="margin-bottom:20px">${deps.map(d => { const o = past.some(t => t.status === 'open' && t.department_id === d.id); return `<button class="btn big ${o ? 'gold' : ''}" data-dep="${d.id}">${h(d.name)} <span class="sm">${o ? 'متابعة' : `${d.products} مادة`}</span></button>`; }).join('')}</div>
    ${past.length ? `<h2 style="margin-bottom:10px">عمليات الجرد</h2><div class="tbl"><table><thead><tr><th>#</th><th>القسم</th><th>البداية</th><th>الموظف</th><th>المعدود</th><th>الفروقات</th><th>الحالة</th></tr></thead><tbody>${past.map(t => `<tr class="go" data-t="${t.id}"><td class="b">${t.id}</td><td>${h(t.department)}</td><td>${D(t.started_at)}</td><td>${h(t.user)}</td><td>${N(t.counted)}</td><td>${t.status === 'applied' ? N(t.diff) : ''}</td><td>${label[t.status]}</td></tr>`).join('')}</tbody></table></div>` : ''}`;
  on(el, 'click', '[data-dep]', b => run(async () => takeView(el, await call('stocktake_open', { department_id: +b.dataset.dep })), b));
  on(el, 'click', '[data-t]', t => run(async () => takeView(el, await call('stocktake_get', { id: +t.dataset.t }))));
};
function takeView(root, t) {
  const el = document.createElement('div'); root.replaceChildren(el);
  const open = t.status === 'open';
  el.innerHTML = `<div class="head"><button class="btn" id="b">رجوع</button><h1>جرد ${h(t.department)}</h1><span class="sp"></span>${open ? '<button class="btn dan" id="no">إلغاء الجرد</button><button class="btn gold" id="ok">إنهاء وتطبيق الفروقات</button>' : ''}</div>${open ? `<div class="card" style="margin-bottom:14px">${inp('code', '', 'placeholder="امسح الباركود هنا" style="font-size:19px;min-height:52px"')}<p class="mute" id="last" style="margin-top:8px">كل مسحة تزيد العدد بواحد.</p></div>` : ''}<div id="l"></div>`;
  const draw = () => { $('#l', el).innerHTML = t.items.length ? `<div class="tbl"><table><thead><tr><th>المادة</th><th>في النظام</th><th>المعدود</th><th>الفرق</th></tr></thead><tbody>${t.items.map(i => { const d = i.counted == null ? null : i.counted - i.expected; return `<tr><td><b>${h(i.name)}</b><div class="num sm mute">${h(i.barcode)}</div></td><td>${N(i.expected)}</td><td style="width:130px">${open && i.kind === 'normal' ? `<input class="in" data-p="${i.id}" value="${i.counted ?? ''}" inputmode="numeric" aria-label="المعدود">` : i.counted == null ? '—' : N(i.counted)}</td><td class="b ${d ? (d < 0 ? 'red' : 'grn') : 'mute'}">${d == null ? 'لم يُعد' : d === 0 ? 'مطابق' : `<span class="num">${d > 0 ? '+' : '−'}${Math.abs(d)}</span>`}</td></tr>`; }).join('')}</tbody></table></div>` : `<div class="card">${empty('لا توجد مواد')}</div>`; };
  const re = async () => { t = await call('stocktake_get', { id: t.id }); draw(); };
  $('#b', el).onclick = () => go('stocktake');
  draw();
  if (!open) return;
  const c = $('[name=code]', el); c.focus();
  c.onkeydown = e => { if (e.key !== 'Enter' || !c.value.trim()) return; const code = latin(c.value); c.value = ''; run(async () => { const r = await call('stocktake_scan', { id: t.id, code }); await re(); $('#last', el).innerHTML = `آخر مسح: <b>${h(r.name)}</b>، المعدود ${N(t.items.find(i => i.id === r.product_id).counted)}`; }); };
  on(el, 'change', '[data-p]', i => run(async () => { try { await call('stocktake_set', { id: t.id, product_id: +i.dataset.p, counted: i.value.trim() ? toInt(i.value) : null }); } finally { await re(); } }));
  $('#no', el).onclick = () => ask('إلغاء الجرد', 'لن تتغير أي كمية في المخزن.', 'إلغاء الجرد', async () => { await call('stocktake_close', { id: t.id }); await go('stocktake'); }, true);
  $('#ok', el).onclick = () => { const n = t.items.filter(i => i.counted != null).length; ask('تطبيق الجرد', `ستُعدل كميات ${n} مادة معدودة حسب العد الفعلي. المواد التي لم تُعد (${t.items.length - n}) لن تتغير.`, 'تطبيق', async () => { const r = await call('stocktake_close', { id: t.id, apply: true }); toast(`طُبق الجرد. تغيرت ${r.changed} مادة`); await go('stocktake'); }); };
}

// ---- أرصدة الموظفين ----
PAGES.wallets = async el => {
  const cards = await call('wallets');
  el.innerHTML = `<div class="head"><h1>أرصدة الموظفين</h1></div>${cards.length ? cards.map(c => `<section style="margin-bottom:22px"><div class="row" style="margin-bottom:9px"><h2>${h(c.name)}</h2><span class="tag gold">غير موزع: ${M(c.pool)}</span><span class="tag">عند الموظفين: ${M(c.staff.reduce((a, s) => a + s.balance, 0))}</span></div>
    <div class="tbl"><table><thead><tr><th>الموظف</th><th>القسم</th><th>الرصيد</th><th></th></tr></thead><tbody>${c.staff.map(s => `<tr data-c="${c.id}" data-u="${s.id}"><td class="b">${h(s.name)}</td><td>${h(s.department)}</td><td class="b">${M(s.balance)}</td><td class="act"><button class="btn s pri" data-a="1">توزيع</button> <button class="btn s" data-a="-1">سحب</button> <button class="btn s" data-a="log">الحركة</button></td></tr>`).join('') || `<tr><td colspan="4">${empty('لا يوجد موظفون في قسمك')}</td></tr>`}</tbody></table></div></section>`).join('') : `<div class="card">${empty('لا توجد بطاقات رصيد. أضف مادة من نوع "بطاقة رصيد" من المخزن أولاً.')}</div>`}`;
  on(el, 'click', '[data-a]', b => run(async () => {
    const r = b.closest('tr'), c = cards.find(x => x.id === +r.dataset.c), s = c.staff.find(x => x.id === +r.dataset.u);
    if (b.dataset.a === 'log') { const l = await call('wallet_moves', { user_id: s.id, product_id: c.id }); return modal({ title: `حركة رصيد ${s.name}`, wide: true, body: movesTable(l, true) }); }
    const sg = +b.dataset.a;
    modal({ title: `${sg > 0 ? 'توزيع رصيد إلى' : 'سحب رصيد من'} ${s.name}`, ok: sg > 0 ? 'توزيع' : 'سحب', body: `<p class="mute">المتاح: <b>${M(sg > 0 ? c.pool : s.balance)}</b></p>${fld('المبلغ', inp('v', '', 'inputmode="decimal"'))}${fld('ملاحظة', inp('note'))}`, onOk: async m => { const v = toMoney(val(m.el, 'v')); if (v <= 0) throw 'أدخل المبلغ'; await call('wallet_allocate', { product_id: c.id, user_id: s.id, amount: v * sg, note: val(m.el, 'note') }); toast('تم تحديث الرصيد'); await go('wallets'); } });
  }));
};
