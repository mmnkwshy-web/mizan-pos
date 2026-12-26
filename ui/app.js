'use strict';
const NAV = [['pos', 'نقطة البيع', 'pos'], ['cashier', 'الكاشير', 'cashier'], ['invoices', 'الفواتير', 'pos cashier returns reports'], ['returns', 'المرتجعات', 'returns'], ['customers', 'الزبائن', 'customers'], ['products', 'المخزن', 'products'], ['purchase', 'الشراء', 'purchase'], ['stocktake', 'الجرد', 'stocktake'], ['wallets', 'أرصدة الموظفين', 'wallets'], ['reports', 'التقارير', 'reports'], ['users', 'الموظفون', 'users'], ['settings', 'الإعدادات', 'settings']];
const allowed = () => NAV.filter(n => n[2].split(' ').some(can));
let page = '';

function shell(active = page) {
  const nav = allowed(), s = S.settings, more = nav.slice(0).filter(n => n[0] !== 'pos' && n[0] !== 'cashier');
  const bar = `<div class="brand">${s.logo ? `<img src="${h(s.logo)}" alt="">` : `<span style="width:36px;flex:none">${MARK}</span>`}<span>${h(s.shop_name)}</span></div>
    ${nav.filter(n => n[0] === 'pos' || n[0] === 'cashier').map(n => `<button class="tab" data-go="${n[0]}">${ic(n[0])}${n[1]}${n[0] === 'cashier' ? '<span class="dot" id="pend" hidden></span>' : ''}</button>`).join('')}
    ${more.length ? `<button class="tab" id="more" aria-haspopup="true">${ic('grid')}<span id="mt">الأقسام</span>${ic('down')}</button>` : ''}<span class="sp"></span>
    <button class="tab" id="bell" aria-label="الفواتير المدفوعة">${ic('bell')}<span class="dot" id="bn" hidden></span></button><button class="tab" id="usr">${ic('users')}${h(S.me.name)}${ic('down')}</button>`;
  let top = $('.top');
  if (!top) { $('#app').innerHTML = '<div class="shell"><header class="top"></header><main class="main"></main></div>'; top = $('.top'); }
  top.innerHTML = bar;
  const pop = (anchor, html, fn) => { const had = $('.pop'); if (had) { had.remove(); if (had.dataset.for === anchor.id) return; } const p = document.createElement('div'); p.className = 'pop'; p.dataset.for = anchor.id; p.innerHTML = html; const r = anchor.getBoundingClientRect(); top.append(p); const w = p.offsetWidth; p.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.right - w)) + 'px'; fn(p); };
  $$('[data-go]', top).forEach(b => b.onclick = () => go(b.dataset.go));
  if (more.length) $('#more').onclick = e => pop(e.currentTarget, `<div class="menu">${more.map(n => `<button data-go="${n[0]}" class="${n[0] === page ? 'on' : ''}">${ic(n[0])}${n[1]}</button>`).join('')}</div>`, p => on(p, 'click', '[data-go]', b => { p.remove(); go(b.dataset.go); }));
  $('#usr').onclick = e => pop(e.currentTarget, '<div class="col" style="gap:6px;width:200px"><button class="btn" data-w="pw">تغيير كلمة المرور</button><button class="btn dan" data-w="out">تسجيل الخروج</button></div>', p => on(p, 'click', '[data-w]', b => { p.remove(); b.dataset.w === 'pw' ? passwordDialog() : run(async () => { await call('logout'); S.cart = []; S.customer = null; S.discount = 0; await boot(); }); }));
  $('#bell').onclick = e => { const a = e.currentTarget; run(async () => { const n = await call('notices'); pop(a, `<div style="width:300px" class="col"><h3>فواتيرك التي دُفعت</h3>${n.paid.length ? n.paid.map(i => `<button class="btn" data-i="${i.id}" style="justify-content:space-between"><span>فاتورة ${i.id}</span>${M(i.total)}</button>`).join('') + '<button class="btn pri" data-seen>تمت المشاهدة</button>' : '<p class="mute">لا جديد</p>'}</div>`, p => { on(p, 'click', '[data-i]', b => { p.remove(); invoiceDialog(+b.dataset.i); }); on(p, 'click', '[data-seen]', () => run(async () => { p.remove(); await call('notices_seen'); refreshBell(); })); }); }); };
  mark(active); refreshBell();
}
function mark(p) {
  $$('.top>.tab[data-go]').forEach(b => b.classList.toggle('on', b.dataset.go === p));
  const m = $('#more'); if (!m) return;
  const n = NAV.find(x => x[0] === p && x[0] !== 'pos' && x[0] !== 'cashier');
  m.classList.toggle('on', !!n); $('#mt').textContent = n ? n[1] : 'الأقسام';
}
async function refreshBell() {
  if (!S.me) return;
  try { const n = await call('notices'); const set = (id, v) => { const e = $(id); if (e) { e.hidden = !v; e.textContent = v; } }; set('#bn', n.paid.length); set('#pend', n.pending); } catch { }
}
async function go(p) {
  page = p; mark(p);
  const old = $('.main'), el = document.createElement('main');
  el.className = 'main';
  await run(async () => { await PAGES[p](el); if (page === p) { old.replaceWith(el); const f = $('#q', el) || $('[name=q]', el); if (f && /pos|returns/.test(p)) f.focus(); } });
  refreshBell();
}
document.addEventListener('keydown', e => { if (e.key === 'Escape') $('.pop')?.remove(); if (S.me && page === 'pos' && !$('#modals').children.length && PAGES.pos.key) PAGES.pos.key(e); });
document.addEventListener('click', e => { const p = $('.pop'); if (p && !p.contains(e.target) && !e.target.closest('#more,#usr,#bell')) p.remove(); });
document.addEventListener('contextmenu', e => { if (!/INPUT|TEXTAREA/.test(e.target.tagName)) e.preventDefault(); });

function passwordDialog() {
  modal({ title: 'تغيير كلمة المرور', ok: 'حفظ', body: `${fld('الحالية', inp('old', '', 'type="password"'))}${fld('الجديدة', inp('p1', '', 'type="password" autocomplete="new-password"'))}${fld('تأكيد الجديدة', inp('p2', '', 'type="password" autocomplete="new-password"'))}`, onOk: async m => { if (val(m.el, 'p1') !== val(m.el, 'p2')) throw 'كلمتا المرور غير متطابقتين'; await call('password_change', { old: val(m.el, 'old'), password: val(m.el, 'p1') }); toast('تغيرت كلمة المرور'); } });
}
const showCode = (code, next) => modal({ title: 'رمز الاستعادة', locked: true, ok: 'كتبته واحتفظت به', body: `<p>إذا نسيت كلمة مرور المدير فهذا الرمز هو الطريقة الوحيدة للدخول. اكتبه على ورقة واحفظه في مكان آمن. لن يظهر مرة أخرى.</p><div class="code">${h(code)}</div>`, onOk: next });

const gate = (title, text, form) => { $('#app').innerHTML = `<div class="gate"><div class="side">${S.settings.logo ? `<img src="${h(S.settings.logo)}" alt="">` : MARK}<h1>${h(title)}</h1><p>${h(text)}</p></div><div class="form"><form>${form}</form></div></div>`; return $('.gate form'); };

function loginView() {
  const f = gate(S.settings.shop_name, 'نظام البيع والمخزن', `<h1>تسجيل الدخول</h1>${fld('اسم المستخدم', inp('username'))}${fld('كلمة المرور', inp('password', '', 'type="password"'))}<button class="btn pri big">دخول</button><button type="button" class="lnk" style="align-self:center" id="fg">نسيت كلمة مرور المدير</button>`);
  $('[name=username]', f).focus();
  f.onsubmit = e => { e.preventDefault(); run(async () => { try { S.me = await call('login', { username: val(f, 'username'), password: val(f, 'password') }); } catch (x) { $('[name=password]', f).value = ''; throw x; } start(); }, $('.btn', f)); };
  $('#fg').onclick = () => modal({ title: 'استعادة حساب المدير', ok: 'تعيين كلمة المرور', body: `${fld('رمز الاستعادة', inp('code', '', 'dir="ltr"'))}${fld('كلمة المرور الجديدة', inp('password', '', 'type="password" autocomplete="new-password"'))}`, onOk: async m => { const r = await call('recover', { code: val(m.el, 'code'), password: val(m.el, 'password') }); toast(`اسم المستخدم: ${r.username}`); showCode(r.recovery, () => { }); } });
}
function setupView() {
  const cur = [['د.ع|0', 'دينار عراقي'], ['ر.س|2', 'ريال سعودي'], ['د.إ|2', 'درهم إماراتي'], ['د.ك|3', 'دينار كويتي'], ['د.أ|3', 'دينار أردني'], ['ج.م|2', 'جنيه مصري'], ['ر.ق|2', 'ريال قطري'], ['د.ب|3', 'دينار بحريني'], ['ر.ع|3', 'ريال عماني'], ['$|2', 'دولار أمريكي'], ['€|2', 'يورو']];
  let logo = '';
  const f = gate('ميزان', 'نظام بيع ومخزن يعمل على حاسبتك بدون إنترنت. لنجهز محلك في دقيقة.', `<h1>إعداد المحل</h1>${fld('اسم المحل', inp('shop_name'))}<div class="g2">${fld('الهاتف', inp('shop_phone', '', 'dir="ltr" style="text-align:right"'))}${fld('العنوان', inp('shop_address'))}</div>${fld('العملة (لا يمكن تغيير نوعها لاحقاً)', sel('cur', cur))}<label class="btn"><span id="ln">اختيار شعار المحل (اختياري)</span><input type="file" accept="image/png,image/jpeg,image/webp" hidden></label>
    <h2 style="margin-top:8px">حساب المدير</h2>${fld('اسمك', inp('name'))}${fld('اسم المستخدم للدخول', inp('username', '', 'autocomplete="off"'))}<div class="g2">${fld('كلمة المرور', inp('password', '', 'type="password" autocomplete="new-password"'))}${fld('تأكيدها', inp('p2', '', 'type="password" autocomplete="new-password"'))}</div><button class="btn pri big">بدء الاستخدام</button>`);
  $('[name=shop_name]', f).focus();
  $('input[type=file]', f).onchange = e => e.target.files[0] && run(async () => { logo = await readLogo(e.target.files[0]); $('#ln').textContent = 'تم اختيار الشعار'; });
  f.onsubmit = e => { e.preventDefault(); run(async () => { if (val(f, 'password') !== val(f, 'p2')) throw 'كلمتا المرور غير متطابقتين'; const [currency, d] = val(f, 'cur').split('|'); const o = { currency, decimals: +d, logo }; for (const k of ['shop_name', 'shop_phone', 'shop_address', 'name', 'username', 'password']) o[k] = val(f, k); const r = await call('setup', o); showCode(r.recovery, () => boot()); }, $('.btn.pri', f)); };
}
function start() { $('#app').innerHTML = ''; page = ''; const n = allowed(); shell(); if (n.length) go(n[0][0]); else $('.main').innerHTML = `<div class="card">${empty('لا توجد صلاحيات لحسابك. راجع المدير.')}</div>`; }
async function boot() {
  $('#modals').innerHTML = '';
  await run(async () => { const b = await call('boot'); S.settings = b.settings; S.perms = b.perms; S.me = b.me; if (!b.ready) setupView(); else if (!b.me) loginView(); else start(); });
}
boot();
