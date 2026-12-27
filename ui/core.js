'use strict';
// ---- أدوات عامة ----
const S = { me: null, token: '', set: {}, perms: [], names: [], page: '', last: null };
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const h = v => String(v ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const on = (el, ev, sel, fn) => el.addEventListener(ev, e => { const t = e.target.closest(sel); if (t && el.contains(t)) fn(t, e); });
const can = p => !!S.me && S.me.perms.includes(p);
const native = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
async function call(action, payload = {}) {
  try { return await native('api', { token: S.token, action, payload }); }
  catch (e) { if (e === 'سجّل الدخول أولاً' && S.me) { S.me = null; S.token = ''; boot(); } throw e; }
}
// إعدادات هذه الحاسبة: الطابعة وحجم الملصق، والفاتورة غير المكتملة
const pref = { get(k, d = '') { try { return localStorage.getItem('kasher_' + k) ?? d; } catch { return d; } }, set(k, v) { try { localStorage.setItem('kasher_' + k, v); } catch { } } };

const digits = s => String(s ?? '').replace(/[٠-٩]/g, d => '٠١٢٣٤٥٦٧٨٩'.indexOf(d)).replace(/[۰-۹]/g, d => '۰۱۲۳۴۵۶۷۸۹'.indexOf(d)).trim();
/** نص المستخدم إلى رقم صحيح؛ الفراغ صفر، وغير الرقم خطأ */
function int(s, label = 'الرقم') { const t = digits(s).replace(/[٬,،\s]/g, ''); if (!t) return 0; if (!/^-?\d{1,13}$/.test(t)) throw `${label} غير صحيح: ${s}`; return Number(t); }
const fmt = v => Number(v || 0).toLocaleString('en-US');
const N = v => `<span class="num">${fmt(v)}</span>`;
const M = v => `${N(v)} ${h(S.set.currency)}`;
const X = v => v ? `<span class="num">${h(v)}</span>` : '-';
const clock = s => { const H = +s.slice(11, 13); return `${H % 12 || 12}:${s.slice(14, 16)} ${H < 12 ? 'ص' : 'م'}`; };
const T = s => s ? `${X(s.slice(0, 10))} <span class="muted">${h(clock(s))}</span>` : '-';
const day = (off = 0) => { const d = new Date(); d.setDate(d.getDate() + off); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
const MARK = '<svg viewBox="0 0 64 64" aria-hidden="true"><path d="M32 8v44M18 54h28M12 18h40" fill="none" stroke="#e6c65c" stroke-width="4" stroke-linecap="round"/><path d="M12 18 4 36h16zM52 18l-8 18h16z" fill="none" stroke="#fff" stroke-width="3" stroke-linejoin="round"/><path d="M4 36a8 8 0 0 0 16 0zM44 36a8 8 0 0 0 16 0z" fill="#e6c65c"/></svg>';

let actx;
function beep(ok) {
  try { actx = actx || new AudioContext(); const t = actx.currentTime, o = actx.createOscillator(), g = actx.createGain(); o.frequency.value = ok ? 880 : 220; g.gain.value = .12; o.connect(g); g.connect(actx.destination); o.start(t); o.stop(t + (ok ? .09 : .35)); } catch { }
}
function toast(msg, bad) {
  const t = document.createElement('div'); t.className = 'toast' + (bad ? ' err' : ''); t.textContent = msg;
  const b = $('#toastBox'); b.append(t); while (b.children.length > 2) b.firstChild.remove();
  setTimeout(() => t.remove(), bad ? 5500 : 2500);
}
const why = e => typeof e === 'string' ? e : (e && e.message) || 'حدث خطأ';
/** ينفذ عملية ويعرض الخطأ، ويمنع الضغط المزدوج على الزر */
async function run(fn, btn) {
  if (btn) { if (btn.disabled) return; btn.disabled = true; }
  try { return await fn(); } catch (e) { beep(false); toast(why(e), true); } finally { if (btn) btn.disabled = false; }
}
/** نافذة. onOk يعيد false لإبقائها مفتوحة؛ والخطأ يبقيها أيضاً */
function modal({ title, body, ok, okClass = 'gold', extra = '', wide, onOk, onOpen, locked }) {
  const back = document.activeElement, ov = document.createElement('div'); ov.className = 'ov';
  ov.innerHTML = `<form class="dlg${wide ? ' w' : ''}" role="dialog" aria-modal="true" aria-label="${h(title)}"><header><h3>${h(title)}</h3>${locked ? '' : '<button type="button" class="lite s" data-x aria-label="إغلاق">✕</button>'}</header>${body}
    ${ok || extra ? `<footer>${ok ? `<button class="ok ${okClass}">${ok}</button>` : ''}${extra}</footer>` : ''}</form>`;
  const m = { el: ov, close() { ov.remove(); if (back && back.isConnected) back.focus(); } };
  on(ov, 'click', '[data-x]', () => m.close());
  $('form', ov).addEventListener('submit', e => { e.preventDefault(); if (onOk) run(async () => { if (await onOk(m) !== false) m.close(); }, $('footer .ok', ov)); });
  $('#modals').append(ov); if (onOpen) onOpen(m);
  const f = $('[autofocus]', ov) || $('.dlg input:not([hidden]),.dlg select', ov) || $('footer button,[data-x]', ov);
  if (f) { f.focus(); if (f.select) f.select(); }
  return m;
}
/** Esc يغلق النافذة العليا أينما كان المؤشر */
document.addEventListener('keydown', e => { if (e.key !== 'Escape') return; const x = $('#modals > .ov:last-child [data-x]'); if (x) { e.preventDefault(); x.click(); } });
const ask = (title, text, ok, fn) => modal({ title, body: `<p>${h(text)}</p>`, ok, okClass: 'bad', onOk: fn });

const inp = (label, name, v = '', attr = '') => `<div><label for="f_${name}">${label}</label><input type="text" id="f_${name}" name="${name}" value="${h(v)}" autocomplete="off" ${attr}></div>`;
const opt = (list, v) => list.map(([k, t]) => `<option value="${h(k)}"${String(k) === String(v ?? '') ? ' selected' : ''}>${h(t)}</option>`).join('');
const sel = (label, name, list, v) => `<div><label for="f_${name}">${label}</label><select id="f_${name}" name="${name}">${opt(list, v)}</select></div>`;
const chk = (label, name, v) => `<label class="chk"><input type="checkbox" name="${name}" ${v ? 'checked' : ''}><span>${label}</span></label>`;
const val = (r, n) => { const e = $(`[name="${n}"]`, r); return e ? (e.type === 'checkbox' ? e.checked : e.value.trim()) : ''; };
const LTR = 'dir="ltr" style="text-align:right"';
const table = (heads, rows, none = 'لا توجد بيانات') => `<div class="tw"><table><thead><tr>${heads.map(x => `<th>${x}</th>`).join('')}</tr></thead><tbody>${rows.length ? rows.join('') : `<tr><td colspan="${heads.length}" class="empty">${none}</td></tr>`}</tbody></table></div>`;
const tr = (cells, attr = '') => `<tr ${attr}>${cells.map(c => /^<td/.test(c) ? c : `<td>${c}</td>`).join('')}</tr>`;
const act = s => `<td class="act">${s}</td>`;
const stat = (l, v) => `<div>${l}<b>${v}</b></div>`;
const debounce = (fn, ms = 180) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };

/**
 * السكنر يكتب أسرع من الإنسان. إن مُسح باركود والمؤشر في خانة أخرى (العدد أو الهاتف مثلاً)
 * تعود الخانة كما كانت ويذهب الباركود إلى المكان الصحيح بدل أن يصير عدداً أو سعراً.
 */
let onScan = null;
(() => {
  let buf = '', last = 0, el = null, before = '';
  document.addEventListener('keydown', e => {
    if (!onScan || $('#modals').children.length || e.ctrlKey || e.altKey || e.metaKey) { buf = ''; return; }
    const now = performance.now(), a = document.activeElement;
    if (e.key.length === 1) {
      if (now - last > 50 || a !== el) { buf = ''; el = a; before = a && 'value' in a ? a.value : ''; }
      buf += e.key; last = now; return;
    }
    if ((e.key === 'Enter' || e.key === 'Tab') && buf.length >= 5 && now - last < 80 && !(a && a.dataset.scan !== undefined)) {
      e.preventDefault(); e.stopPropagation();
      if (a && 'value' in a && a.tagName === 'INPUT') a.value = before;
      const code = buf; buf = ''; onScan(digits(code)); return;
    }
    if (e.key !== 'Shift') buf = '';
  }, true);
})();
