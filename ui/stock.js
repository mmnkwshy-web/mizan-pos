'use strict';
// ---- إدارة المواد ----
const codes = s => digits(s).split(/[\s,;،]+/).filter(Boolean);
const extraRow = (e = {}, c) => `<div class="row" data-ex style="margin-bottom:7px;flex-wrap:nowrap">${inp('label', e.label, 'placeholder="الاسم (جملة...)" style="width:50%"')}${inp('price', e.price ? plain(e.price, c) : '', 'inputmode="decimal" placeholder="السعر" style="width:35%"')}<button type="button" class="btn-danger s" data-exd aria-label="حذف">✕</button></div>`;
const markupText = c => c.markup_type === 'fixed' ? M(c.markup, c.cur) : `<span class="num">${c.markup / 100}%</span>`;
const markupFields = c => `<div class="g2"><div>${fld('طريقة الربح', sel('markup_type', [['percent', 'نسبة مئوية %'], ['fixed', 'مبلغ ثابت لكل عملية']], c.markup_type))}</div><div>${fld('الربح', inp('markup', c.id ? (c.markup_type === 'fixed' ? plain(c.markup, c.cur) : c.markup / 100) : '', 'inputmode="decimal"'))}</div></div>`;
const readMarkup = (r, cur) => { const markup_type = val(r, 'markup_type'); if (markup_type === 'fixed') return { markup_type, markup: toMoney(val(r, 'markup'), cur) }; const v = Number(flat(val(r, 'markup')) || 0); if (!(v >= 0 && v <= 100)) throw 'نسبة الربح يجب ألا تتجاوز 100%'; return { markup_type, markup: Math.round(v * 100) }; };

/** نموذج مادة عادية أو خط أو بطاقة رصيد */
function productForm(f, p, deps, done) {
  const isL = () => { const d = deps.find(d => d.id === +val(f, 'department_id')); return !!d && !!d.is_lines; };
  f.innerHTML = `${p.id ? '' : fld('نوع المادة', sel('type', [['', '📦 مادة عادية (بالقطعة)'], ['bal', '💳 بطاقة رصيد']]))}${fld('اسم المادة', inp('name', p.name))}<div class="g2"><div>${fld('القسم', sel('department_id', deps.map(d => [d.id, (d.is_lines ? '📱 ' : '') + d.name]), p.department_id))}</div><div>${fld('العملة', sel('cur', CUR(), p.cur))}</div></div>
    <div data-n><div class="g2"><div>${fld('سعر الشراء', inp('buy', p.id ? plain(p.buy, p.cur) : '', 'inputmode="decimal"'))}</div><div>${fld('سعر البيع', inp('sell', p.id ? plain(p.sell, p.cur) : '', 'inputmode="decimal"'))}</div></div>
    <label>أسعار بيع إضافية <span class="muted" style="font-weight:400">(اختياري — يختار الموظف السعر عند البيع)</span></label><div id="ex">${(p.extra || []).map(e => extraRow(e, p.cur)).join('')}</div><button type="button" class="btn-secondary s" id="exa" style="margin-bottom:12px">➕ إضافة سعر بيع آخر</button>
    <div data-s>${fld('الكمية في المخزن', inp('stock', p.id ? p.stock : 1, 'inputmode="numeric"'))}</div><div data-l>${p.id ? '' : fld('السيريالات <span class="muted">(امسحها واحداً بعد الآخر، أو أضفها لاحقاً من مخزن الخطوط)</span>', '<textarea name="serials" rows="4" dir="ltr"></textarea>')}</div>
    ${fld('الباركود <span class="muted" style="font-weight:400">(فارغ = توليد تلقائي)</span>', inp('barcode', p.barcode, 'placeholder="امسح الباركود أو اتركه فارغاً"'))}<label>صورة المادة (اختياري)</label><div class="row" style="margin-bottom:12px"><img id="im" alt="" style="max-width:90px;max-height:70px;border-radius:6px" ${p.img ? `data-img="${p.id}:${p.img}"` : 'hidden'}><label class="btn-secondary" style="margin:0">اختيار صورة<input type="file" accept="image/*" hidden></label><button type="button" class="btn-danger s" id="imx" ${p.img ? '' : 'hidden'}>إزالة</button></div></div>
    <div data-b>${markupFields({})}${fld('الرصيد الابتدائي', inp('amount', '', 'inputmode="decimal"'))}</div><button class="btn-success" style="width:100%">${p.id ? '💾 حفظ التعديلات' : '💾 إضافة للمخزن'}</button>`;
  let image;
  const sy = () => { const b = val(f, 'type') === 'bal', l = isL(); $('[data-n]', f).hidden = b; $('[data-b]', f).hidden = !b; $('[data-s]', f).hidden = l; $('[data-l]', f).hidden = !l; }; sy();
  f.onchange = e => { if (/type|department_id/.test(e.target.name)) sy(); };
  $('#exa', f).onclick = () => { $('#ex', f).insertAdjacentHTML('beforeend', extraRow()); };
  f.onclick = e => { const b = e.target.closest('[data-exd]'); if (b) b.closest('[data-ex]').remove(); };
  const setImg = d => { image = d; const i = $('#im', f); i.hidden = $('#imx', f).hidden = !d; if (d) i.src = d; };
  $('input[type=file]', f).onchange = e => e.target.files[0] && run(async () => setImg(await readImage(e.target.files[0], 420))); $('#imx', f).onclick = () => setImg('');
  if (p.img) run(() => loadImages(f));
  enter($('[name=barcode]', f), () => { });
  f.onsubmit = e => {
    e.preventDefault();
    run(async () => {
      const cur = val(f, 'cur'), o = { name: val(f, 'name'), department_id: +val(f, 'department_id'), cur };
      if (val(f, 'type') === 'bal') { await call('balance_action', { do: 'create', ...o, ...readMarkup(f, cur), amount: toMoney(val(f, 'amount'), cur) }); toast('أُضيفت بطاقة الرصيد'); return done(); }
      Object.assign(o, { id: p.id || 0, buy: toMoney(val(f, 'buy'), cur), sell: toMoney(val(f, 'sell'), cur), stock: isL() ? 0 : toInt(val(f, 'stock')), barcode: val(f, 'barcode'), extra: $$('[data-ex]', f).map(r => ({ label: val(r, 'label'), price: toMoney(val(r, 'price'), cur) })).filter(x => x.price) });
      if (image !== undefined) o.image = image; if (isL() && !p.id) o.serials = codes(val(f, 'serials'));
      const r = await call('product_save', o); toast(p.id ? 'حُفظت التعديلات' : r.serials ? `أُضيفت المادة ومعها ${r.serials.added} خط` : 'أُضيفت المادة'); if (r.serials && r.serials.dups.length) toast(`تم تجاهل ${r.serials.dups.length} سيريال مكرر`, true); await done(r.id);
    }, $('button.btn-success', f));
  };
}
const editProduct = (id, deps, done) => run(async () => { const p = await call('product', { id }); const m = modal({ title: `✏️ تعديل المادة: ${p.name}`, body: '<div id="pf"></div>' }); const old = $('form', m.el), f = document.createElement('form'); old.replaceWith(f); f.className = old.className; const hd = $('header', old); const box = document.createElement('div'); productForm(f, p, deps, async () => { m.close(); await done(); }); f.prepend(hd); void box; $('[name=name]', f).focus(); });

PAGES.materials = async el => {
  const deps = await call('departments'); let D, page = 1;
  el.innerHTML = `<div class="side"><form class="card"></form><div class="card"><div class="row" style="justify-content:space-between;margin-bottom:10px"><h3 id="ti" style="margin:0"></h3><span class="sm muted" id="pc"></span></div><div class="row" style="margin-bottom:10px">${inp('q', '', 'class="grow" placeholder="🔍 ابحث باسم المادة أو الباركود..."')}${sel('dept', [[0, 'كل الأقسام'], ...deps.map(d => [d.id, d.name])], 0, 'style="width:160px"')}${chk('low', 'الناقصة فقط (أقل من 3)')}</div><div id="l"></div><div class="row" id="pg" style="justify-content:center;margin-top:10px"></div></div></div>`;
  const f = $('form', el), load = async () => {
    D = await call('materials', { q: val(el, 'q'), dept: +val(el, 'dept'), low: val(el, 'low'), page });
    $('#ti', el).textContent = `📦 محتويات المخزن (${D.count})`; $('#pc', el).innerHTML = `إجمالي القطع: <b>${N(D.pieces)}</b>${D.finished.length ? ` | <button class="lnk red" id="fin">🚫 المنتهية (${D.finished.length})</button>` : ''}`;
    if ($('#fin', el)) $('#fin', el).onclick = () => finishedDialog(D.finished, deps, load);
    $('#l', el).innerHTML = table(['المادة', 'القسم', 'الباركود', 'الشراء', 'البيع', 'الكمية', 'أُضيف في', ''], D.rows.map(p => tr([`<b>${h(p.name)}</b>${p.is_balance ? ' ' + badge('💳 رصيد', 'g') : ''}`, badge(h(p.department)), X(p.barcode), p.is_balance ? '-' : M(p.buy, p.cur), p.is_balance ? `ربح: ${markupText(p)}` : `<b>${M(p.sell, p.cur)}</b>${p.prices ? ' ' + badge(`+${p.prices} أسعار`) : ''}`, p.is_balance ? `<b>${M(p.pool, p.cur)}</b>` : `<b class="${p.stock < 3 ? 'red' : ''}">${N(p.stock)}</b>`, `<span class="sm">${T(p.created_at)}</span>`, act(p.is_balance ? (can('balances') ? '<button data-go="balances">إدارة الرصيد</button>' : '') : `<button data-e="${p.id}">تعديل</button> <button class="btn-secondary" data-b="${p.id}">باركود</button> <button class="btn-danger" data-x="${p.id}">حذف</button>`)])), val(el, 'q') ? 'لا توجد مواد مطابقة.' : 'المخزن فارغ. أضف أول مادة من النموذج.');
    const n = Math.max(1, Math.ceil(D.count / 50)); $('#pg', el).innerHTML = n > 1 ? `<button class="btn-secondary s" data-p="-1" ${page < 2 ? 'disabled' : ''}>السابق</button><span>${page} / ${n}</span><button class="btn-secondary s" data-p="1" ${page >= n ? 'disabled' : ''}>التالي</button>` : '';
  };
  const fresh = (dep) => productForm(f, { department_id: dep || (deps[0] || {}).id }, deps, async () => { const d = +val(f, 'department_id'); fresh(d); f.insertAdjacentHTML('afterbegin', '<h3>➕ إضافة مادة جديدة</h3>'); await load(); $('[name=name]', f).focus(); });
  fresh(); f.insertAdjacentHTML('afterbegin', '<h3>➕ إضافة مادة جديدة</h3>');
  const again = () => { page = 1; return load(); };
  search(el.querySelector('.card:last-child'), 'q', again); on(el, 'change', '[name=dept],[name=low]', () => run(again));
  on(el, 'click', '[data-p]', b => { page += +b.dataset.p; run(load); });
  on(el, 'click', '[data-e]', b => editProduct(+b.dataset.e, deps, load)); on(el, 'click', '[data-b]', b => labelDialog(D.rows.find(p => p.id === +b.dataset.b)));
  on(el, 'click', '[data-x]', b => delProduct(D.rows.find(p => p.id === +b.dataset.x), load)); await load();
};
const delProduct = (p, done) => ask('حذف المادة', `حذف «${p.name}» نهائياً من المخزن؟ تبقى في الفواتير السابقة.`, '🗑 حذف', async () => { await call('product_delete', { id: p.id }); toast('حُذفت المادة'); await done(); });
const finishedDialog = (l, deps, done) => modal({ title: `🚫 المواد المنتهية (${l.length})`, wide: true, body: `<p class="muted sm">انتهت كميتها فاختفت من نقطة البيع والمخزن. تعود تلقائياً عند تزويد كميتها.</p>${table(['المادة', 'القسم', 'الباركود', ''], l.map(p => tr([`<b>${h(p.name)}</b>`, badge(h(p.department)), X(p.barcode), act(`<button type="button" data-f="${p.id}">✏️ تزويد</button> <button type="button" class="btn-danger" data-fx="${p.id}">🗑 حذف نهائي</button>`)])))}`, onOpen: m => { on(m.el, 'click', '[data-f]', b => { m.close(); editProduct(+b.dataset.f, deps, done); }); on(m.el, 'click', '[data-fx]', b => { m.close(); delProduct(l.find(p => p.id === +b.dataset.fx), done); }); } });

function labelDialog(p) {
  modal({
    title: '🏷️ طباعة ملصق الباركود', body: `<p>المادة: <b>${h(p.name)}</b> | ${X(p.barcode)}</p><div class="g2"><div>${fld('عدد الملصقات', inp('n', 1, 'inputmode="numeric"'))}</div><div>${fld('مقاس الملصق', sel('sz', [['50x30', '50 × 30 مم (القياسي)'], ['40x25', '40 × 25 مم (صغير)'], ['60x40', '60 × 40 مم (كبير)']], pref.get('label', '50x30')))}</div></div><div id="pv" style="display:flex;justify-content:center;background:var(--bg);padding:16px;border-radius:10px;margin-bottom:10px"></div>`, ok: '🖨️ طباعة الآن',
    onOpen: m => { m.html = () => { const [w, hh] = val(m.el, 'sz').split('x'); const d = document.createElement('div'); d.innerHTML = `<div class="lab" style="width:${w}mm;height:${hh}mm"><i>${h(S.settings.store_name)}</i><b>${h(p.name)}</b><svg></svg><strong>السعر: ${M(p.sell, p.cur)}</strong></div>`; Code128.draw($('svg', d), p.barcode, { width: 1.4, height: 28, fontSize: 10 }); return d.innerHTML; }; const up = () => { $('#pv', m.el).innerHTML = m.html(); }; $('[name=sz]', m.el).onchange = up; up(); },
    onOk: m => { const n = toInt(val(m.el, 'n')); if (n < 1 || n > 200) throw 'العدد من 1 إلى 200'; pref.set('label', val(m.el, 'sz')); const [w, hh] = val(m.el, 'sz').split('x'); run(() => printPage(m.html().repeat(n), `size:${w}mm ${hh}mm;margin:0`)); return false; },
  });
}

// ---- المخزن ----
PAGES.inventory = async el => {
  let D, deps, cur = '';
  const load = async () => { [D, deps] = await Promise.all([call('inventory'), call('departments')]); deps = deps.filter(d => !d.is_lines); draw(); };
  const sum = (l, k, c) => l.filter(p => p.cur === c).reduce((a, p) => a + p[k] * p.stock, 0), units = l => l.reduce((a, p) => a + p.stock, 0);
  const rowsOf = () => D.rows.filter(p => cur === 'all' || p.department_id === +cur);
  const tbl = l => table(['المادة', 'القسم', 'الباركود', 'سعر الشراء', 'سعر البيع', 'الرصيد الكلي', 'المحجوز عند الكاشير', 'المتاح للبيع'], l.map(p => tr([`<b>${h(p.name)}</b>`, badge(h(p.department)), X(p.barcode), M(p.buy, p.cur), M(p.sell, p.cur), N(p.stock), `<span class="gld">${N(p.reserved)}</span>`, `<b class="grn">${N(p.stock - p.reserved)}</b>`])), 'لا توجد مواد.');
  const draw = () => {
    const L = rowsOf(), rate = +S.settings.usd_rate || 0, uni = k => sum(L, k, 'main') + Math.round(sum(L, k, 'usd') / 100 * rate);
    el.innerHTML = `<div class="tiles"><button class="tile ${cur === 'all' ? 'on' : ''}" data-d="all"><b>📦 كل المواد</b>عرض مخزن كل الأقسام</button>${deps.map(d => { const l = D.rows.filter(p => p.department_id === d.id); return `<button class="tile ${cur === String(d.id) ? 'on' : ''}" data-d="${d.id}"><b>${h(d.name)}</b>${N(l.length)} مادة · ${N(units(l))} قطعة<div>قيمة البيع: ${MM(sum(l, 'sell', 'main'), sum(l, 'sell', 'usd'))}</div></button>`; }).join('')}</div>
      ${cur ? `<div class="${rate ? 'g4' : 'g3'}" style="margin-bottom:16px"><div class="box"><span class="l">إجمالي القطع في المخزن</span><b>${N(units(L))} قطعة</b></div><div class="box"><span class="l">قيمة المواد (شراء / بيع)</span><b>${amt(sum(L, 'buy', 'main'))} / ${M(sum(L, 'sell', 'main'))}</b></div><div class="box"><span class="l">قيمة مواد الدولار (شراء / بيع)</span><b class="grn">${M(sum(L, 'buy', 'usd'), 'usd')} / ${M(sum(L, 'sell', 'usd'), 'usd')}</b></div>${rate ? `<div class="box"><span class="l">المجموع الكلي الموحّد (شراء / بيع)</span><b class="grn">${amt(uni('buy'))} / ${M(uni('sell'))}</b></div>` : ''}</div>` : ''}
      <div class="side r"><div>${cur ? `<div class="card"><div class="row" style="justify-content:space-between;margin-bottom:10px"><h3 style="margin:0">${cur === 'all' ? 'كل المواد' : h((deps.find(d => d.id === +cur) || {}).name)}</h3><button class="btn-success" id="pr">🖨️ طباعة القائمة</button></div>${inp('q', '', 'placeholder="🔍 ابحث باسم المادة أو الباركود..."')}<div id="l">${tbl(L)}</div></div>` : '<div class="card empty">اضغط على أحد الأقسام أعلاه لعرض موادها ومعلوماتها وطباعتها.</div>'}</div>
      <div class="card" style="border:1.5px solid #e6b8b2"><div class="row" style="justify-content:space-between"><h3>🚫 المواد المنتهية</h3>${badge(D.finished.length, 'r')}</div><p class="sm muted" style="margin:0 0 8px">انتهت كميتها فاختفت من نقطة البيع. تعود تلقائياً عند تزويد كميتها.</p>${D.finished.slice(0, 100).map(p => `<div style="border-bottom:1px solid var(--line);padding:7px 0"><b>${h(p.name)}</b><div class="sm muted">${h(p.department)} · ${X(p.barcode)}</div>${can('admin') ? `<div class="row" style="margin-top:5px"><button class="btn-secondary s" data-e="${p.id}">✏️ تزويد</button><button class="btn-danger s" data-x="${p.id}">🗑 حذف نهائي</button></div>` : ''}</div>`).join('') || '<div class="empty sm">لا توجد مواد منتهية</div>'}</div></div>`;
    const q = $('[name=q]', el); if (q) { q.oninput = () => { const k = digits(q.value).toLowerCase(); $('#l', el).innerHTML = tbl(L.filter(p => p.name.toLowerCase().includes(k) || (p.barcode || '').toLowerCase().includes(k))); }; $('#pr', el).onclick = () => run(() => printReport('قائمة المخزن', `<p>${T(today() + new Date().toTimeString().slice(0, 8).padStart(9))} — ${N(L.length)} مادة، ${N(units(L))} قطعة</p>` + tbl(L))); }
  };
  on(el, 'click', '[data-d]', b => { cur = b.dataset.d; draw(); });
  on(el, 'click', '[data-e]', b => run(async () => editProduct(+b.dataset.e, await call('departments'), load))); on(el, 'click', '[data-x]', b => delProduct(D.finished.find(p => p.id === +b.dataset.x), load)); await load();
};

// ---- مخزن الخطوط ----
const SST = { in_stock: badge('متوفر'), reserved: badge('محجوز (بانتظار الكاشير)', 'g'), sold: badge('مباع', 'x'), damaged: badge('تالف', 'r') }, SSN = { in_stock: 'متوفر', reserved: 'محجوز', sold: 'مباع', damaged: 'تالف' };
PAGES.lines = async (el, p) => {
  let L, sel_ = p.id || 0, added = 0, deps = await call('departments', { all: true });
  el.innerHTML = `<form class="card" id="sf"><label>🔍 بحث بالسيريال أو اسم المادة</label><div class="row">${inp('q', '', 'class="grow" placeholder="اكتب أو امسح السيريال لمعرفة حالته..."')}<button>بحث</button></div></form><div id="r"></div><div class="card"><div class="row" style="justify-content:space-between;margin-bottom:10px"><h3 style="margin:0">📱 مواد الخطوط (مخزن منفصل عن المخزن الأساسي)</h3><button class="btn-success" id="nw">➕ مادة خط جديدة</button></div><div id="l"></div></div><div id="s"></div>`;
  const table_ = (l, x) => table(['السيريال', 'المادة', 'الحالة', 'الفاتورة', 'الزبون', 'أُضيف', ...(x ? [''] : [])], l.map(s => tr([`<b class="num sel">${h(s.serial)}</b>`, h(s.name), SST[s.status], s.invoice_id ? `<button type="button" class="lnk" data-inv="${s.invoice_id}">${X(s.number)}</button>` : '-', h(s.customer) || '-', T(s.at), ...(x ? [act(s.status === 'in_stock' ? `<button class="btn-danger" data-x="${s.id}" aria-label="حذف">🗑</button>` : '')] : [])])), 'لا توجد سيريالات.');
  const list = async () => { L = await call('lines'); $('#l', el).innerHTML = table(['المادة', 'السعر', 'متوفر', 'محجوز', 'مباع', 'تالف', ''], L.map(x => tr([`<b>${h(x.name)}</b>`, M(x.sell, x.cur), `<b class="grn">${N(x.in_stock)}</b>`, N(x.reserved), N(x.sold), N(x.damaged), act(`<button data-s="${x.id}">📷 إضافة بالسكنر / عرض</button> <button class="btn-secondary" data-e="${x.id}">✏️ تعديل المادة</button>`)], x.id === sel_ ? 'style="background:#e3f1e8"' : '')), 'لا توجد مواد خطوط بعد. أنشئ مادة واحدة تضم كل خطوطك.'); };
  const rows = async () => { $('#sr', el).innerHTML = table_(await call('serials', { product_id: sel_, status: val(el, 'st') }), true); };
  const open = async () => {
    const x = L.find(y => y.id === sel_); if (!x) { $('#s', el).innerHTML = ''; return; } added = 0;
    $('#s', el).innerHTML = `<div class="card" style="border:2px solid var(--green-600)"><h3>📷 إضافة بالسكنر — ${h(x.name)}</h3><div class="row"><input type="text" id="sc" class="grow" dir="ltr" style="font-size:1.15rem;min-height:50px" placeholder="ضع المؤشر هنا ثم امسح كل خط بالسكنر..." autocomplete="off"><span class="badge" style="font-size:.95rem;padding:9px 14px" id="ct"></span></div><div id="ls" style="min-height:28px;margin-top:8px;font-weight:700"></div><p class="sm muted">كل مسحة تُحفظ فوراً في المخزن. السيريال المكرر يُرفض مع صوت تنبيه.</p><details><summary style="cursor:pointer;font-weight:700">📋 أو الصق قائمة سيريالات دفعة واحدة</summary><textarea rows="5" dir="ltr" id="pl" style="margin-top:8px"></textarea><button id="pb">إضافة القائمة</button></details></div>
      <div class="card"><div class="row" style="justify-content:space-between;margin-bottom:10px"><h3 style="margin:0">خطوط المادة</h3>${sel('st', [['', 'كل الحالات'], ...Object.entries(SSN)], '', 'style="width:170px"')}</div><div id="sr"></div></div>`;
    const ct = n => { $('#ct', el).innerHTML = `أُضيف الآن: ${added} | المتوفر: ${n}`; }; ct(x.in_stock);
    const c = $('#sc', el), later = debounce(() => run(async () => { await list(); await rows(); }), 900);
    enter(c, () => { const s = digits(c.value); c.value = ''; if (!s) return; run(async () => { const r = await call('serials_add', { product_id: sel_, serials: [s] }), d = r.dups[0]; added += r.added; ct(r.available); beep(d ? 'bad' : 'ok'); $('#ls', el).innerHTML = d ? `<span class="red">❌ ${X(d.serial)} مكرر! موجود مسبقاً (${h(d.name)}${d.status ? ' — ' + SSN[d.status] : ''})</span>` : `<span class="grn">✅ أُضيف ${X(s)}</span>`; later(); }); });
    $('#pb', el).onclick = e => run(async () => { const r = await call('serials_add', { product_id: sel_, serials: codes($('#pl', el).value) }); added += r.added; ct(r.available); $('#pl', el).value = ''; toast(`تمت إضافة ${r.added} سيريال`); if (r.dups.length) toast(`تم تجاهل ${r.dups.length} مكرر: ${r.dups.slice(0, 5).map(d => d.serial).join('، ')}`, true); await list(); await rows(); }, e.currentTarget);
    $('[name=st]', el).onchange = () => run(rows); await rows(); c.focus();
  };
  $('#sf', el).onsubmit = e => { e.preventDefault(); run(async () => { const q = val(el, 'q'); $('#r', el).innerHTML = q.trim() ? `<div class="card"><h3>نتائج البحث</h3>${table_(await call('serials', { q }))}</div>` : ''; }); };
  on(el, 'click', '[data-s]', b => { sel_ = +b.dataset.s; run(async () => { await list(); await open(); $('#s', el).scrollIntoView({ block: 'nearest' }); }); });
  on(el, 'click', '[data-e]', b => editProduct(+b.dataset.e, deps.filter(d => d.is_lines), list)); on(el, 'click', '[data-inv]', b => invoiceDialog(+b.dataset.inv));
  on(el, 'click', '[data-x]', b => ask('حذف السيريال', 'حذف هذا الخط من المخزن؟', '🗑 حذف', async () => { await call('serial_delete', { id: +b.dataset.x }); await list(); await rows(); }));
  $('#nw', el).onclick = () => { const ld = deps.filter(d => d.is_lines); if (!ld.length) return toast('أنشئ قسماً من نوع «خطوط» من صفحة الأقسام أولاً', true); modal({ title: '➕ مادة خط جديدة', ok: '💾 إنشاء المادة', body: `${fld('اسم المادة', inp('name', '', 'placeholder="مثال: خطوط"'))}<div class="g2"><div>${fld('القسم', sel('dep', ld.map(d => [d.id, d.name])))}</div><div>${fld('العملة', sel('cur', CUR()))}</div><div>${fld('سعر الشراء', inp('buy', '', 'inputmode="decimal"'))}</div><div>${fld('سعر البيع', inp('sell', '', 'inputmode="decimal"'))}</div></div>`, onOk: async m => { const g = k => val(m.el, k), cur = g('cur'), sell = toMoney(g('sell'), cur); if (!sell) throw 'اكتب سعر البيع'; const r = await call('product_save', { name: g('name'), department_id: +g('dep'), cur, buy: toMoney(g('buy'), cur), sell }); sel_ = r.id; toast('أُنشئت المادة. امسح الخطوط الآن بالسكنر.'); await list(); m.close(); await open(); } }); };
  await list(); if (!sel_ && L.length === 1) sel_ = L[0].id; await open();
};

// ---- التوالف ----
PAGES.damaged = async el => {
  let D;
  const load = async () => {
    D = await call('damaged'); const bad = D.products.filter(p => p.damaged);
    el.innerHTML = `<form class="card" style="max-width:740px"><h3>تحويل مادة إلى التوالف أو إرجاعها للمخزون</h3>${fld('العملية', sel('dir', [['', '⬇️ تحويل من المخزون إلى التوالف'], ['restore', '⬆️ إرجاع من التوالف إلى المخزون']]))}${fld('المادة', inp('q', '', 'placeholder="🔍 ابحث بالاسم أو الباركود..."'))}<select name="p" size="6" aria-label="المادة"></select><div id="sq"></div>${fld('السبب <span class="red">*</span>', inp('reason', '', 'placeholder="مثال: شاشة مكسورة / عيب مصنعي / تم إصلاحها"'))}<button class="btn-success">💾 تنفيذ</button></form>
      <div class="card"><h3>📦 المواد التالفة حالياً</h3>${table(['المادة', 'الباركود', 'كمية التوالف'], bad.map(p => tr([`<b>${h(p.name)}</b>`, X(p.barcode), `<b class="red">${N(p.damaged)}</b>`])), 'لا توجد مواد تالفة.')}</div><div class="card"><h3>🧾 سجل العمليات (آخر 150)</h3>${table(['الوقت', 'العملية', 'المادة', 'الكمية', 'السبب', 'بواسطة'], D.log.map(l => tr([T(l.at), l.dir === 'restore' ? badge('إرجاع للمخزون') : badge('إلى التوالف', 'r'), h(l.name), `<b>${N(l.qty)}</b>`, h(l.reason), h(l.user)])), 'لا توجد عمليات.')}</div>`;
    const f = $('form', el), back = () => val(f, 'dir') === 'restore', free = p => back() ? p.damaged : p.stock - p.reserved;
    const extra = () => { const p = D.products.find(x => x.id === +val(f, 'p')); $('#sq', f).innerHTML = !p ? '' : p.is_lines ? fld('السيريال <span class="muted">(قطعة واحدة)</span>', sel('serial', D.serials.filter(s => s.product_id === p.id && s.status === (back() ? 'damaged' : 'in_stock')).map(s => [s.serial, s.serial]))) : fld(`الكمية (المتاح: ${free(p)})`, inp('qty', 1, 'inputmode="numeric"')); };
    const list = () => { const k = digits(val(f, 'q')).toLowerCase(); $('[name=p]', f).innerHTML = opt(D.products.filter(p => free(p) > 0 && (p.name.toLowerCase().includes(k) || (p.barcode || '').toLowerCase().includes(k))).slice(0, 300).map(p => [p.id, `${p.is_lines ? '📱 ' : ''}${p.name} — المتاح: ${p.stock - p.reserved} | توالف: ${p.damaged}`])); $('[name=p]', f).selectedIndex = 0; extra(); };
    $('[name=q]', f).oninput = list; $('[name=dir]', f).onchange = list; $('[name=p]', f).onchange = extra; list(); enter($('[name=q]', f), () => { });
    f.onsubmit = e => { e.preventDefault(); run(async () => { if (!val(f, 'p')) throw 'اختر المادة'; await call('damaged_move', { product_id: +val(f, 'p'), dir: val(f, 'dir'), qty: toInt(val(f, 'qty')), serial: val(f, 'serial'), reason: val(f, 'reason') }); toast('تم تنفيذ العملية'); await load(); }, $('button', f)); };
  };
  await load();
};

// ---- الجرد ----
PAGES.stocktake = async el => {
  const [deps, sheets] = await Promise.all([call('departments'), call('sheets')]); let tab = 'new';
  const home = () => {
    const l = deps.filter(d => !d.is_lines);
    el.innerHTML = `<div class="tabs"><button class="${tab === 'new' ? 'on' : ''}" data-t="new">➕ جرد جديد</button><button class="${tab === 'old' ? 'on' : ''}" data-t="old">📂 الجرد المحفوظ (${sheets.length})</button></div>${tab === 'new' ? `<div class="card"><h3>1️⃣ اختر القسم الذي ستجرده</h3><div class="tiles" style="margin:0">${l.map(d => `<button class="tile" data-d="${d.id}" style="text-align:center;padding:24px 16px;border-top:3px solid var(--gold)"><b>${h(d.name)}</b>${N(d.products)} مادة${pref.get(`take_${S.me.id}_${d.id}`) ? `<div>${badge('جرد غير مكتمل', 'g')}</div>` : ''}</button>`).join('') || '<div class="empty">لا توجد أقسام متاحة لك. راجع المدير.</div>'}</div></div>` : `<div class="card">${table(['#', 'عنوان الجرد', 'القسم', 'عدد المواد', 'بواسطة', 'التاريخ', 'الحالة', ''], sheets.map(s => tr([s.id, `<b>${h(s.title)}</b>`, h(s.department), N(s.items), h(s.user), T(s.at), s.applied_at ? badge('طُبق على المخزن') : badge('محفوظ', 'g'), act(`<button data-s="${s.id}">👁 فتح التقرير</button>`)])), 'لا توجد صفحات جرد محفوظة بعد.')}</div>`}`;
  };
  on(el, 'click', '[data-t]', b => { tab = b.dataset.t; home(); }); on(el, 'click', '[data-s]', b => go('sheet', { id: +b.dataset.s }));
  on(el, 'click', '[data-d]', b => run(async () => scanView(el, deps.find(d => d.id === +b.dataset.d), await call('stocktake', { dept: +b.dataset.d }), home), b)); home();
};
function scanView(root, dep, all, home) {
  const key = `take_${S.me.id}_${dep.id}`, el = document.createElement('div'); let C = {}, sub = 'counted', last = null;
  try { C = JSON.parse(pref.get(key, '{}')); } catch { }
  for (const k of Object.keys(C)) if (!all.some(p => p.id === +k)) delete C[k];
  root.replaceChildren(el);
  el.innerHTML = `<div class="row" style="justify-content:space-between;margin-bottom:12px"><h2 style="margin:0">🏷️ جرد قسم: <span class="gld">${h(dep.name)}</span></h2><div class="row"><button class="btn-secondary" id="bk">↩ تغيير القسم</button><button class="btn-success" id="fn">✅ إنهاء وحفظ الجرد</button></div></div><div class="g4" id="st" style="margin-bottom:14px"></div>
    <div class="card" style="border:2px solid var(--green-600)"><div class="row" style="align-items:flex-end"><input type="text" id="sc" class="grow" style="font-size:1.2rem;min-height:54px" placeholder="امسح الباركود هنا ثم Enter..." autocomplete="off"><div>${fld('الكمية لكل مسحة', inp('mult', 1, 'inputmode="numeric" style="width:120px;margin:0"'))}</div><button id="ad">إضافة</button></div><p class="sm muted" style="margin:6px 0 0">كل مسحة تزيد عدد المادة بمقدار الكمية. يمكنك أيضاً كتابة اسم المادة. يُحفظ العد على هذه الحاسبة تلقائياً.</p><div id="ls" style="font-weight:700;min-height:26px"></div></div>
    <div class="card"><div class="tabs"><button data-u="counted">تم جردها</button><button data-u="rest">لم تُجرد بعد</button><button data-u="diff">الفروقات فقط</button></div><div id="l"></div></div>`;
  const has = p => C[p.id] != null, live = () => all.filter(p => p.stock > 0 || has(p)), diff = p => C[p.id] - p.stock;
  const draw = () => {
    pref.set(key, Object.keys(C).length ? JSON.stringify(C) : null);
    const L = live(), c = L.filter(has); $('#st', el).innerHTML = [[c.length, 'مواد تم جردها'], [L.length - c.length, 'لم تُجرد بعد'], [c.reduce((a, p) => a + C[p.id], 0), 'إجمالي القطع المعدودة'], [c.filter(diff).length, 'مواد فيها فرق']].map(x => `<div class="stat"><div class="n">${N(x[0])}</div><div class="l">${x[1]}</div></div>`).join('');
    $$('[data-u]', el).forEach(b => b.classList.toggle('on', b.dataset.u === sub));
    const l = sub === 'rest' ? L.filter(p => !has(p)) : sub === 'diff' ? c.filter(diff) : c; if (last) l.sort((a, b) => (b.id === last) - (a.id === last));
    $('#l', el).innerHTML = table(['المادة', 'الباركود', 'رصيد النظام', 'العدد الفعلي', 'الفرق'], l.map(p => tr([`<b>${h(p.name)}</b>`, X(p.barcode), N(p.stock), `<input type="text" inputmode="numeric" value="${C[p.id] ?? ''}" data-c="${p.id}" style="width:90px;min-height:38px" aria-label="العدد الفعلي">`, !has(p) ? '-' : diff(p) ? `<b class="${diff(p) < 0 ? 'red' : 'grn'} num">${diff(p) > 0 ? '+' : ''}${diff(p)}</b>` : '<span class="grn">مطابق</span>'], p.id === last ? 'style="background:#fbf6e3"' : '')), sub === 'counted' ? 'لم تُجرد أي مادة بعد. ابدأ بالمسح.' : 'لا توجد مواد.');
  };
  const sc = $('#sc', el), scan = () => run(() => {
    const k = digits(sc.value).toLowerCase(); sc.value = ''; sc.focus(); if (!k) return;
    let p = all.find(x => (x.barcode || '').toLowerCase() === k); if (!p) { const l = all.filter(x => x.name.toLowerCase().includes(k)); if (l.length === 1) p = l[0]; else { beep('bad'); $('#ls', el).innerHTML = `<span class="red">❌ ${l.length ? 'أكثر من مادة بهذا الاسم. اكتب الاسم كاملاً.' : `(${h(k)}) غير موجود في هذا القسم`}</span>`; return; } }
    const n = toInt(val(el, 'mult')) || 1; C[p.id] = (C[p.id] || 0) + n; last = p.id; beep(); $('#ls', el).innerHTML = `<span class="grn">✅ ${h(p.name)} — العدد: ${C[p.id]}</span>`; draw();
  });
  enter(sc, scan); $('#ad', el).onclick = scan; $('#bk', el).onclick = home;
  on(el, 'click', '[data-u]', b => { sub = b.dataset.u; draw(); }); on(el, 'change', '[data-c]', t => run(() => { try { if (t.value.trim()) C[t.dataset.c] = toInt(t.value); else delete C[t.dataset.c]; } finally { draw(); } }));
  $('#fn', el).onclick = () => { const L = live(), c = L.filter(has), r = L.length - c.length; if (!c.length) return toast('لم تجرد أي مادة بعد.', true); modal({ title: '✅ مراجعة قبل الحفظ', ok: '💾 حفظ صفحة الجرد', body: `<div class="sum"><div><span>مواد تم جردها</span><b>${c.length}</b></div><div><span>مواد فيها فرق</span><b>${c.filter(diff).length}</b></div><div><span>لم تُجرد</span><b>${r}</b></div></div>${r ? `<p style="background:#fbf6e3;border:1.5px solid var(--gold);border-radius:10px;padding:10px">هناك ${r} مادة لم تُجرد. ستظهر في التقرير «لم تُجرد» ولن تتغير كميتها.</p>` : ''}${fld('عنوان الجرد (اختياري)', inp('title'))}${fld('ملاحظات (اختياري)', inp('notes'))}`, onOk: async m => { const id = await call('stocktake_save', { dept: dep.id, title: val(m.el, 'title'), notes: val(m.el, 'notes'), items: c.map(p => ({ id: p.id, actual: C[p.id] })) }); pref.set(key, null); toast('تم حفظ صفحة الجرد'); await go('sheet', { id }); } }); };
  draw(); sc.focus();
}
PAGES.sheet = async (el, p) => {
  const s = await call('sheet', p), I = s.items.map(i => ({ ...i, d: i.actual - i.system })), c = I.filter(i => i.counted); let f = 'all'; el.title = `📄 ${s.title}`;
  const F = { all: ['الكل', () => 1], diff: ['الفروقات فقط', i => i.counted && i.d], less: ['النقص', i => i.counted && i.d < 0], more: ['الزيادة', i => i.counted && i.d > 0], none: [`لم تُجرد (${I.length - c.length})`, i => !i.counted] };
  const T_ = () => table(['المادة', 'الباركود', 'رصيد النظام', 'العدد الفعلي', 'الفرق', 'الحالة'], I.filter(F[f][1]).map(i => tr([`<b>${h(i.name)}</b>`, X(i.barcode), N(i.system), i.counted ? N(i.actual) : '—', i.counted ? `<b class="num ${i.d < 0 ? 'red' : 'grn'}">${i.d > 0 ? '+' : ''}${i.d}</b>` : '-', !i.counted ? badge('لم تُجرد', 'x') : i.d < 0 ? badge('نقص', 'r') : i.d > 0 ? badge('زيادة', 'g') : badge('مطابق')])));
  const info = `<b>القسم:</b> ${h(s.department)} | <b>بواسطة:</b> ${h(s.user)} | <b>التاريخ:</b> ${T(s.at)}${s.notes ? ` | ${h(s.notes)}` : ''}`;
  const draw = () => { el.innerHTML = `<div class="card"><div class="row" style="justify-content:space-between;margin-bottom:12px"><span>${info}</span><div class="row">${s.applied_at ? badge(`طُبق على المخزن بواسطة ${h(s.applied_by)}`) : can('admin') && c.some(i => i.d) ? '<button class="btn-success" id="ap">✔ تطبيق الفروقات على المخزن</button>' : ''}<button class="btn-secondary" id="pr">🖨️ طباعة</button><button data-go="stocktake">↩ جرد جديد</button></div></div><div class="g4" style="margin-bottom:12px">${[[I.length, 'مواد القسم'], [c.length, 'تم جردها'], [c.filter(i => i.d > 0).length, 'زيادة'], [c.filter(i => i.d < 0).length, 'نقص']].map(x => `<div class="stat"><div class="n">${x[0]}</div><div class="l">${x[1]}</div></div>`).join('')}</div><div class="tabs">${Object.entries(F).map(([k, v]) => `<button data-f="${k}" class="${k === f ? 'on' : ''}">${v[0]}</button>`).join('')}</div>${T_()}</div>`; $('#pr', el).onclick = () => run(() => printReport(s.title, `<p>${info}</p>${T_()}`)); if ($('#ap', el)) $('#ap', el).onclick = () => ask('تطبيق الجرد على المخزن', `ستُعدل كميات ${c.filter(i => i.d).length} مادة حسب الفروقات. المواد التي لم تُجرد لن تتغير، والمبيعات التي حدثت بعد العد محسوبة.`, '✔ تطبيق', async () => { const r = await call('sheet_apply', p); toast(`عُدلت كميات ${r.changed} مادة`); await go('sheet', p); }, false); };
  on(el, 'click', '[data-f]', b => { f = b.dataset.f; draw(); }); draw();
};

// ---- بطاقات الرصيد ----
const LK = { pool_add: '➕ إضافة للمخزون', allocate: '➡ توزيع', withdraw: '⬅ سحب', sale: '💳 بيع', sale_cancel: '↩ إلغاء بيع' };
PAGES.balances = async el => {
  let C, deps = await call('departments'), f = 0; deps = deps.filter(d => !d.is_lines);
  const load = async () => {
    C = await call('balances');
    el.innerHTML = `<details class="card"><summary style="cursor:pointer;font-weight:800">➕ إضافة بطاقة رصيد جديدة</summary><form id="nc" style="margin-top:12px"><div class="g3"><div>${fld('اسم البطاقة', inp('name'))}</div><div>${fld('القسم', sel('department_id', deps.map(d => [d.id, d.name])))}</div><div>${fld('العملة', sel('cur', CUR()))}</div></div>${markupFields({})}${fld('الرصيد الابتدائي', inp('amount', '', 'inputmode="decimal"'))}<button class="btn-success">💾 إضافة البطاقة</button></form></details>
      ${C.map(c => `<div class="card" data-c="${c.id}"><div class="row" style="margin-bottom:10px"><h3 style="margin:0">💳 ${h(c.name)}</h3><span class="sp"></span>${badge(h(c.department))}${badge(c.cur === 'usd' ? 'دولار' : h(S.settings.currency))}${badge('ربح: ' + markupText(c), 'g')}</div><div style="display:grid;grid-template-columns:repeat(5,1fr);gap:10px;margin-bottom:12px">${[['pool', 'المتاح في المخزون', 'l1'], ['balance', 'في محافظ الموظفين'], ['held', 'بانتظار الكاشير'], ['sold', 'المباع'], ['profit', 'الأرباح']].map(x => `<div class="stat ${x[2] || ''}"><div class="n">${M(c[x[0]], c.cur)}</div><div class="l">${x[1]}</div></div>`).join('')}</div>
        <form data-f="allocate" class="row" style="align-items:flex-end;margin-bottom:10px"><div class="grow">${fld('توزيع على موظف', sel('user_id', [['', '— اختر الموظف —'], ...c.employees.map(e => [e.id, e.name])], '', 'style="margin:0"'))}</div><div class="grow">${fld('المبلغ', inp('amount', '', 'inputmode="decimal" style="margin:0"'))}</div><div class="grow">${fld('ملاحظة (اختياري)', inp('note', '', 'style="margin:0"'))}</div><button class="btn-success">➡ توزيع</button></form>
        ${table(['الموظف', 'رصيد المحفظة', 'محجوز عند الكاشير', 'المباع', 'الربح', 'سحب من المحفظة'], c.wallets.map(w => tr([`<b>${h(w.name)}</b>`, `<b class="grn">${M(w.balance, c.cur)}</b>`, M(w.held, c.cur), M(w.sold, c.cur), M(w.profit, c.cur), `<form data-f="withdraw" class="row" style="flex-wrap:nowrap"><input type="hidden" name="user_id" value="${w.user_id}">${inp('amount', '', 'inputmode="decimal" placeholder="المبلغ" style="width:110px;min-height:36px"')}<button class="btn-secondary s">سحب</button></form>`])), 'لم يُوزع رصيد على أي موظف بعد.')}
        <details style="border:1px dashed #c3d4c9;border-radius:9px;padding:9px 12px;margin-top:10px"><summary style="cursor:pointer;font-weight:700">➕ إضافة رصيد للمخزون / ⚙️ تعديل الربح / 🗑 حذف</summary><div class="g2" style="margin-top:12px"><form data-f="topup">${fld('إضافة رصيد للمخزون', inp('amount', '', 'inputmode="decimal"'))}${fld('ملاحظة', inp('note'))}<button>➕ إضافة</button></form><form data-f="update">${fld('اسم البطاقة', inp('name', c.name))}${markupFields(c)}<button>💾 حفظ</button> <button type="button" class="btn-danger" data-del>🗑 حذف البطاقة</button></form></div></details></div>`).join('') || '<div class="card empty">لا توجد بطاقات رصيد بعد.</div>'}
      <div class="card"><div class="row" style="justify-content:space-between;margin-bottom:10px"><h3 style="margin:0">📜 سجل الحركات</h3>${sel('card', [[0, 'كل البطاقات'], ...C.map(c => [c.id, c.name])], f, 'style="width:180px"')}</div><div id="lg"></div></div>`;
    $('[name=card]', el).onchange = e => { f = +e.target.value; run(led); }; await led();
  };
  const led = async () => { const l = await call('balance_ledger', { card: f }); $('#lg', el).innerHTML = table(['#', 'البطاقة', 'العملية', 'الموظف', 'المبلغ', 'المتاح بعدها', 'محفظة الموظف بعدها', 'الفاتورة', 'ملاحظة', 'بواسطة', 'الوقت'], l.map(x => tr([x.id, h(x.card), LK[x.kind] || h(x.kind), h(x.user) || '-', `<b>${M(x.amount, x.cur)}</b>`, M(x.pool_after, x.cur), x.wallet_after == null ? '-' : M(x.wallet_after, x.cur), X(x.number), h(x.note) || '-', h(x.by_name), T(x.at)])), 'لا توجد حركات.'); };
  el.addEventListener('submit', e => { e.preventDefault(); const f = e.target; run(async () => {
    if (f.id === 'nc') { const cur = val(f, 'cur'); await call('balance_action', { do: 'create', name: val(f, 'name'), department_id: +val(f, 'department_id'), cur, ...readMarkup(f, cur), amount: toMoney(val(f, 'amount'), cur) }); }
    else { const c = C.find(c => c.id === +f.closest('[data-c]').dataset.c), w = f.dataset.f; if (w === 'allocate' && !val(f, 'user_id')) throw 'اختر الموظف'; await call('balance_action', w === 'update' ? { do: w, id: c.id, name: val(f, 'name'), ...readMarkup(f, c.cur) } : { do: w, id: c.id, user_id: +val(f, 'user_id') || 0, amount: toMoney(val(f, 'amount'), c.cur), note: val(f, 'note') }); }
    toast('تم الحفظ'); await load(); }, $('button:not([type=button])', f)); });
  on(el, 'click', '[data-del]', b => ask('حذف البطاقة', 'حذف بطاقة الرصيد؟ تبقى مبيعاتها السابقة محفوظة.', '🗑 حذف', async () => { await call('balance_action', { do: 'delete', id: +b.closest('[data-c]').dataset.c }); await load(); })); await load();
};
