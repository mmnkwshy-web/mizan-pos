'use strict';
// صفحة، عنوان، اسم القائمة، صلاحيات، مجموعة (بلا مجموعة = في الشريط)
const NAV = [
  ['pos', '🛒 نقطة البيع', 'sell', ''], ['purchase', '🧾 شراء', 'purchase', ''], ['cashier', '💵 الكاشير', 'cashier', ''],
  ['lines_pos', '📱 نقطة بيع الخطوط', 'lines_pos', 'المبيعات'], ['shifts', '📒 سجل الكاشير', 'cashier_log', 'المبيعات'], ['customers', '👥 الزبائن', 'customers', 'المبيعات'], ['debts', '💰 المديونون', 'debts', 'المبيعات'], ['returns', '↩️ المرتجعات', 'return', 'المبيعات'], ['balances', '💳 الأرصدة', 'balances', 'المبيعات'],
  ['lines_purchase', '📲 شراء الخطوط', 'lines_purchase', 'المشتريات'], ['purchases', '🧾 فواتير الشراء', 'purchases_log', 'المشتريات'], ['archive', '📜 سجل المشتريات', 'archive', 'المشتريات'],
  ['inventory', '📦 المخزن', 'inventory', 'المخزن'], ['lines', '📱 مخزن الخطوط', 'lines_stock', 'المخزن'], ['damaged', '🗑️ التوالف', 'damaged', 'المخزن'], ['stocktake', '📋 جرد المخزون', 'stocktake', 'المخزن'],
  ['materials', '⚙️ إدارة المواد', 'admin', 'الإدارة'], ['sales_log', '📊 سجل بيع', 'sales_log', 'الإدارة'], ['departments', '🗂️ الأقسام', 'departments', 'الإدارة'], ['invoice_settings', '🧾 تخصيص الفاتورة', 'invoice_settings', 'الإدارة'], ['accounts', '🔑 حسابات الموظفين', '*', 'الإدارة'], ['settings', '🛡️ إعدادات المدير', '*', 'الإدارة']];
const HEAD = { cashier: '💵 شاشة الكاشير — الوارد والصادر', purchase: '🧾 شراء (جديد ومستعمل)', inventory: '📦 جرد وقيمة المخزن', stocktake: '📋 جرد المخزون بالباركود', sales_log: '📊 سجل بيع الأقسام', departments: '🏷️ إدارة أقسام المبيعات', materials: '⚙️ إدارة المواد والمخزن', accounts: '🔑 حسابات الموظفين والصلاحيات', settings: '🛡️ إعدادات المدير والعملة', debts: '💰 المديونون — سجل الديون', balances: '💳 بطاقات الرصيد', invoice_settings: '🧾 تخصيص نصوص ولوغو الفاتورة' };
const allowed = () => NAV.filter(n => n[2] === '*' ? S.me.admin : can(n[2]));
let page = '', seq = 0;
const logoHtml = cls => S.settings.logo ? `<img src="${h(S.settings.logo)}" alt="" class="${cls || 'brand-logo'}">` : cls ? MARK : `<span class="brand-mark">${MARK}</span>`;

function shell() {
  const nav = allowed(), bar = nav.filter(n => !n[3]), menu = nav.filter(n => n[3]), seller = can('sell', 'lines_pos');
  if (!$('.navbar')) $('#app').innerHTML = '<nav class="navbar"></nav><div class="container"><h1 class="page-header"></h1><main></main></div>';
  $('.navbar').innerHTML = `<div class="brand">${logoHtml()}<span class="brand-text">${h(S.settings.store_name)}</span></div>${menu.length ? `<div class="nav-menu"><button type="button" class="nav-menu-btn" id="mb" aria-haspopup="true" aria-expanded="false">☰ القائمة</button><div class="nav-menu-panel">${[...new Set(menu.map(n => n[3]))].map((g, i) => `${i ? '<hr>' : ''}<div class="menu-title">${g}</div>${menu.filter(n => n[3] === g).map(n => `<button data-go="${n[0]}">${n[1]}</button>`).join('')}`).join('')}</div></div>` : ''}
    <div class="nav-links">${bar.map(n => `<button data-go="${n[0]}">${n[1]}${n[0] === 'cashier' ? '<span class="bell-badge" id="pn" hidden></span>' : ''}</button>`).join('')}</div>
    <div class="nav-user">${seller ? `<div class="bell-wrap"><button type="button" class="bell-btn" id="bb" aria-label="الإشعارات"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2a1.5 1.5 0 0 0-1.5 1.5v.6C7.9 4.8 6 7.2 6 10v4l-2 2.5V18h16v-1.5L18 14v-4c0-2.8-1.9-5.2-4.5-5.9v-.6A1.5 1.5 0 0 0 12 2zm0 20a2.5 2.5 0 0 0 2.5-2.5h-5A2.5 2.5 0 0 0 12 22z"/></svg><span class="bell-badge" id="bn" hidden></span></button><div class="bell-panel"><div class="bell-head"><span>🔔 إشعارات اليوم</span><small id="bp"></small></div><div class="bell-list"></div></div></div>` : ''}<button type="button" class="logout-btn" id="me" style="border-radius:999px;color:#e8f2ec!important" title="تغيير كلمة المرور">👤 ${h(S.me.name)}</button><button type="button" class="logout-btn" id="lo">خروج</button></div>`;
  if (menu.length) $('#mb').onclick = () => { const o = $('.nav-menu').classList.toggle('open'); $('#mb').setAttribute('aria-expanded', o); };
  if (seller) $('#bb').onclick = () => run(async () => {
    const p = $('.bell-panel'); if (!p.classList.toggle('open')) return;
    const l = await call('bell'); $('.bell-list').innerHTML = l.map(i => { const ok = i.status !== 'cancelled'; return `<div class="bell-item${i.unread ? ' unread' : ''}"><div class="ic">${ok ? '✅' : '❌'}</div><div class="tx"><div>${i.status === 'debt' ? 'سُجلت كدين الفاتورة' : ok ? 'تم دفع الفاتورة' : 'أُلغي الطلب'} <strong>${X(i.number)}</strong></div><div class="meta">${h(i.customer)}${ok ? ' — ' + MM(i.main, i.usd) : ''}</div><div class="meta">${i.cashier ? 'الكاشير: ' + h(i.cashier) + ' — ' : ''}${T(i.paid_at)}</div></div>${ok ? `<button class="lnk sm" data-inv="${i.id}">الوصل</button>` : ''}</div>`; }).join('') || '<div class="bell-empty">لا توجد إشعارات اليوم.</div>';
    $('#bp').textContent = S.pulse.mine ? `⏳ بانتظار الكاشير: ${S.pulse.mine}` : ''; await call('bell_read'); await pulse();
  });
  $('#me').onclick = passwordDialog; $('#lo').onclick = () => run(async () => { await call('logout').catch(() => { }); S.me = null; S.token = ''; S.carts = {}; await boot(); });
  mark(); live();
}
const mark = () => { $$('.navbar [data-go]').forEach(b => b.classList.toggle('active', b.dataset.go === page)); const m = $('#mb'); if (m) m.classList.toggle('active', !$$('.nav-links [data-go]').some(b => b.dataset.go === page)); };
document.addEventListener('click', e => {
  const g = e.target.closest('[data-go]'); if (g && S.me) { $('.nav-menu')?.classList.remove('open'); go(g.dataset.go); }
  if (!e.target.closest('.nav-menu')) $('.nav-menu')?.classList.remove('open'); if (!e.target.closest('.bell-wrap')) $('.bell-panel')?.classList.remove('open');
  const i = e.target.closest('.bell-panel [data-inv]'); if (i) invoiceDialog(+i.dataset.inv);
});
async function go(p, args = {}) {
  const my = ++seq, el = document.createElement('main');
  await run(async () => {
    await PAGES[p](el, args); if (my !== seq || !S.me) return;
    page = p; $('main').replaceWith(el); $('.page-header').textContent = el.title || HEAD[p] || (NAV.find(n => n[0] === p) || [])[1] || ''; el.removeAttribute('title'); mark(); live(); scrollTo(0, 0); if (el.first) el.first.focus({ preventScroll: true });
  });
  pulse();
}
// ---- التحديث الحي: الجرس، طلبات الكاشير، والكميات ----
function live() {
  const p = S.pulse, i = p.income || {}, badge_ = (id, n) => { const e = $(id); if (e) { e.hidden = !n; e.textContent = n > 9 ? '9+' : n; } };
  badge_('#bn', p.unread); badge_('#pn', p.pending); const set = (k, v) => $$(`[data-live="${k}"]`).forEach(e => { e.innerHTML = v; });
  set('mine', p.mine || 0); set('main', M(i.main || 0)); set('usd', M(i.usd || 0, 'usd')); set('count', i.count || 0);
}
let busy = false, offline = false;
async function pulse() {
  if (!S.me || busy) return; busy = true;
  try {
    const n = await call('pulse'), o = S.pulse; S.pulse = n; live(); if (offline) { offline = false; toast('عاد الاتصال بالحاسبة الرئيسية'); }
    if (o.rev) {
      if (n.unread > o.unread) { beep('bell'); const b = $('#bb'); if (b) { b.classList.remove('ring'); void b.offsetWidth; b.classList.add('ring'); } toast('وصل إشعار جديد من الكاشير بخصوص فاتورتك'); }
      if (n.pending > o.pending && can('cashier')) beep('bell');
      const el = $('main'); if (n.rev !== o.rev && el && el.refresh && !$('#modals').children.length) await el.refresh();
    }
  } catch (e) { if (S.client && !offline) { offline = true; toast(String(e), true); } }
  finally { busy = false; }
}
setInterval(pulse, 4000);
document.addEventListener('keydown', e => {
  // بعض أجهزة السكنر تنهي السطر بـ Ctrl+J أو Ctrl+M بدل Enter
  if (e.ctrlKey && !e.altKey && /^Key[JM]$/.test(e.code) && /INPUT|TEXTAREA/.test(e.target.tagName)) { e.preventDefault(); if (e.target.tagName === 'TEXTAREA') document.execCommand('insertText', false, '\n'); else e.target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })); return; }
  if (e.key === 'Escape') { $('.nav-menu')?.classList.remove('open'); $('.bell-panel')?.classList.remove('open'); }
  const el = $('main'); if (S.me && el && el.keys && !$('#modals').children.length) el.keys(e);
});
document.addEventListener('contextmenu', e => { if (!/INPUT|TEXTAREA/.test(e.target.tagName)) e.preventDefault(); });

// ---- الدخول والإعداد ----
const pwIn = (n, a = '') => `<input type="password" name="${n}" dir="ltr" autocomplete="${a || 'current-password'}">`;
const passwordDialog = () => modal({ title: 'تغيير كلمة المرور', ok: '💾 حفظ', body: `${fld('الحالية', pwIn('old'))}${fld('الجديدة', pwIn('p1', 'new-password'))}${fld('تأكيد الجديدة', pwIn('p2', 'new-password'))}`, onOk: async m => { if (val(m.el, 'p1') !== val(m.el, 'p2')) throw 'كلمتا المرور غير متطابقتين'; await call('password_change', { old: val(m.el, 'old'), password: val(m.el, 'p1') }); toast('تغيرت كلمة المرور'); } });
const showCode = (code, next) => modal({ title: '🔑 رمز الاستعادة', locked: true, ok: 'كتبته واحتفظت به', body: `<p>إذا نسيت كلمة مرور المدير فهذا الرمز هو الطريقة الوحيدة للدخول. اكتبه على ورقة واحفظه في مكان آمن. لن يظهر مرة أخرى.</p><div class="code">${h(code)}</div>`, onOk: next });
const gate = (title, inner) => { $('#app').innerHTML = `<div class="gate">${inner.replace('{HD}', `<div class="hd">${logoHtml('x')}<h1>${h(title)}</h1></div>`)}</div>`; return $('.gate form') || $('.gate .in'); };
function enterAs(me) { S.me = me; S.token = me.token; S.pulse = {}; S.carts = {}; page = ''; $('#app').innerHTML = ''; shell(); const n = allowed(); if (n.length) go(n[0][0]); else $('main').innerHTML = '<div class="card empty">لا توجد صلاحيات لحسابك. راجع المدير.</div>'; }

function loginView() {
  const f = gate(S.settings.store_name, `<form>{HD}${fld('اسم المستخدم', inp('username', '', 'dir="ltr"'))}${fld('كلمة المرور', pwIn('password'))}<button class="btn-success" style="width:100%">تسجيل الدخول</button><div class="row sm" style="justify-content:center;margin-top:14px">${S.client ? `<span class="muted">متصل بالحاسبة الرئيسية ${X(S.client)}</span><button type="button" class="lnk" id="dc">فصل</button>` : '<button type="button" class="lnk" id="fg">نسيت كلمة مرور المدير</button>'}</div></form>`);
  $('[name=username]', f).focus();
  f.onsubmit = e => { e.preventDefault(); run(async () => { let me; try { me = await call('login', { username: digits(val(f, 'username')), password: val(f, 'password') }); } catch (x) { $('[name=password]', f).value = ''; throw x; } enterAs(me); }, $('button', f)); };
  if (S.client) $('#dc').onclick = disconnect; else $('#fg').onclick = () => modal({ title: 'استعادة حساب المدير', ok: 'تعيين كلمة المرور', body: `${fld('رمز الاستعادة', inp('code', '', 'dir="ltr"'))}${fld('كلمة المرور الجديدة', pwIn('password', 'new-password'))}`, onOk: async m => { const r = await call('recover', { code: val(m.el, 'code'), password: val(m.el, 'password') }); toast(`اسم المستخدم: ${r.username}`); showCode(r.recovery, () => { }); } });
}
const disconnect = () => ask('فصل الجهاز', 'سينفصل هذا الجهاز عن الحاسبة الرئيسية. يمكنك ربطه مجدداً برمز الربط.', 'فصل', async () => { await call('device_disconnect'); S.client = ''; await boot(); });
function chooseView() {
  const e = gate('ميزان', `<div class="in">{HD}<p style="text-align:center" class="muted">كيف ستستخدم هذه الحاسبة؟</p><button class="choice" id="a"><b>🏪 متجر جديد (الحاسبة الرئيسية)</b><span class="sm muted">تحفظ كل البيانات هنا. اخترها إذا كانت عندك حاسبة واحدة، أو للحاسبة الأساسية في المحل.</span></button><button class="choice" id="b"><b>🖧 الاتصال بحاسبة رئيسية</b><span class="sm muted">لحاسبة موظف على نفس الشبكة. تحتاج رمز الربط من المدير.</span></button></div>`);
  $('#a', e).onclick = setupView; $('#b', e).onclick = connectView;
}
function connectView() {
  const f = gate('الاتصال بالحاسبة الرئيسية', `<form>{HD}<p class="sm muted">على الحاسبة الرئيسية: القائمة، ثم إعدادات المدير، ثم فعّل «العمل على الشبكة» لترى رمز الربط والعنوان.</p><label>الحاسبة الرئيسية</label><div class="row" style="flex-wrap:nowrap;margin-bottom:12px"><select name="found" class="sp"><option value="">جارٍ البحث في الشبكة...</option></select><button type="button" class="btn-secondary" id="rf">بحث</button></div>${fld('أو اكتب عنوانها يدوياً', inp('addr', '', 'dir="ltr" placeholder="192.168.1.10"'))}${fld('رمز الربط', inp('code', '', 'dir="ltr" placeholder="XXXX-XXXX-XXXX-XXXX" style="text-transform:uppercase"'))}<button class="btn-success" style="width:100%">اتصال</button><div style="text-align:center;margin-top:12px"><button type="button" class="lnk" id="bk">رجوع</button></div></form>`);
  const find = b => run(async () => { const l = await call('device_discover'), s = $('[name=found]', f); if (!s) return; s.innerHTML = l.length ? opt(l.map(x => [x.addr, `${x.name} — ${x.addr}`])) : '<option value="">لم يُعثر على حاسبة. اكتب العنوان يدوياً.</option>'; if (l.length) $('[name=addr]', f).value = l[0].addr; }, b);
  $('[name=found]', f).onchange = e => { $('[name=addr]', f).value = e.target.value; }; $('#rf', f).onclick = e => find(e.currentTarget); $('#bk', f).onclick = chooseView; find();
  f.onsubmit = e => { e.preventDefault(); run(async () => { await call('device_connect', { addr: digits(val(f, 'addr')), code: val(f, 'code') }); toast('تم الاتصال بالحاسبة الرئيسية'); await boot(); }, $('.btn-success', f)); };
}
function setupView() {
  const cur = [['د.ع|0', 'دينار عراقي'], ['ر.س|2', 'ريال سعودي'], ['د.إ|2', 'درهم إماراتي'], ['د.ك|3', 'دينار كويتي'], ['د.أ|3', 'دينار أردني'], ['ج.م|2', 'جنيه مصري'], ['ر.ق|2', 'ريال قطري'], ['د.ب|3', 'دينار بحريني'], ['ر.ع|3', 'ريال عماني'], ['ل.س|0', 'ليرة سورية'], ['ل.ل|0', 'ليرة لبنانية']]; let logo = '';
  const f = gate('إعداد المتجر', `<form style="width:520px">{HD}${fld('اسم المتجر', inp('store_name'))}<div class="g2"><div>${fld('الهاتف', inp('store_phone', '', LTR))}</div><div>${fld('العنوان', inp('store_address'))}</div></div>${fld('العملة الأساسية <span class="muted">(الدولار متاح دائماً كعملة ثانية)</span>', sel('cur', cur))}<label class="btn-secondary" style="width:100%;margin-bottom:12px"><span id="ln">اختيار لوغو المتجر (اختياري)</span><input type="file" accept="image/*" hidden></label><h3>حساب المدير</h3><div class="g2"><div>${fld('اسمك', inp('name'))}</div><div>${fld('اسم المستخدم للدخول', inp('username', '', LTR))}</div><div>${fld('كلمة المرور', pwIn('password', 'new-password'))}</div><div>${fld('تأكيدها', pwIn('p2', 'new-password'))}</div></div><button class="btn-success" style="width:100%">بدء الاستخدام</button><div style="text-align:center;margin-top:12px"><button type="button" class="lnk" id="bk">رجوع</button></div></form>`);
  $('[name=store_name]', f).focus(); $('#bk', f).onclick = chooseView; $('input[type=file]', f).onchange = e => e.target.files[0] && run(async () => { logo = await readImage(e.target.files[0], 360, 'image/png'); $('#ln').textContent = 'تم اختيار اللوغو'; });
  f.onsubmit = e => { e.preventDefault(); run(async () => { if (val(f, 'password') !== val(f, 'p2')) throw 'كلمتا المرور غير متطابقتين'; const [currency, d] = val(f, 'cur').split('|'), o = { currency, decimals: +d, logo }; for (const k of ['store_name', 'store_phone', 'store_address', 'name', 'username', 'password']) o[k] = val(f, k); const me = await call('setup', o); showCode(me.recovery, async () => { S.settings = (await call('boot')).settings; delete me.recovery; enterAs(me); }); }, $('.btn-success', f)); };
}
async function boot() {
  $('#modals').innerHTML = '';
  try { const b = await call('boot'); S.settings = b.settings; S.perms = b.perms; S.client = b.client || ''; S.me = null; if (b.ready) loginView(); else chooseView(); }
  catch (e) { S.client = 'x'; const d = gate('لا يوجد اتصال', `<div class="in">{HD}<p>${h(e)}</p><button class="btn-success" id="r" style="width:100%">إعادة المحاولة</button><div style="text-align:center;margin-top:12px"><button class="lnk" id="d">فصل هذا الجهاز أو ربطه من جديد</button></div></div>`); $('#r', d).onclick = ev => run(boot, ev.currentTarget); $('#d', d).onclick = disconnect; }
}
boot();
