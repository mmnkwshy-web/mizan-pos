'use strict';
// ---- الورقة المخططة: تعمل كسلة في البيع، وبنفس الشكل في الشراء ----
const blank = () => ({ rows: [], name: '', phone: '', notes: '', debt: false, paid: '' });
const loadDesk = k => { try { return { ...blank(), ...JSON.parse(pref.get('desk_' + k, '{}')) }; } catch { return blank(); } };

function desk(el, kind) {
  const buy = kind === 'buy'; let d = loadDesk(kind), found = [], at = 0, seq = 0;
  const keep = () => pref.set('desk_' + kind, JSON.stringify(d));
  el.innerHTML = `<div class="desk ${buy ? 'buy' : ''}">
    <div class="who-row ${buy ? 'w3' : ''}"><label>${buy ? 'اسم المجهز' : 'اسم الزبون'}<input type="text" name="name" list="names" autocomplete="off" placeholder="اختياري"></label><label>رقم الهاتف<input type="text" name="phone" inputmode="tel" autocomplete="off" placeholder="اختياري" ${LTR}></label>${buy ? '<label>ملاحظات<input type="text" name="notes" autocomplete="off" placeholder="اختياري"></label>' : ''}<datalist id="names"></datalist></div>
    <div class="scan"><input type="text" data-scan name="scan" autocomplete="off" spellcheck="false" aria-label="بحث أو باركود" placeholder="🔍 امسح الباركود أو اكتب اسم المادة   (F2)"><div class="drop" hidden></div></div>
    <div class="sheet"><div class="in"><div class="r h"><span>ت</span><span>المادة</span><span>الباركود</span><span>العدد</span>${buy ? '<span>سعر الشراء</span><span>سعر البيع</span>' : '<span>السعر</span>'}<span>المجموع</span><span></span></div><div id="rows"></div></div></div>
    <div class="foot"><div class="sumb"><small>عدد القطع</small><b class="num" id="pcs"></b></div><div class="sumb t"><small>المجموع</small><b id="tot"></b></div>
      ${buy ? '' : `<div class="pay"><div class="seg" role="group" aria-label="طريقة الدفع"><button type="button" data-debt="0">نقدي</button><button type="button" data-debt="1">دين</button></div><label id="pd">المدفوع الآن<input type="text" name="paid" inputmode="numeric" placeholder="0"></label></div>`}
      <div class="side"><button type="button" class="lite s" id="clr">🗑️ إفراغ</button>${buy ? '' : '<button type="button" class="lite s" id="again">🖨️ آخر وصل</button>'}</div>
      <button type="button" class="gold save" id="save">💾 حفظ (F9)</button></div></div>`;
  const scan = $('[data-scan]', el), drop = $('.drop', el), box = $('#rows', el);
  const sums = () => {
    const pcs = d.rows.reduce((a, r) => a + r.qty, 0), t = d.rows.reduce((a, r) => a + r.qty * (buy ? r.cost : r.price), 0);
    $('#pcs', el).textContent = fmt(pcs); $('#tot', el).innerHTML = M(t);
    d.rows.forEach((r, i) => { const c = $(`[data-i="${i}"] .tt`, box); if (c) c.innerHTML = N(r.qty * (buy ? r.cost : r.price)); });
    if (!buy) { $$('[data-debt]', el).forEach(b => { const o = (b.dataset.debt === '1') === d.debt; b.classList.toggle('on', o); b.setAttribute('aria-pressed', o); }); $('#pd', el).hidden = !d.debt; }
    keep(); return t;
  };
  const cell = (f, v, label, extra = '') => `<span><input type="text" inputmode="numeric" data-f="${f}" value="${fmt(v)}" aria-label="${label}" ${extra}></span>`;
  const draw = (fresh = -1) => {
    box.innerHTML = d.rows.map((r, i) => `<div class="r${i === fresh ? ' new' : ''}" data-i="${i}"><span class="muted">${i + 1}</span><span class="nm">${r.id ? `<span title="${h(r.name)}">${h(r.name)}</span>` : `<input type="text" data-f="name" value="${h(r.name)}" placeholder="مادة جديدة: اكتب اسمها" class="${r.name ? '' : 'need'}">`}</span><span class="sm">${r.code ? X(r.code) : '<span class="muted">تلقائي</span>'}</span>
      <span class="q"><button type="button" data-q="1" aria-label="زيادة">+</button><input type="text" inputmode="numeric" data-f="qty" value="${fmt(r.qty)}" aria-label="العدد"><button type="button" data-q="-1" aria-label="إنقاص">−</button></span>
      ${buy ? cell('cost', r.cost, 'سعر الشراء') : ''}${cell('price', r.price, 'سعر البيع')}<span class="tt"></span><span><button type="button" class="x" data-del aria-label="حذف السطر">✕</button></span></div>`).join('')
      || `<div class="hint">${buy ? 'امسح باركود المادة الواصلة. إن كانت جديدة يُفتح لها سطر تكتب فيه اسمها وسعرها.' : 'امسح باركود القطعة فتثبت هنا'}</div>`;
    sums(); if (fresh >= 0) $(`[data-i="${fresh}"]`, box).scrollIntoView({ block: 'nearest' });
  };
  const fill = () => { for (const k of ['name', 'phone', 'notes', 'paid']) { const e = $(`[name="${k}"]`, el); if (e) e.value = d[k]; } draw(); };
  const hide = () => { drop.hidden = true; found = []; seq++; };
  const add = p => {
    let i = d.rows.findIndex(r => p.id ? r.id === p.id : p.barcode && r.code === p.barcode);
    if (i >= 0) d.rows[i].qty++; else { d.rows.push({ id: p.id || 0, name: p.name, code: p.barcode, qty: 1, price: p.price || 0, cost: p.cost || 0 }); i = d.rows.length - 1; }
    beep(true); scan.value = ''; hide(); draw(i);
    if (!p.id && !d.rows[i].name) $(`[data-i="${i}"] [data-f=name]`, box).focus(); else scan.focus();
  };
  const show = (list, q) => {
    found = list; at = 0; drop.hidden = false;
    drop.innerHTML = list.map((p, i) => `<button type="button" tabindex="-1" data-p="${i}" class="${i ? '' : 'on'}"><span>${h(p.name)}</span><span class="muted sm">${X(p.barcode)}</span><span class="sm ${p.qty > 0 ? 'muted' : 'red'}">المتوفر ${N(p.qty)}</span><b>${M(p.price)}</b></button>`).join('')
      + (list.length ? '' : '<div class="empty">لا توجد مادة بهذا الاسم أو الباركود</div>') + (buy ? `<button type="button" tabindex="-1" data-new>➕ إضافة «${h(q)}» كمادة جديدة</button>` : '');
  };
  const fresh = q => /^[\x21-\x7e]{4,60}$/.test(q) ? add({ name: '', barcode: q }) : add({ name: q, barcode: '' });
  const look = debounce(() => run(async () => { const q = scan.value.trim(), n = ++seq; if (!q) return hide(); const r = await call('find', { q }); if (n === seq) show(r.exact ? [r.exact] : r.list, q); }), 160);
  /** Enter أو السكنر */
  let queue = Promise.resolve();
  const enter = q => queue = queue.then(() => run(async () => {
    if (!q) return;
    if (!drop.hidden && found[at] && scan.value.trim() === q && !/^\d{6,}$/.test(q)) return add(found[at]);
    const r = await call('find', { q });
    if (!el.isConnected) return;
    if (r.exact) return add(r.exact);
    if (scan.value.trim() === q) scan.value = '';
    if (buy && /^[\x21-\x7e]{4,60}$/.test(q) && !r.list.length) return fresh(q);
    if (r.list.length === 1 && !/^\d{6,}$/.test(q)) return add(r.list[0]);
    if (!r.list.length) { hide(); throw `لا توجد مادة: ${q}`; }
    scan.value = q; scan.focus(); show(r.list, q);
  }));
  onScan = enter;
  scan.addEventListener('input', look);
  scan.addEventListener('keydown', e => {
    if (e.key === 'Enter' || (e.key === 'Tab' && scan.value.trim())) { e.preventDefault(); const q = digits(scan.value); if (drop.hidden) scan.value = ''; seq++; enter(q); }
    else if (e.key === 'Escape') { scan.value = ''; hide(); }
    else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && found.length) { e.preventDefault(); at = (at + (e.key === 'ArrowDown' ? 1 : -1) + found.length) % found.length; $$('[data-p]', drop).forEach((b, i) => b.classList.toggle('on', i === at)); }
  });
  scan.addEventListener('blur', () => setTimeout(() => { if (document.activeElement !== scan) hide(); }, 150));
  drop.addEventListener('mousedown', e => e.preventDefault());
  on(drop, 'click', '[data-p]', b => add(found[+b.dataset.p])); on(drop, 'click', '[data-new]', () => fresh(scan.value.trim()));

  // تعديل السطور
  on(box, 'click', '[data-q]', b => { const r = d.rows[+b.closest('.r').dataset.i], n = r.qty + +b.dataset.q; if (n > 0) { r.qty = n; b.parentNode.querySelector('input').value = fmt(n); sums(); } });
  on(box, 'click', '[data-del]', b => { d.rows.splice(+b.closest('.r').dataset.i, 1); draw(); scan.focus(); });
  on(box, 'change', '[data-f]', t => {
    const r = d.rows[+t.closest('.r').dataset.i], f = t.dataset.f;
    if (f === 'name') { r.name = t.value.trim(); t.classList.toggle('need', !r.name); return keep(); }
    try { const v = int(t.value); if (v < (f === 'qty' ? 1 : 0) || (f === 'qty' && v > 1e6)) throw f === 'qty' ? 'العدد غير صحيح' : 'السعر غير صحيح'; r[f] = v; } catch (e) { toast(why(e), true); }
    t.value = fmt(r[f]); sums();
  });
  box.addEventListener('focusin', e => { if (e.target.matches('input')) e.target.select(); });
  box.addEventListener('keydown', e => { if (e.key !== 'Enter' || !e.target.matches('input')) return; e.preventDefault(); const l = $$('input', e.target.closest('.r')), n = l[l.indexOf(e.target) + 1]; buy && n ? n.focus() : (e.target.blur(), scan.focus()); });

  // الزبون والدفع
  for (const k of ['name', 'phone', 'notes', 'paid']) { const e = $(`[name="${k}"]`, el); if (e) { e.addEventListener('input', () => { d[k] = e.value; keep(); }); e.addEventListener('keydown', x => { if (x.key === 'Enter') { x.preventDefault(); (k === 'name' ? $('[name=phone]', el) : scan).focus(); } }); } }
  if (!buy) {
    let sug = []; const nm = $('[name=name]', el);
    const load = debounce(() => call('names', { q: nm.value }).then(r => { sug = r; $('#names').innerHTML = r.map(c => `<option value="${h(c.name)}">${h(c.phone)}</option>`).join(''); }).catch(() => 0));
    nm.addEventListener('input', load);
    nm.addEventListener('change', () => { const c = sug.filter(x => x.name === nm.value.trim()); if (c.length === 1 && c[0].phone && !d.phone) $('[name=phone]', el).value = d.phone = c[0].phone; keep(); });
    on(el, 'click', '[data-debt]', b => { d.debt = b.dataset.debt === '1'; sums(); if (d.debt) (d.name ? $('[name=paid]', el) : nm).focus(); else scan.focus(); });
    $('#again', el).onclick = e => run(() => { if (!S.last) throw 'لم تُحفظ فاتورة منذ فتح البرنامج'; return printSale(S.last); }, e.currentTarget);
  }
  $('#clr', el).onclick = () => { if (!d.rows.length) { d = blank(); fill(); return scan.focus(); } ask('إفراغ القائمة', 'ستُحذف كل السطور غير المحفوظة.', '🗑️ إفراغ', () => { d = blank(); fill(); setTimeout(() => scan.focus()); }); };
  const save = () => run(async () => {
    if (document.activeElement && box.contains(document.activeElement)) document.activeElement.blur();
    if (!d.rows.length) throw 'القائمة فارغة. امسح مادة أولاً.';
    if (buy) {
      const bad = d.rows.findIndex(r => !r.id && !r.name); if (bad >= 0) { $(`[data-i="${bad}"] [data-f=name]`, box).focus(); throw 'اكتب اسم المادة الجديدة'; }
      const v = await call('buy_save', { supplier: d.name, phone: digits(d.phone), notes: d.notes, items: d.rows.map(r => ({ product_id: r.id, name: r.name, barcode: r.code, qty: r.qty, cost: r.cost, price: r.price })) });
      d = blank(); fill(); toast(`حُفظت قائمة الشراء رقم ${v.id} وأُضيفت للمخزن`); scan.focus(); return buyDialog(v);
    }
    const v = await call('sale_save', { name: d.name, phone: digits(d.phone), debt: d.debt, paid: d.debt ? int(d.paid, 'المبلغ المدفوع') : 0, items: d.rows.map(r => ({ product_id: r.id, qty: r.qty, price: r.price })) });
    S.last = v; d = blank(); fill(); scan.focus(); toast(`حُفظت الفاتورة رقم ${v.id}`);
    try { await printSale(v); } catch (e) { toast(`الفاتورة محفوظة لكن الوصل لم يُطبع. ${why(e)}`, true); }
  }, $('#save', el));
  $('#save', el).onclick = save;
  hot = { F2: () => scan.focus(), F9: save };
  fill(); scan.focus();
}
