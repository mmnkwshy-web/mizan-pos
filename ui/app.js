'use strict';
let hot = {};
const PAGES = [
  ['sell', '🛒 البيع', () => true, el => desk(el, 'sell')],
  ['stock', '📦 المخزن', () => can('stock'), stockPage],
  ['buy', '🚚 الشراء', () => can('buy'), el => desk(el, 'buy')],
  ['sales', '🧾 سجل البيع', () => can('sales'), salesPage],
  ['buys', '📥 سجل الشراء', () => can('buy'), buysPage],
  ['debtors', '📒 المديونون', () => can('debts'), debtorsPage],
  ['debt_log', '📖 سجل المديونين', () => can('debts'), debtLogPage],
  ['users', '👥 المستخدمون', () => S.me.admin, usersPage],
  ['settings', '⚙️ الإعدادات', () => true, settingsPage],
];
function go(key, arg) {
  const p = PAGES.find(x => x[0] === key); S.page = key; hot = {}; onScan = null;
  $$('.links button').forEach(b => { b.classList.toggle('on', b.dataset.go === key); b.toggleAttribute('aria-current', b.dataset.go === key); });
  // عنصر جديد لكل صفحة حتى لا تبقى أحداث الصفحة السابقة
  const old = $('#view'), el = document.createElement('main'); el.id = 'view'; el.style.cssText = 'flex:1;min-height:0;display:flex;flex-direction:column'; old.replaceWith(el);
  run(() => p[3](el, arg));
}
document.addEventListener('keydown', e => { if (hot[e.key] && !$('#modals').children.length) { e.preventDefault(); if (!e.repeat) hot[e.key](); } });

const gate = (title, body, btn, fn, extra = '') => {
  hot = {}; onScan = null; $('#modals').innerHTML = '';
  $('#app').innerHTML = `<div class="gate"><form><div class="hd">${MARK}<h1>${h(title)}</h1></div>${body}<button class="gold">${btn}</button>${extra}</form></div>`;
  const f = $('.gate form'); f.addEventListener('submit', e => { e.preventDefault(); run(() => fn(f), $('button.gold', f)); }); const i = $('[autofocus]', f) || $('input', f); if (i) i.focus(); return f;
};
const secret = (l, n, a = '') => inp(l, n, '', a).replace('type="text"', 'type="password"');
const showCode = (code, next) => modal({ title: 'رمز الاستعادة', locked: true, ok: 'كتبت الرمز عندي', body: `<p>اكتب هذا الرمز على ورقة واحفظها. إن نسيت كلمة مرور المدير فهو الطريقة الوحيدة للدخول، ولن يظهر مرة أخرى.</p><div class="code">${h(code)}</div>`, onOk: () => { next(); } });

function setupGate() {
  gate('إعداد ميزان لأول مرة', `${inp('اسم المحل', 'store')}${inp('اسم المدير', 'name')}${secret('كلمة المرور (4 أحرف على الأقل)', 'password')}${secret('أعد كتابة كلمة المرور', 'again')}`, 'بدء العمل', async f => {
    if (val(f, 'password') !== val(f, 'again')) throw 'كلمتا المرور غير متطابقتين';
    const r = await call('setup', { store: val(f, 'store'), name: val(f, 'name'), password: val(f, 'password') }); S.token = r.token; showCode(r.code, boot);
  });
}
function loginGate() {
  const last = pref.get('user'), f = gate(S.set.store_name || 'ميزان', `${sel('المستخدم', 'name', S.names.map(n => [n, n]), last)}${secret('كلمة المرور', 'password', 'autofocus')}`, 'دخول', async f => {
    const r = await call('login', { name: val(f, 'name'), password: val(f, 'password') }); pref.set('user', val(f, 'name')); S.token = r.token; await boot(); if (r.warn) toast(r.warn, true);
  }, '<button type="button" class="lite" id="fg" style="margin-top:10px">نسيت كلمة مرور المدير</button>');
  $('#fg', f).onclick = () => modal({ title: 'استعادة حساب المدير', ok: 'تعيين كلمة المرور', body: `${inp('رمز الاستعادة', 'code', '', LTR)}${secret('كلمة المرور الجديدة', 'password')}`, onOk: async m => { const r = await call('recover', { code: val(m.el, 'code'), password: val(m.el, 'password') }); pref.set('user', r.name); setTimeout(() => showCode(r.code, boot)); } });
}
async function boot() {
  const b = await call('boot'); Object.assign(S, { set: b.settings, perms: b.perms, names: b.names, me: b.user || null });
  if (b.setup) return setupGate(); if (!S.me) return loginGate();
  $('#app').innerHTML = `<header class="nav"><div class="brand">${MARK}<span>${h(S.set.store_name)}</span></div><nav class="links">${PAGES.filter(p => p[2]()).map(p => `<button type="button" data-go="${p[0]}">${p[1]}</button>`).join('')}</nav><button type="button" class="who out" id="out">${h(S.me.name)} · خروج</button></header><main id="view"></main>`;
  on($('.links'), 'click', '[data-go]', t => go(t.dataset.go));
  $('#out').onclick = () => run(async () => { await call('logout'); S.me = null; S.token = ''; S.last = null; boot(); });
  go('sell');
}
run(boot);
