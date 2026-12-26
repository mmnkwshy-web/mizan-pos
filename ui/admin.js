'use strict';
// ---- التقارير ----
PAGES.reports = async el => {
  const sets = [['اليوم', 0, 0], ['أمس', 1, 1], ['7 أيام', 6, 0], ['30 يوماً', 29, 0]];
  el.innerHTML = `<div class="head"><h1>التقارير</h1><span class="sp"></span><div class="seg">${sets.map((s, i) => `<button data-s="${i}" class="${i ? '' : 'on'}">${s[0]}</button>`).join('')}</div><input type="date" class="in" name="from" style="width:160px" value="${day()}" aria-label="من"><input type="date" class="in" name="to" style="width:160px" value="${day()}" aria-label="إلى"></div><div id="r"></div>`;
  const load = async () => {
    const r = await call('report', { from: val(el, 'from'), to: val(el, 'to') });
    const k = (t, v, c = '') => `<div class="${c}"><span class="sm ${c ? '' : 'mute'}">${t}</span><b>${v}</b></div>`;
    $('#r', el).innerHTML = `<div class="kpis">${k('صافي المبيعات', M(r.sales - r.returns), 'hero')}${r.profit != null ? k('الربح', M(r.profit)) : ''}${k('عدد الفواتير', N(r.count))}${k('المرتجعات', M(r.returns))}${k('نقداً', M(r.cash))}${k('بطاقة', M(r.card))}${k('المشتريات', M(r.purchases))}${k('حركة الصندوق النقدي', M(r.drawer))}${k('الخصومات', M(r.discount))}${r.stock_value != null ? k('قيمة المخزون الحالية', M(r.stock_value)) : ''}</div>
      <p class="mute sm" style="margin:-6px 0 18px">حركة الصندوق = المقبوض نقداً ناقص المرتجعات النقدية والمشتريات.</p>
      <h2 style="margin-bottom:10px">مبيعات الموظفين</h2>${r.staff.length ? `<div class="staff">${r.staff.map(s => `<div><span class="av">${h(s.name.trim()[0])}</span><div style="border:0;padding:6px 0 0"><b>${h(s.name)}</b><br>${M(s.total)}<br><span class="sm mute">${N(s.count)} فاتورة</span></div></div>`).join('')}</div>` : `<div class="card">${empty('لا توجد مبيعات في هذه الفترة')}</div>`}
      <div class="two" style="margin-top:20px"><section><h2 style="margin-bottom:10px">الأكثر مبيعاً</h2><div class="tbl"><table><thead><tr><th>المادة</th><th>العدد</th><th>المبلغ</th></tr></thead><tbody>${r.top.map(t => `<tr><td class="b">${h(t.name)}</td><td>${N(t.qty)}</td><td>${M(t.total)}</td></tr>`).join('') || '<tr><td class="mute" colspan="3">لا توجد بيانات</td></tr>'}</tbody></table></div></section>
      <section><h2 style="margin-bottom:10px">المبيعات حسب اليوم</h2><div class="tbl"><table><thead><tr><th>اليوم</th><th>الفواتير</th><th>المبلغ</th></tr></thead><tbody>${r.days.map(d => `<tr><td class="num">${d.day}</td><td>${N(d.count)}</td><td class="b">${M(d.total)}</td></tr>`).join('') || '<tr><td class="mute" colspan="3">لا توجد بيانات</td></tr>'}</tbody></table></div></section></div>`;
  };
  on(el, 'click', '[data-s]', b => { const s = sets[+b.dataset.s]; $('[name=from]', el).value = day(s[1]); $('[name=to]', el).value = day(s[2]); $$('[data-s]', el).forEach(x => x.classList.toggle('on', x === b)); run(load); });
  el.addEventListener('change', e => { if (e.target.type === 'date') { $$('[data-s]', el).forEach(x => x.classList.remove('on')); run(load); } });
  await load();
};

// ---- الموظفون والأقسام ----
PAGES.users = async el => {
  const [users, deps] = await Promise.all([call('users_list'), call('departments')]);
  const name = k => (S.perms.find(p => p.key === k) || {}).name || k;
  el.innerHTML = `<div class="head"><h1>الموظفون والأقسام</h1><span class="sp"></span><button class="btn pri" id="n">إضافة موظف</button></div><div class="split"><div class="card col"><h2>الأقسام</h2>${deps.map(d => `<div class="row"><span class="b sp">${h(d.name)}</span><span class="sm mute">${N(d.products)} مادة</span><button class="btn s" data-d="${d.id}">تعديل</button></div>`).join('')}<button class="btn" id="nd">إضافة قسم</button></div>
    <div class="tbl"><table><thead><tr><th>الموظف</th><th>القسم</th><th>الصلاحيات</th><th></th></tr></thead><tbody>${users.map(u => `<tr><td><b>${h(u.name)}</b> ${u.active ? '' : '<span class="tag red">موقوف</span>'}<div class="sm mute">${h(u.username)}</div></td><td>${h(u.department)}</td><td class="sm">${u.admin ? '<span class="tag gold">مدير، كل الصلاحيات</span>' : h(u.perms.split(',').filter(Boolean).map(name).join('، ')) || '<span class="red">بلا صلاحيات</span>'}</td><td class="act"><button class="btn s" data-u="${u.id}">تعديل</button></td></tr>`).join('')}</tbody></table></div></div>`;
  const edit = u => {
    const has = (u.perms ?? 'pos,customers').split(',');
    modal({
      title: u.id ? 'تعديل موظف' : 'موظف جديد', wide: true, ok: 'حفظ',
      body: `<div class="g2">${fld('الاسم', inp('name', u.name))}${fld('اسم المستخدم للدخول', inp('username', u.username))}${fld(u.id ? 'كلمة مرور جديدة (اختياري)' : 'كلمة المرور', inp('password', '', 'type="password" autocomplete="new-password"'))}${fld('القسم', sel('department_id', depOpts(deps), u.id ? u.department_id : (deps[0] || {}).id))}</div>
       ${S.me.admin ? `<label class="chk b"><input type="checkbox" name="admin" ${u.admin ? 'checked' : ''}>مدير (كل الصلاحيات)</label>` : ''}<fieldset style="border:1px solid var(--line);border-radius:8px"><legend class="b">الصلاحيات</legend><div class="g2" style="gap:2px 12px">${S.perms.map(p => `<label class="chk"><input type="checkbox" data-perm="${p.key}" ${has.includes(p.key) ? 'checked' : ''} ${can(p.key) ? '' : 'disabled'}>${h(p.name)}</label>`).join('')}</div></fieldset>
       ${u.id ? `<label class="chk"><input type="checkbox" name="active" ${u.active ? 'checked' : ''}>الحساب فعال</label>` : ''}`,
      onOpen: m => { const a = $('[name=admin]', m.el), f = $('fieldset', m.el); if (a) { a.onchange = () => f.hidden = a.checked; a.onchange(); } },
      onOk: async m => { const o = { id: u.id || 0, name: val(m.el, 'name'), username: val(m.el, 'username'), password: val(m.el, 'password'), department_id: +val(m.el, 'department_id') || 0, admin: !!val(m.el, 'admin'), perms: $$('[data-perm]', m.el).filter(x => x.checked).map(x => x.dataset.perm) }; if (u.id) o.active = val(m.el, 'active'); await call('user_save', o); toast('حُفظ الموظف'); S.me = await call('me'); shell(); await go('users'); },
    });
  };
  const dep = d => modal({ title: d.id ? 'تعديل قسم' : 'قسم جديد', ok: 'حفظ', body: fld('اسم القسم', inp('name', d.name)), extra: d.id ? '<button type="button" class="btn dan" data-del>حذف</button>' : '', onOpen: m => on(m.el, 'click', '[data-del]', b => run(async () => { await call('department_save', { id: d.id, remove: true }); m.close(); await go('users'); }, b)), onOk: async m => { await call('department_save', { id: d.id || 0, name: val(m.el, 'name') }); await go('users'); } });
  $('#n', el).onclick = () => edit({}); $('#nd', el).onclick = () => dep({});
  on(el, 'click', '[data-u]', b => edit(users.find(u => u.id === +b.dataset.u)));
  on(el, 'click', '[data-d]', b => dep(deps.find(d => d.id === +b.dataset.d)));
};

// ---- الإعدادات ----
/** يصغر الشعار قبل حفظه */
async function readLogo(file) {
  const u = URL.createObjectURL(file), im = new Image(); im.src = u;
  try { await im.decode(); } catch { throw 'الملف ليس صورة صالحة'; } finally { URL.revokeObjectURL(u); }
  const k = Math.min(1, 360 / Math.max(im.width, im.height)), c = document.createElement('canvas');
  c.width = Math.max(1, im.width * k); c.height = Math.max(1, im.height * k); c.getContext('2d').drawImage(im, 0, 0, c.width, c.height);
  return c.toDataURL('image/png');
}
PAGES.settings = async el => {
  const s = S.settings, [bk, pr] = await Promise.all([call('backup_list'), native('printers').catch(() => [])]);
  let logo = s.logo;
  const names = pr.includes(s.receipt_printer) || !s.receipt_printer ? pr : [s.receipt_printer, ...pr];
  el.innerHTML = `<div class="head"><h1>الإعدادات</h1></div><div class="two"><form class="card col"><h2>المحل</h2><div class="g2">${fld('اسم المحل', inp('shop_name', s.shop_name))}${fld('الهاتف', inp('shop_phone', s.shop_phone, 'dir="ltr" style="text-align:right"'))}${fld('العنوان', inp('shop_address', s.shop_address))}${fld('رمز العملة', inp('currency', s.currency))}</div>
     <div class="row"><img id="lg" alt="" style="max-height:60px;max-width:130px" ${logo ? `src="${h(logo)}"` : 'hidden'}><label class="btn">اختيار الشعار<input type="file" accept="image/png,image/jpeg,image/webp" hidden></label><button type="button" class="btn dan" id="nl" ${logo ? '' : 'hidden'}>إزالة الشعار</button></div>
     ${fld('عبارة أسفل الفاتورة', inp('footer', s.footer))}
     <h2 style="margin-top:8px">الطباعة</h2>${fld('ورق الفاتورة الكبيرة', sel('invoice_paper', [['A5', 'A5'], ['A4', 'A4']], s.invoice_paper))}
     <div class="g2">${fld('طابعة الإيصالات', sel('receipt_mode', [['dialog', 'عبر نافذة طباعة ويندوز'], ['direct', 'مباشرة بلا نافذة (حرارية ESC/POS)']], s.receipt_mode))}${fld('عرض الورق', sel('receipt_width', [['80', '80 مم'], ['58', '58 مم']], s.receipt_width))}</div>
     <div id="dr" class="col">${fld('الطابعة', sel('receipt_printer', [['', 'اختر الطابعة'], ...names.map(p => [p, p])], s.receipt_printer))}<label class="chk"><input type="checkbox" name="open_drawer" ${s.open_drawer === '1' ? 'checked' : ''}>فتح درج النقود عند الدفع نقداً</label></div>
     <label class="chk"><input type="checkbox" name="auto_print" ${s.auto_print === '1' ? 'checked' : ''}>طباعة الإيصال تلقائياً بعد تأكيد الدفع</label>
     <div class="row"><button class="btn pri">حفظ الإعدادات</button><button type="button" class="btn" id="test">طباعة إيصال تجريبي</button></div></form>
    <div class="card col"><h2>النسخ الاحتياطي</h2><p class="mute">تُحفظ نسخة تلقائياً كل يوم عند أول دخول. انسخ هذا المجلد إلى فلاش أو قرص خارجي بانتظام، لأن تلف القرص يضيع كل شيء.</p><div class="sel num sm" style="background:var(--tint);padding:9px 12px;border-radius:8px;overflow-wrap:anywhere">${h(bk.dir)}</div><button class="btn pri" id="bk">نسخة الآن</button>
     ${bk.files.length ? `<div class="tbl" style="max-height:420px"><table><tbody>${bk.files.map(f => `<tr><td class="num sm">${h(f.file)}</td><td class="num sm mute">${Math.max(1, Math.round(f.size / 1024)).toLocaleString('en-US')} KB</td><td class="act">${S.me.admin ? `<button class="btn s" data-r="${h(f.file)}">استعادة</button>` : ''}</td></tr>`).join('')}</tbody></table></div>` : ''}</div></div>`;
  const sync = () => $('#dr', el).hidden = val(el, 'receipt_mode') !== 'direct';
  $('[name=receipt_mode]', el).onchange = sync; sync();
  const setLogo = v => { logo = v; const i = $('#lg', el); i.hidden = $('#nl', el).hidden = !v; if (v) i.src = v; };
  $('input[type=file]', el).onchange = e => e.target.files[0] && run(async () => setLogo(await readLogo(e.target.files[0])));
  $('#nl', el).onclick = () => setLogo('');
  const save = async () => { const o = { logo }; for (const k of ['shop_name', 'shop_phone', 'shop_address', 'currency', 'footer', 'invoice_paper', 'receipt_mode', 'receipt_width', 'receipt_printer']) o[k] = val(el, k); for (const k of ['open_drawer', 'auto_print']) o[k] = val(el, k) ? '1' : '0'; S.settings = await call('settings_save', o); shell('settings'); };
  $('form', el).onsubmit = e => { e.preventDefault(); run(async () => { await save(); toast('حُفظت الإعدادات'); }, $('.btn.pri', e.target)); };
  $('#test', el).onclick = e => run(async () => { await save(); await printReceipt({ id: 0, status: 'paid', method: 'cash', seller: S.me.name, created_at: `${day()} 12:00`, subtotal: 25000, discount: 0, total: 25000, received: 25000, items: [{ kind: 'normal', name: 'إيصال تجريبي', qty: 1, price: 25000 }] }, true); }, e.currentTarget);
  $('#bk', el).onclick = e => run(async () => { await call('backup_now'); toast('حُفظت النسخة'); await go('settings'); }, e.currentTarget);
  on(el, 'click', '[data-r]', b => ask('استعادة نسخة', 'ستحل هذه النسخة محل البيانات الحالية بالكامل. تُحفظ نسخة من الوضع الحالي أولاً، ثم تسجل الدخول من جديد.', 'استعادة', async () => { await call('backup_restore', { file: b.dataset.r }); toast('تمت الاستعادة'); await boot(); }, true));
};
