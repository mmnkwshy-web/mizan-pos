'use strict';
// ---- أدوات عامة ----
const S = { me: null, settings: {}, perms: [], cart: [], customer: null, discount: 0 };
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const h = v => String(v ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const on = (el, ev, sel, fn) => el.addEventListener(ev, e => { const t = e.target.closest(sel); if (t && el.contains(t)) fn(t, e); });
const can = p => !!S.me && S.me.perms.includes(p);
const native = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const call = (action, payload = {}) => native('api', { action, payload });

const latin = s => String(s ?? '').replace(/[٠-٩]/g, d => '٠١٢٣٤٥٦٧٨٩'.indexOf(d)).replace(/[۰-۹]/g, d => '۰۱۲۳۴۵۶۷۸۹'.indexOf(d)).replace(/٫/g, '.').replace(/[٬,\s]/g, '');
/** يحول الأرقام العربية إلى لاتينية دون حذف شيء */
const digits = s => String(s ?? '').replace(/[٠-٩۰-۹]/g, latin).trim();
const dec = () => S.settings.decimals || 0;
/** نص المستخدم إلى أصغر وحدة للعملة؛ يرمي خطأ إن لم يكن رقماً */
function toMoney(s) {
  const t = latin(s);
  if (!t) return 0;
  const m = /^(-?)(\d+)(?:\.(\d*))?$/.exec(t);
  if (!m || (m[3] || '').replace(/0+$/, '').length > dec()) throw 'المبلغ غير صحيح';
  return (m[1] ? -1 : 1) * Number(m[2] + (m[3] || '').slice(0, dec()).padEnd(dec(), '0'));
}
function toInt(s) {
  const t = latin(s);
  if (!t) return 0;
  if (!/^-?\d+$/.test(t)) throw 'أدخل رقماً صحيحاً';
  return Number(t);
}
const plain = v => (v / 10 ** dec()).toFixed(dec());
const amt = v => (v / 10 ** dec()).toLocaleString('en-US', { minimumFractionDigits: dec(), maximumFractionDigits: dec() });
const M = v => `<span class="num">${amt(v || 0)}</span> <span class="sm">${h(S.settings.currency)}</span>`;
const N = v => `<span class="num">${Number(v || 0).toLocaleString('en-US')}</span>`;
const phone = s => s ? `<span class="num">${h(s)}</span>` : '';
const D = s => s ? `<span class="num sm">${h(s.slice(0, 16))}</span>` : '';
const day = (back = 0) => { const d = new Date(); d.setDate(d.getDate() - back); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };

const ICONS = {
  pos: '<path d="M4 7h16l-1.5 9h-13zM4 7 3 3H1M8 20h.01M17 20h.01"/>', cashier: '<rect x="2" y="6" width="20" height="12" rx="2"/><circle cx="12" cy="12" r="3"/><path d="M6 12h.01M18 12h.01"/>',
  invoices: '<path d="M5 3h14v18l-3-2-2 2-2-2-2 2-2-2-3 2zM9 8h6M9 12h6"/>', returns: '<path d="M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3"/>',
  customers: '<circle cx="9" cy="8" r="4"/><path d="M2 21a7 7 0 0 1 14 0M16 4a4 4 0 0 1 0 8M22 21a7 7 0 0 0-4-6"/>', products: '<path d="M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 5 9-5M12 13v8"/>',
  purchase: '<path d="M12 3v12M7 10l5 5 5-5M4 17v4h16v-4"/>', stocktake: '<path d="M9 4h6v3H9zM9 5H5v16h14V5h-4M8 13l3 3 5-5"/>',
  wallets: '<path d="M3 6h16v14H3zM3 6l12-3v3M15 11h6v5h-6z"/>', reports: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>',
  users: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>', settings: '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m21 21-4.5-4.5"/>', x: '<path d="M6 6l12 12M18 6 6 18"/>', bell: '<path d="M6 9a6 6 0 0 1 12 0c0 6 2 7 2 7H4s2-1 2-7M10 20a2 2 0 0 0 4 0"/>',
  grid: '<path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"/>', print: '<path d="M7 8V3h10v5M7 17H3V8h18v9h-4M7 14h10v7H7z"/>', down: '<path d="m6 9 6 6 6-6"/>',
};
const ic = n => `<svg class="ic" viewBox="0 0 24 24" aria-hidden="true">${ICONS[n] || ''}</svg>`;
const MARK = '<svg viewBox="0 0 64 64" aria-hidden="true"><path d="M32 8v44M18 54h28M12 18h40" fill="none" stroke="#e3c477" stroke-width="4" stroke-linecap="round"/><path d="M12 18 4 36h16zM52 18l-8 18h16z" fill="none" stroke="#fff" stroke-width="3" stroke-linejoin="round"/><path d="M4 36a8 8 0 0 0 16 0zM44 36a8 8 0 0 0 16 0z" fill="#e3c477"/></svg>';

function toast(msg, bad) {
  const t = document.createElement('div');
  t.className = 'toast' + (bad ? ' err' : '');
  t.textContent = msg;
  $('#toasts').append(t);
  while ($('#toasts').children.length > 2) $('#toasts').firstChild.remove();
  setTimeout(() => t.remove(), bad ? 5000 : 2600);
}
/** ينفذ عملية ويعرض الخطأ، ويمنع الضغط المزدوج على الزر */
async function run(fn, btn) {
  if (btn) { if (btn.disabled) return; btn.disabled = true; }
  try { return await fn(); }
  catch (e) { toast(typeof e === 'string' ? e : (e && e.message) || 'حدث خطأ', true); }
  finally { if (btn) btn.disabled = false; }
}

/** نافذة. onOk يعيد false لإبقائها مفتوحة؛ والخطأ يبقيها أيضاً */
function modal({ title, body, ok, okClass = 'pri', extra = '', wide, onOk, onOpen, locked }) {
  const back = document.activeElement;
  const ov = document.createElement('div');
  ov.className = 'ov';
  ov.innerHTML = `<form class="dlg${wide ? ' w' : ''}" role="dialog" aria-modal="true" aria-label="${h(title)}"><header><h2>${h(title)}</h2>${locked ? '' : `<button type="button" class="btn s" data-x aria-label="إغلاق">${ic('x')}</button>`}</header>
    <div class="bd">${body}</div>${ok || extra ? `<footer>${ok ? `<button class="btn ${okClass}">${h(ok)}</button>` : ''}${extra}${locked ? '' : '<span class="sp"></span><button type="button" class="btn" data-x>إغلاق</button>'}</footer>` : ''}</form>`;
  const m = { el: ov, close() { ov.remove(); if (back && back.isConnected) back.focus(); } };
  on(ov, 'click', '[data-x]', () => m.close());
  ov.addEventListener('keydown', e => { if (e.key === 'Escape' && !locked) { e.stopPropagation(); m.close(); } });
  $('form', ov).addEventListener('submit', e => {
    e.preventDefault();
    if (!onOk) return;
    run(async () => { if (await onOk(m) !== false) m.close(); }, $('footer .btn:not([type=button])', ov));
  });
  $('#modals').append(ov);
  if (onOpen) onOpen(m);
  const f = $('[autofocus]', ov) || $('.bd input,.bd select,.bd textarea', ov) || $('footer .btn,[data-x]', ov);
  if (f) { f.focus(); if (f.select) f.select(); }
  return m;
}
const ask = (title, text, ok, fn, danger) => modal({ title, body: `<p>${h(text)}</p>`, ok, okClass: danger ? 'dan' : 'pri', onOk: fn });

const fld = (label, inner) => `<label class="fld"><span>${label}</span>${inner}</label>`;
const inp = (name, val = '', attr = '') => `<input class="in" name="${name}" value="${h(val)}" autocomplete="off" ${attr}>`;
const sel = (name, opts, val, attr = '') => `<select class="in" name="${name}" ${attr}>${opts.map(([v, t]) => `<option value="${h(v)}"${String(v) === String(val ?? '') ? ' selected' : ''}>${h(t)}</option>`).join('')}</select>`;
const val = (r, n) => { const e = $(`[name="${n}"]`, r); return e ? (e.type === 'checkbox' ? e.checked : e.value) : ''; };
const empty = t => `<div class="empty">${t}</div>`;
const debounce = (fn, ms = 180) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };
const KIND = { normal: 'عادية', serial: 'أرقام تسلسلية', balance: 'بطاقة رصيد' };
const STATUS = { pending: '<span class="tag gold">بانتظار الدفع</span>', paid: '<span class="tag">مدفوعة</span>', cancelled: '<span class="tag red">ملغاة</span>' };
const METHOD = { cash: 'نقداً', card: 'بطاقة' };
const PAGES = {};
