'use strict';
// ---- صفحات الجداول ----
/** صفحة قائمة: بحث، فترة، إحصاءات، جدول، صفحات */
function listPage(el, { title, action, hint, dates, extra = '', buttons = '', heads, row, stats, none, params = () => ({}), open }) {
  let page = 0, rows = [], n = 0;
  el.innerHTML = `<div class="page"><div class="in"><div class="head"><h1>${title}</h1>${buttons}</div><div class="bar"><input type="text" name="q" placeholder="🔍 ${hint}" autocomplete="off">${dates ? `<select name="per" aria-label="الفترة">${opt([['0', 'اليوم'], ['1', 'أمس'], ['7', 'آخر 7 أيام'], ['m', 'هذا الشهر'], ['all', 'كل الأيام'], ['x', 'فترة محددة']], dates)}</select><input type="date" name="from" aria-label="من"><input type="date" name="to" aria-label="إلى">` : ''}${extra}</div><div class="stats"></div><div id="tb"></div><div class="pager"></div></div></div>`;
  const q = $('[name=q]', el);
  const per = () => { if (!dates) return {}; const v = val(el, 'per'); return { from: v === '0' ? day() : v === '1' ? day(-1) : v === '7' ? day(-6) : v === 'm' ? day().slice(0, 8) + '01' : v === 'x' ? val(el, 'from') : '', to: v === '1' ? day(-1) : v === 'x' ? val(el, 'to') : '' }; };
  const load = () => run(async () => {
    const k = ++n; if (dates) $$('[type=date]', el).forEach(x => x.hidden = val(el, 'per') !== 'x');
    const r = await call(action, { q: q.value.trim(), page, ...per(), ...params(el) }); if (k !== n || !el.isConnected) return;
    rows = r.rows; const pages = Math.max(1, Math.ceil(r.count / 50)); if (page >= pages) { page = pages - 1; return load(); }
    $('.stats', el).innerHTML = stats ? stats(r) : ''; $('#tb', el).innerHTML = table(heads, rows.map((x, i) => tr(row(x), `data-i="${i}" ${open ? 'class="go" tabindex="0"' : ''}`)), none);
    $('.pager', el).innerHTML = pages > 1 ? `<button type="button" class="lite s" data-pg="-1" ${page ? '' : 'disabled'}>السابق</button><span>صفحة ${N(page + 1)} من ${N(pages)}</span><button type="button" class="lite s" data-pg="1" ${page + 1 < pages ? '' : 'disabled'}>التالي</button>` : '';
  });
  const reset = () => { page = 0; load(); };
  q.addEventListener('input', debounce(reset, 220)); on(el, 'change', '.bar select,.bar [type=date],.bar [type=checkbox]', reset);
  on(el, 'click', '[data-pg]', b => { page += +b.dataset.pg; load(); });
  const of = t => rows[+t.closest('tr').dataset.i];
  if (open) { on(el, 'click', 'tr.go', (t, e) => { if (!e.target.closest('button')) open(of(t), load); }); on(el, 'keydown', 'tr.go', (t, e) => { if (e.key === 'Enter' && e.target === t) open(of(t), load); }); }
  onScan = code => { q.value = code; reset(); };
  hot = { F2: () => { q.focus(); q.select(); } }; load(); q.focus();
  return { load, of };
}

// ---- المخزن: نموذج طولي بجانب القائمة ----
function stockPage(el) {
  el.innerHTML = `<div class="split"><form class="panel" id="pf"><h2></h2>${inp('الباركود (فارغ = تلقائي)', 'barcode', '', LTR)}${inp('اسم المادة', 'name')}${inp('العدد في المخزن', 'qty', '', 'inputmode="numeric"')}${inp('سعر الشراء', 'cost', '', 'inputmode="numeric"')}${inp('سعر البيع', 'price', '', 'inputmode="numeric"')}${inp('نبّهني إذا وصل العدد إلى', 'min_qty', '', 'inputmode="numeric"')}<button class="gold">💾 حفظ</button><button type="button" class="lite" id="pc">إلغاء التعديل</button></form><div id="ls"></div></div>`;
  const f = $('#pf', el), ls = $('#ls', el), F = ['barcode', 'name', 'qty', 'cost', 'price', 'min_qty'], at = k => $(`[name="${k}"]`, f); let id = 0;
  const p = listPage(ls, {
    title: '📦 المخزن', action: 'products', hint: 'اسم المادة أو الباركود', extra: chk('الناقص فقط', 'low'),
    params: e => ({ low: val(e, 'low') }), heads: ['المادة', 'الباركود', 'الشراء', 'البيع', 'العدد', ''], none: 'لا توجد مواد',
    stats: r => stat('عدد المواد', N(r.count)) + (S.me.admin ? stat('القطع', N(r.pieces)) + stat('قيمة المخزن بالشراء', M(r.cost)) + stat('قيمته بالبيع', M(r.price)) : ''),
    row: x => [`<b>${h(x.name)}</b>`, X(x.barcode), N(x.cost), N(x.price), x.qty <= x.min_qty ? `<span class="badge r">${N(x.qty)}</span>` : N(x.qty), act('<button type="button" class="s" data-lab>🏷️ باركود</button> <button type="button" class="lite s" data-ed>تعديل</button> <button type="button" class="lite s" data-rm>حذف</button>')],
  });
  const fill = (x = {}) => { id = x.id || 0; F.forEach(k => at(k).value = k === 'name' || k === 'barcode' ? x[k] || '' : id ? fmt(x[k]) : ''); $('h2', f).textContent = id ? '✏️ تعديل المادة' : '➕ مادة جديدة'; $('#pc', f).hidden = !id; };
  F.forEach((k, i) => at(k).addEventListener('keydown', e => { if (e.key === 'Enter' && i < F.length - 1) { e.preventDefault(); at(F[i + 1]).focus(); at(F[i + 1]).select(); } }));
  f.addEventListener('submit', e => { e.preventDefault(); run(async () => { const n = k => int(val(f, k)); await call('product_save', { id, name: val(f, 'name'), barcode: val(f, 'barcode'), cost: n('cost'), price: n('price'), qty: n('qty'), min_qty: n('min_qty') }); toast(id ? 'حُفظ التعديل' : 'أُضيفت المادة'); fill(); at('barcode').focus(); p.load(); }, $('button.gold', f)); });
  $('#pc', f).onclick = () => { fill(); at('barcode').focus(); };
  // المسح داخل النموذج يملأ خانة الباركود، وخارجه يبحث في القائمة
  const search = onScan; onScan = code => { if (f.contains(document.activeElement)) { at('barcode').value = code; at('name').focus(); } else search(code); };
  on(ls, 'click', '[data-ed]', b => { fill(p.of(b)); at('name').focus(); at('name').select(); });
  on(ls, 'click', '[data-lab]', b => labelsDialog([p.of(b)]));
  on(ls, 'click', '[data-rm]', b => { const x = p.of(b); ask('حذف المادة', `ستُحذف «${x.name}» من المخزن. الفواتير القديمة تبقى كما هي.`, '🗑️ حذف', async () => { await call('product_delete', { id: x.id }); if (id === x.id) fill(); p.load(); }); });
  fill();
}

// ---- سجل البيع ----
const saleTag = x => (x.returned ? (x.returned >= x.total && x.total ? '<span class="badge r">مرتجعة</span> ' : '<span class="badge r">فيها مرتجع</span> ') : '') + (x.debt ? '<span class="badge g">دين</span>' : '<span class="badge">نقدي</span>');
const salesPage = el => listPage(el, {
  title: '🧾 سجل البيع', action: 'sales', hint: 'رقم الفاتورة أو اسم الزبون أو هاتفه', dates: '0', heads: ['الرقم', 'الوقت', 'الزبون', 'القطع', 'المجموع', 'الدين', 'البائع', 'النوع'], none: 'لا توجد فواتير في هذه الفترة',
  stats: r => stat('الفواتير', N(r.count)) + stat('المبيعات', M(r.total)) + (r.discount ? stat('الخصومات', M(r.discount)) : '') + stat('ديون البيع', M(r.debt)) + ('cash' in r ? stat('المرتجع', M(r.returned)) + stat('تسديد ديون', M(r.settled)) + stat('المقبوض نقداً', M(r.cash)) : '') + ('profit' in r ? stat('الربح', M(r.profit)) : ''),
  row: x => [`<b>${N(x.id)}</b>`, T(x.at), h(x.name) || '<span class="muted">زبون نقدي</span>', N(x.pieces), N(x.total), x.debt ? N(x.debt) : '-', h(x.user), saleTag(x)],
  open: (x, load) => run(async () => saleDialog(await call('sale', { id: x.id }), load)),
});
function saleDialog(v, done = () => 0) {
  const left = v.items.some(i => i.qty > i.returned);
  const m = modal({
    title: `فاتورة رقم ${v.id}`, wide: true,
    extra: `<button type="button" id="pr">🖨️ طباعة الوصل</button>${left ? '<button type="button" class="lite" id="rt">↩️ إرجاع مواد</button>' : ''}`,
    body: `<div class="meta"><div>الوقت: ${T(v.at)}</div><div>البائع: <b>${h(v.user)}</b></div><div>الزبون: <b>${h(v.name) || 'زبون نقدي'}</b></div><div>الهاتف: ${X(v.phone)}</div></div>
      ${table(['المادة', 'الباركود', 'العدد', 'السعر', 'المجموع', 'المرتجع'], v.items.map(i => tr([h(i.name), X(i.barcode), N(i.qty), N(i.price), N(i.qty * i.price), `<span class="done">${i.returned ? N(i.returned) : '-'}</span><input type="text" inputmode="numeric" name="r${i.id}" value="0" aria-label="عدد المرتجع من ${h(i.name)}" hidden ${i.qty > i.returned ? '' : 'disabled'}>`])))}
      <div style="margin-top:12px">${v.discount ? `<div class="tot"><span>قبل الخصم</span><span>${M(v.total + v.discount)}</span></div><div class="tot"><span>الخصم</span><span>${M(v.discount)}</span></div>` : ''}<div class="tot"><span>المجموع</span><span>${M(v.total)}</span></div>${v.debt ? `<div class="tot"><span>المدفوع عند البيع</span><span>${M(v.paid)}</span></div><div class="tot red"><span>سُجل ديناً</span><span>${M(v.debt)}</span></div>` : ''}${v.returns.map(r => `<div class="tot red"><span>مرتجع ${T(r.at)} (${h(r.user)})</span><span>${M(r.cash + r.debt)}</span></div>`).join('')}</div>`,
  });
  $('#pr', m.el).onclick = e => run(() => printSale(v), e.currentTarget);
  const rt = $('#rt', m.el); let armed = false;
  if (rt) rt.onclick = () => {
    if (!armed) { armed = true; $$('.done', m.el).forEach(x => x.hidden = true); $$('td input', m.el).forEach(x => x.hidden = false); rt.textContent = '↩️ تأكيد الإرجاع'; rt.className = 'bad'; const f = $('td input:not([disabled])', m.el); f.focus(); f.select(); return toast('اكتب عدد القطع المرتجعة ثم اضغط تأكيد'); }
    run(async () => { const r = await call('sale_return', { id: v.id, items: v.items.filter(i => i.qty > i.returned).map(i => ({ id: i.id, qty: int(val(m.el, 'r' + i.id), 'عدد المرتجع') })) }); m.close(); done(); saleDialog(r, done); toast([r.back_cash && `أعد للزبون ${fmt(r.back_cash)} نقداً`, r.back_debt && `خُصم ${fmt(r.back_debt)} من دينه`].filter(Boolean).join('، ') || 'تم الإرجاع'); }, rt);
  };
}

// ---- سجل الشراء ----
const buysPage = el => listPage(el, {
  title: '📥 سجل الشراء', action: 'buys', hint: 'رقم القائمة أو اسم المجهز أو هاتفه', dates: 'm', heads: ['الرقم', 'الوقت', 'المجهز', 'القطع', 'المجموع', 'المستخدم', 'ملاحظات', ''], none: 'لا توجد مشتريات في هذه الفترة',
  stats: r => stat('القوائم', N(r.count)) + stat('مجموع الشراء', M(r.total)),
  row: x => [`<b>${N(x.id)}</b>`, T(x.at), h(x.supplier) || '-', N(x.pieces), N(x.total), h(x.user), h(x.notes) || '-', x.cancelled ? '<span class="badge r">ملغاة</span>' : ''],
  open: (x, load) => run(async () => buyDialog(await call('buy', { id: x.id }), load)),
});
function buyDialog(v, done = () => 0) {
  const m = modal({
    title: `قائمة شراء رقم ${v.id}${v.cancelled ? ' (ملغاة)' : ''}`, wide: true, extra: `<button type="button" id="lb">🏷️ طباعة باركود المواد</button>${v.cancelled ? '' : '<button type="button" class="lite" id="cn">إلغاء القائمة</button>'}`,
    body: `<div class="meta"><div>الوقت: ${T(v.at)}</div><div>المستخدم: <b>${h(v.user)}</b></div><div>المجهز: <b>${h(v.supplier) || '-'}</b></div><div>الهاتف: ${X(v.phone)}</div>${v.notes ? `<div>ملاحظات: ${h(v.notes)}</div>` : ''}</div>${table(['المادة', 'الباركود', 'العدد', 'سعر الشراء', 'سعر البيع', 'المجموع'], v.items.map(i => tr([h(i.name), X(i.barcode), N(i.qty), N(i.cost), N(i.price), N(i.qty * i.cost)])))}<div class="tot" style="margin-top:12px"><span>المجموع (${N(v.pieces)} قطعة)</span><span>${M(v.total)}</span></div>`,
  });
  $('#lb', m.el).onclick = () => { m.close(); labelsDialog(v.items.filter(i => i.barcode).map(i => ({ ...i, copies: Math.min(i.qty, 500) }))); };
  const c = $('#cn', m.el); if (c) c.onclick = () => ask('إلغاء قائمة الشراء', 'ستُسحب كميات هذه القائمة من المخزن.', 'إلغاء القائمة', async () => { const r = await call('buy_cancel', { id: v.id }); m.close(); done(); toast('أُلغيت القائمة وسُحبت كمياتها'); setTimeout(() => buyDialog(r, done)); });
}

// ---- المديونون ----
const KIND = { sale: 'بيع بالدين', pay: 'تسديد', return: 'إرجاع بضاعة', add: 'دين مسجل يدوياً', edit: 'تعديل المبلغ', delete: 'حذف الدين' };
function debtorsPage(el) {
  const p = listPage(el, {
    title: '📒 المديونون', action: 'debtors', hint: 'اسم المديون أو هاتفه', heads: ['الاسم', 'الهاتف', 'الدين', 'آخر حركة', ''], none: 'لا يوجد مديونون', buttons: '<button type="button" class="gold" id="new">➕ تسجيل دين</button>',
    stats: r => stat('عدد المديونين', N(r.count)) + stat('مجموع الديون', M(r.total)),
    row: x => [`<b>${h(x.name)}</b>`, X(x.phone), `<b class="red">${M(x.balance)}</b>`, T(x.last), act('<button type="button" class="s" data-pay>💵 استلام مبلغ</button> <button type="button" class="lite s" data-ed>تعديل</button> <button type="button" class="lite s" data-rm>حذف</button>')],
    open: x => account(x.id),
  });
  const after = r => { p.load(); toast(`سُجل. الدين المتبقي ${fmt(r.balance)}`); printCanvas(drawPayment(r)).catch(e => toast(`سُجل المبلغ لكن الوصل لم يُطبع. ${why(e)}`, true)); };
  on(el, 'click', '[data-pay]', b => { const x = p.of(b); modal({
    title: `استلام مبلغ من ${x.name}`, ok: '💾 حفظ وطباعة وصل', body: `<p>الدين الحالي: <b class="red">${M(x.balance)}</b></p>${inp('المبلغ الذي أعطاه', 'amount', '', 'inputmode="numeric"')}<p>المتبقي بعده: <b id="lf">${M(x.balance)}</b></p>${inp('ملاحظة', 'note')}`,
    onOpen: m => $('[name=amount]', m.el).addEventListener('input', e => { let v = x.balance; try { v -= int(e.target.value); } catch { } $('#lf', m.el).innerHTML = v < 0 ? '<span class="red">المبلغ أكبر من الدين</span>' : M(v); }),
    onOk: async m => after(await call('debt_change', { pay: true, id: x.id, amount: int(val(m.el, 'amount'), 'المبلغ'), note: val(m.el, 'note') })),
  }); });
  on(el, 'click', '[data-ed]', b => { const x = p.of(b); modal({ title: 'تعديل حساب المديون', ok: '💾 حفظ', body: `${inp('الاسم', 'name', x.name)}${inp('رقم الهاتف', 'phone', x.phone, LTR)}${inp('مبلغ الدين', 'balance', fmt(x.balance), 'inputmode="numeric"')}<p class="muted sm">غيّر المبلغ هنا لتصحيح خطأ فقط. إذا أعطاك الزبون نقوداً فاستعمل «استلام مبلغ» حتى تُحسب في المقبوض.</p>`, onOk: async m => { await call('debtor_save', { id: x.id, name: val(m.el, 'name'), phone: digits(val(m.el, 'phone')), balance: int(val(m.el, 'balance'), 'مبلغ الدين') }); toast('حُفظ التعديل'); p.load(); } }); });
  on(el, 'click', '[data-rm]', b => { const x = p.of(b); ask('حذف المديون', `سيُلغى دين «${x.name}» وقدره ${fmt(x.balance)} ويختفي من القائمة، ولن يُحسب مبلغاً مقبوضاً. فواتيره تبقى في سجل البيع.`, '🗑️ حذف', async () => { await call('debtor_delete', { id: x.id }); toast('حُذف المديون'); p.load(); }); });
  /** تفاصيل الحساب، وفيها حذف تسديد أُدخل خطأً */
  const account = id => run(async () => {
    const c = await call('debtor', { id });
    const m = modal({ title: `حساب ${c.name}`, wide: true, body: `<p>الدين الحالي: <b class="red">${M(c.balance)}</b></p>${table(['الوقت', 'الحركة', 'المبلغ', 'المستخدم', 'ملاحظة', ''], c.rows.map(x => tr([T(x.at), KIND[x.kind] + (x.sale_id ? ` <span class="muted sm">فاتورة ${N(x.sale_id)}</span>` : ''), `<b class="${x.amount > 0 ? 'red' : 'grn'}">${x.amount > 0 ? '+' : '−'} ${N(Math.abs(x.amount))}</b>`, h(x.user), h(x.note) || '-', act(x.kind === 'pay' || x.kind === 'add' ? `<button type="button" class="lite s" data-mv="${x.id}">حذف</button>` : '')])))}` });
    on(m.el, 'click', '[data-mv]', b => ask('حذف الحركة', 'سيُحذف هذا المبلغ ويرجع الدين كما كان قبله.', '🗑️ حذف', async () => { await call('movement_delete', { id: +b.dataset.mv }); m.close(); p.load(); setTimeout(() => account(id)); }));
  });
  $('#new', el).onclick = () => modal({ title: 'تسجيل دين بلا فاتورة', ok: '💾 حفظ', body: `${inp('اسم المديون', 'name')}${inp('رقم الهاتف', 'phone', '', LTR)}${inp('المبلغ', 'amount', '', 'inputmode="numeric"')}${inp('ملاحظة', 'note')}`, onOk: async m => after(await call('debt_change', { name: val(m.el, 'name'), phone: digits(val(m.el, 'phone')), amount: int(val(m.el, 'amount'), 'المبلغ'), note: val(m.el, 'note') })) });
}

// ---- المستخدمون ----
function usersPage(el) {
  hot = {}; onScan = null; let list = [];
  el.innerHTML = '<div class="page"><div class="in"><div class="head"><h1>👥 المستخدمون</h1><button type="button" class="gold" id="new">➕ مستخدم جديد</button></div><div id="tb"></div></div></div>';
  const load = () => run(async () => { list = await call('users'); $('#tb', el).innerHTML = table(['الاسم', 'الصلاحيات', 'الحالة', ''], list.map((u, i) => tr([`<b>${h(u.name)}</b>`, u.admin ? '<span class="badge g">مدير: كل الصلاحيات</span>' : ['البيع', ...S.perms.filter(p => u.perms.split(',').includes(p.key)).map(p => p.name)].map(t => `<span class="badge">${h(t)}</span>`).join(' '), u.active ? 'فعال' : '<span class="badge r">موقوف</span>', act(`<button type="button" class="lite s" data-u="${i}">تعديل</button>`)]))); });
  const edit = u => modal({
    title: u.id ? 'تعديل المستخدم' : 'مستخدم جديد', ok: '💾 حفظ',
    body: `${inp('الاسم', 'name', u.name)}${inp(u.id ? 'كلمة مرور جديدة (اتركها فارغة لتبقى كما هي)' : 'كلمة المرور', 'password')}${chk('<b>مدير</b> (كل الصلاحيات والإعدادات والأرباح)', 'admin', u.admin)}<div id="pm"><p class="muted sm">البيع متاح لكل مستخدم. أضف ما يحتاجه:</p>${S.perms.map(p => chk(`<b>${h(p.name)}</b> <span class="muted sm">${h(p.about)}</span>`, 'p_' + p.key, (u.perms || '').split(',').includes(p.key))).join('')}</div>${u.id ? chk('الحساب فعال', 'active', u.active) : ''}`,
    onOpen: m => { const c = $('[name=admin]', m.el), f = () => $('#pm', m.el).hidden = c.checked; c.onchange = f; f(); },
    onOk: async m => { await call('user_save', { id: u.id || 0, name: val(m.el, 'name'), password: val(m.el, 'password'), admin: val(m.el, 'admin'), active: u.id ? val(m.el, 'active') : true, perms: S.perms.map(p => p.key).filter(k => val(m.el, 'p_' + k)) }); toast('حُفظ المستخدم'); load(); },
  });
  $('#new', el).onclick = () => edit({}); on(el, 'click', '[data-u]', b => edit(list[+b.dataset.u])); load();
}

// ---- الإعدادات ----
async function settingsPage(el) {
  hot = {}; onScan = null; const s = S.set, admin = S.me.admin, list = await native('printers').catch(() => []), cur = pref.get('printer');
  const all = !cur || list.includes(cur) ? list : [cur, ...list];
  el.innerHTML = `<div class="page"><div class="in"><div class="head"><h1>⚙️ الإعدادات</h1></div>
    <form class="card" id="f1"><h3>🖨️ طابعة الوصل</h3><div class="g2">${sel('الطابعة', 'printer', [['', 'نافذة طباعة ويندوز في كل مرة'], ...all.map(p => [p, p])], cur)}${sel('عرض الورق', 'width', [['80', '80 مم'], ['58', '58 مم']], pref.get('width', '80'))}</div><p class="muted sm">اختر الطابعة الحرارية حتى يُطبع الوصل فور الحفظ بلا أي نافذة. إن طبعت رموزاً غير مفهومة فاختر «نافذة طباعة ويندوز».</p><button class="gold">💾 حفظ</button> <button type="button" class="lite" id="tst">طباعة تجربة</button></form>
    ${admin ? `<form class="card" id="f2"><h3>🏪 المحل والوصل</h3><div class="g2">${inp('اسم المحل', 'store_name', s.store_name)}${inp('سطر تحت الاسم', 'store_sub', s.store_sub)}${inp('الهاتف', 'store_phone', s.store_phone, LTR)}${inp('العنوان', 'store_address', s.store_address)}${inp('عبارة أسفل الوصل', 'footer', s.footer)}${inp('رمز العملة', 'currency', s.currency)}</div>${chk('السماح ببيع مادة عددها في المخزن صفر', 'oversell', s.oversell === '1')}<button class="gold">💾 حفظ</button></form>` : ''}
    <form class="card" id="f3"><h3>🔑 تغيير كلمة مروري</h3><div class="g2">${inp('الحالية', 'old').replace('type="text"', 'type="password"')}${inp('الجديدة', 'password').replace('type="text"', 'type="password"')}</div><button class="gold">تغيير</button></form>
    ${admin ? '<div class="card"><h3>💾 النسخ الاحتياطي</h3><p class="muted sm">تُؤخذ نسخة تلقائية كل يوم عند أول دخول. انسخ المجلد إلى قرص خارجي بين فترة وأخرى.</p><p class="sel sm" id="dir"></p><button type="button" class="gold" id="bk">أخذ نسخة الآن</button><div id="bl" style="margin-top:12px"></div></div>' : ''}</div></div>`;
  const savePr = () => { pref.set('printer', val(el, 'printer')); pref.set('width', val(el, 'width')); };
  const form = (id, fn) => { const f = $(id, el); if (f) f.addEventListener('submit', e => { e.preventDefault(); run(() => fn(f), $('button.gold', f)); }); };
  form('#f1', () => { savePr(); toast('حُفظ إعداد الطابعة'); });
  $('#tst', el).onclick = e => run(async () => { savePr(); await printSale({ id: 0, at: `${day()} 12:00:00`, user: S.me.name, name: '', phone: '', total: 25000, paid: 25000, debt: 0, returned: 0, items: [{ name: 'وصل تجريبي', qty: 1, returned: 0, price: 25000 }] }); }, e.currentTarget);
  form('#f2', async f => { const o = {}; for (const k of ['store_name', 'store_sub', 'store_phone', 'store_address', 'footer', 'currency']) o[k] = val(f, k); o.oversell = val(f, 'oversell') ? '1' : '0'; await call('settings_save', o); S.set = o; $('.brand span').textContent = o.store_name; toast('حُفظت الإعدادات'); });
  form('#f3', async f => { await call('password_change', { old: val(f, 'old'), password: val(f, 'password') }); f.reset(); toast('تغيرت كلمة المرور'); });
  if (!admin) return;
  const load = () => run(async () => { const r = await call('backup_list'); $('#dir', el).textContent = r.dir; $('#bl', el).innerHTML = table(['النسخة', 'الحجم', ''], r.files.slice(0, 20).map(f => tr([X(f.file), `${N(Math.ceil(f.size / 1024))} ك.ب`, act(`<button type="button" class="lite s" data-rs="${h(f.file)}">استعادة</button>`)])), 'لا توجد نسخ بعد'); });
  $('#bk', el).onclick = e => run(async () => { await call('backup_now'); toast('أُخذت النسخة'); load(); }, e.currentTarget);
  on(el, 'click', '[data-rs]', b => ask('استعادة نسخة', 'ستعود كل البيانات كما كانت وقت هذه النسخة. تُؤخذ نسخة من الوضع الحالي أولاً.', 'استعادة', async () => { await call('backup_restore', { file: b.dataset.rs }); S.me = null; S.token = ''; toast('تمت الاستعادة. سجّل الدخول.'); boot(); }));
  load();
}
