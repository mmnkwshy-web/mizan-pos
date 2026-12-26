'use strict';
// ---- أدوات عامة ----
const S = { me: null, token: '', settings: {}, perms: [], client: '', carts: {}, pulse: {} };
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const h = v => String(v ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const on = (el, ev, sel, fn) => el.addEventListener(ev, e => { const t = e.target.closest(sel); if (t && el.contains(t)) fn(t, e); });
const can = (...p) => !!S.me && p.some(x => S.me.perms.includes(x));
const native = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
async function call(action, payload = {}) {
  try { return await native('api', { token: S.token, action, payload }); }
  catch (e) { if (e === 'سجّل الدخول أولاً' && S.me) { S.me = null; S.token = ''; boot(); } throw e; }
}
const rid = () => [...crypto.getRandomValues(new Uint8Array(12))].map(x => x.toString(16).padStart(2, '0')).join('');

// تفضيلات هذه الحاسبة وحدها (الطابعة مثلاً)
const pref = { get(k, d = '') { try { return localStorage.getItem('mizan_' + k) ?? d; } catch { return d; } }, set(k, v) { try { v == null ? localStorage.removeItem('mizan_' + k) : localStorage.setItem('mizan_' + k, v); } catch { } } };

// ---- الأرقام والعملات ----
const digits = s => String(s ?? '').replace(/[٠-٩]/g, d => '٠١٢٣٤٥٦٧٨٩'.indexOf(d)).replace(/[۰-۹]/g, d => '۰۱۲۳۴۵۶۷۸۹'.indexOf(d)).trim();
const flat = s => digits(s).replace(/٫/g, '.').replace(/[٬,\s]/g, '');
const dec = c => c === 'usd' ? 2 : S.settings.decimals || 0;
/** نص المستخدم إلى أصغر وحدة للعملة؛ يرمي خطأ إن لم يكن رقماً صحيحاً */
function toMoney(s, c = 'main') {
  const t = flat(s), d = dec(c);
  if (!t) return 0;
  const m = /^(\d+)(?:\.(\d*))?$/.exec(t);
  if (!m || (m[2] || '').replace(/0+$/, '').length > d) throw 'المبلغ غير صحيح: ' + s;
  return Number(m[1] + (m[2] || '').slice(0, d).padEnd(d, '0'));
}
const optMoney = (s, c) => flat(s) ? toMoney(s, c) : null;
function toInt(s) { const t = flat(s); if (!t) return 0; if (!/^\d+$/.test(t)) throw 'أدخل رقماً صحيحاً'; return Number(t); }
const plain = (v, c = 'main') => { const d = dec(c), n = ((v || 0) / 10 ** d).toFixed(d); return c === 'usd' ? n.replace(/\.00$/, '') : n; };
const amt = (v, c = 'main') => { const d = dec(c); const n = Math.abs(v || 0) / 10 ** d; return n.toLocaleString('en-US', { minimumFractionDigits: c === 'usd' && Number.isInteger(n) ? 0 : d, maximumFractionDigits: d }); };
const M = (v, c = 'main') => { const sg = v < 0 ? '-' : ''; return c === 'usd' ? `<span class="num">${sg}$${amt(v, c)}</span>` : `<span class="num">${sg}${amt(v, c)}</span> ${h(S.settings.currency)}`; };
/** المبلغان معاً: دينار + دولار */
const MM = (m, u) => u ? (m ? M(m) + ' + ' : '') + M(u, 'usd') : M(m || 0);
const N = v => `<span class="num">${Number(v || 0).toLocaleString('en-US')}</span>`;
const X = v => v ? `<span class="num">${h(v)}</span>` : '-';
const T = s => { if (!s) return '-'; const H = +s.slice(11, 13); return `${X(s.slice(0, 10))} <span class="num">${String(H % 12 || 12).padStart(2, '0')}:${s.slice(14, 16)}</span> ${H < 12 ? 'ص' : 'م'}`; };
const today = () => { const d = new Date(); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
const MARK = '<svg viewBox="0 0 64 64" aria-hidden="true"><path d="M32 8v44M18 54h28M12 18h40" fill="none" stroke="#e6c65c" stroke-width="4" stroke-linecap="round"/><path d="M12 18 4 36h16zM52 18l-8 18h16z" fill="none" stroke="#fff" stroke-width="3" stroke-linejoin="round"/><path d="M4 36a8 8 0 0 0 16 0zM44 36a8 8 0 0 0 16 0z" fill="#e6c65c"/></svg>';

let actx;
function beep(kind = 'ok') {
  try {
    actx = actx || new AudioContext(); const t = actx.currentTime;
    (kind === 'bell' ? [880, 1175] : [kind === 'ok' ? 880 : 220]).forEach((f, i) => { const o = actx.createOscillator(), g = actx.createGain(), len = kind === 'bad' ? .35 : .1; o.frequency.value = f; g.gain.value = .12; o.connect(g); g.connect(actx.destination); o.start(t + i * .16); o.stop(t + i * .16 + len); });
  } catch { }
}
function toast(msg, bad) {
  const t = document.createElement('div'); t.className = 'toast' + (bad ? ' err' : ''); t.textContent = msg;
  const b = $('#toastBox'); b.append(t); while (b.children.length > 2) b.firstChild.remove();
  setTimeout(() => t.remove(), bad ? 5500 : 3000);
}
/** ينفذ عملية ويعرض الخطأ، ويمنع الضغط المزدوج على الزر */
async function run(fn, btn) {
  if (btn) { if (btn.disabled) return; btn.disabled = true; }
  try { return await fn(); }
  catch (e) { toast(typeof e === 'string' ? e : (e && e.message) || 'حدث خطأ', true); }
  finally { if (btn) btn.disabled = false; }
}
/** نافذة. onOk يعيد false لإبقائها مفتوحة؛ والخطأ يبقيها أيضاً */
function modal({ title, body, ok, okClass = 'btn-success', extra = '', wide, onOk, onOpen, locked }) {
  const back = document.activeElement, ov = document.createElement('div'); ov.className = 'ov';
  ov.innerHTML = `<form class="dlg${wide ? ' w' : ''}" role="dialog" aria-modal="true" aria-label="${h(title)}"><header><h3>${h(title)}</h3>${locked ? '' : '<button type="button" class="btn-secondary s" data-x aria-label="إغلاق">✕</button>'}</header>${body}
    ${ok || extra ? `<footer>${ok ? `<button class="ok ${okClass}">${ok}</button>` : ''}${extra}${locked || !ok ? '' : '<button type="button" class="btn-secondary" data-x>إلغاء</button>'}</footer>` : ''}</form>`;
  const m = { el: ov, close() { ov.remove(); if (back && back.isConnected) back.focus(); } };
  on(ov, 'click', '[data-x]', () => m.close());
  ov.addEventListener('keydown', e => { if (e.key === 'Escape') { e.stopPropagation(); if (!locked) m.close(); } });
  $('form', ov).addEventListener('submit', e => { e.preventDefault(); if (onOk) run(async () => { if (await onOk(m) !== false) m.close(); }, $('footer .ok', ov)); });
  $('#modals').append(ov); if (onOpen) onOpen(m);
  const f = $('[autofocus]', ov) || $('form input:not([type=hidden]),form select,form textarea', ov) || $('footer button,[data-x]', ov);
  if (f) { f.focus(); if (f.select) f.select(); }
  return m;
}
const ask = (title, text, ok, fn, danger = true) => modal({ title, body: `<p>${h(text)}</p>`, ok, okClass: danger ? 'btn-danger' : 'btn-success', onOk: fn });

const fld = (label, inner) => `<label>${label}</label>${inner}`;
const inp = (name, v = '', attr = '') => `<input type="text" name="${name}" value="${h(v)}" autocomplete="off" ${attr}>`;
const LTR = 'dir="ltr" style="text-align:right"';
const opt = (list, v) => list.map(([k, t]) => `<option value="${h(k)}"${String(k) === String(v ?? '') ? ' selected' : ''}>${h(t)}</option>`).join('');
const sel = (name, list, v, attr = '') => `<select name="${name}" ${attr}>${opt(list, v)}</select>`;
const chk = (name, label, v) => `<label class="chk"><input type="checkbox" name="${name}" ${v ? 'checked' : ''}><span>${label}</span></label>`;
const val = (r, n) => { const e = $(`[name="${n}"]`, r); return e ? (e.type === 'checkbox' ? e.checked : e.value) : ''; };
const CUR = () => [['main', S.settings.currency], ['usd', 'دولار أمريكي ($)']];
/** جدول: رؤوس، صفوف HTML جاهزة، نص الفراغ */
const table = (heads, rows, none = 'لا توجد بيانات') => `<div class="table-wrap"><table><thead><tr>${heads.map(x => `<th>${x}</th>`).join('')}</tr></thead><tbody>${rows.length ? rows.join('') : `<tr><td colspan="${heads.length}" class="empty">${none}</td></tr>`}</tbody></table></div>`;
const tr = (cells, attr = '') => `<tr ${attr}>${cells.map(c => /^<td/.test(c) ? c : `<td>${c}</td>`).join('')}</tr>`;
const act = s => `<td class="act">${s}</td>`;
const badge = (t, c = '') => `<span class="badge ${c}">${t}</span>`;
const debounce = (fn, ms = 200) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };
const search = (el, name, fn) => $(`[name="${name}"]`, el).addEventListener('input', debounce(() => run(fn)));
const enter = (input, fn) => input.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); fn(); } });

/** خانة سكنر: Enter أو Tab، أو مسح سريع متتابع من جهاز لا يرسل نهاية السطر */
const scanner = (input, fn) => {
  let t = [], timer; const go = () => { clearTimeout(timer); t = []; fn(); };
  input.addEventListener('keydown', e => { if (e.key === 'Enter' || (e.key === 'Tab' && input.value.trim())) { e.preventDefault(); go(); } });
  input.addEventListener('input', () => { clearTimeout(timer); t.push(performance.now()); if (t.length > 12) t.shift(); if (t.length >= 5 && (t[t.length - 1] - t[0]) / (t.length - 1) < 45) timer = setTimeout(go, 220); });
};

/** يصغر الصورة قبل حفظها */
async function readImage(file, max, type = 'image/jpeg') {
  const u = URL.createObjectURL(file), im = new Image(); im.src = u;
  try { await im.decode(); } catch { throw 'الملف ليس صورة صالحة'; } finally { URL.revokeObjectURL(u); }
  const k = Math.min(1, max / Math.max(im.width, im.height)), c = document.createElement('canvas');
  c.width = Math.max(1, im.width * k); c.height = Math.max(1, im.height * k);
  const g = c.getContext('2d'); if (type === 'image/jpeg') { g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height); }
  g.drawImage(im, 0, 0, c.width, c.height); return c.toDataURL(type, .8);
}
const IMGS = new Map();
/** يحمل صور المواد الظاهرة فقط */
async function loadImages(root) {
  const els = $$('img[data-img]', root), miss = [...new Set(els.map(e => e.dataset.img).filter(k => !IMGS.has(k)))];
  for (let i = 0; i < miss.length; i += 24) { const part = miss.slice(i, i + 24); const r = await call('images', { ids: part.map(k => +k.split(':')[0]) }); part.forEach(k => IMGS.set(k, r[k.split(':')[0]] || '')); }
  els.forEach(e => { const d = IMGS.get(e.dataset.img); if (d) e.src = d; });
}
const PAGES = {};
