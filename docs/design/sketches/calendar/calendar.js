{
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
// ---------- made-up studio
const T = [['ines', 'Ines Brook'], ['tess', 'Tess Reed'], ['maya', 'Maya Lind'], ['jo', 'Jo Park'], ['noor', 'Noor Haddad']].map(([id, name], n) => ({ id, name, first: name.split(' ')[0], c: `var(--t${n})` }));
const R = [['main', 'Main studio', 12], ['small', 'Small studio', 8], ['ref', 'Reformer room', 4]].map(([id, name, cap]) => ({ id, name, cap }));
const K = { flow: ['Prenatal flow', 60, 'main', ['ines', 'tess']], gentle: ['Gentle stretch', 45, 'main', ['tess', 'ines']], mat: ['Mat Pilates', 50, 'small', ['jo', 'maya']], baby: ['Mom and baby', 50, 'small', ['maya', 'jo']], basics: ['Reformer basics', 50, 'ref', ['jo', 'maya']], birth: ['Birth prep', 120, 'main', ['noor']], pr: ['Private reformer', 50, 'ref', ['jo', 'maya'], 1], py: ['Private yoga', 60, 'small', ['ines', 'tess'], 1] };
const WEEK = [[0, '7:00', 'flow', 'ines'], [0, '9:30', 'baby', 'maya'], [0, '12:00', 'mat', 'jo'], [0, '17:30', 'flow', 'tess'], [0, '18:45', 'gentle', 'tess'], [1, '9:30', 'flow', 'ines'], [1, '11:00', 'baby', 'maya'], [1, '12:00', 'basics', 'jo'], [1, '18:00', 'birth', 'noor'], [1, '18:00', 'mat', 'jo'], [2, '7:00', 'flow', 'tess'], [2, '9:30', 'baby', 'maya'], [2, '12:00', 'mat', 'jo'], [2, '17:30', 'flow', 'ines'], [2, '18:45', 'gentle', 'tess'], [3, '9:30', 'flow', 'ines'], [3, '11:00', 'basics', 'jo'], [3, '12:15', 'gentle', 'tess'], [3, '18:00', 'flow', 'tess'], [3, '18:00', 'mat', 'maya'], [4, '7:00', 'flow', 'ines'], [4, '9:30', 'baby', 'maya'], [4, '10:30', 'mat', 'jo'], [4, '12:00', 'flow', 'tess'], [5, '9:00', 'flow', 'ines'], [5, '10:30', 'mat', 'jo'], [5, '10:30', 'gentle', 'tess'], [6, '10:00', 'gentle', 'ines']];
const PRIV = [[0, '14:00', 'pr', 'jo'], [1, '14:30', 'pr', 'jo'], [1, '10:00', 'pr', 'maya'], [1, '14:00', 'py', 'tess'], [2, '14:00', 'pr', 'jo'], [3, '15:00', 'pr', 'maya'], [3, '14:00', 'py', 'ines'], [4, '14:30', 'pr', 'jo'], [5, '12:00', 'pr', 'jo']];
const GIVEN = 'Ada,Bea,Cora,Dina,Ella,Faye,Gia,Hana,Iris,June,Kira,Lena,Mei,Nina,Olive,Priya,Ruth,Sofia,Thea,Uma,Vera,Wren,Yara,Zoe'.split(','), FAMILY = 'Stone,Cole,Hart,Lane,Marsh,Webb,Frost,Reyes,Dale,Quinn'.split(',');
const person = (n) => `${GIVEN[n % 24]} ${FAMILY[(n * 7 + (n / 24 | 0)) % 10]}`;
const mins = (t) => { const [h, m] = t.split(':').map(Number); return h * 60 + m; };
const TODAY = 1, NOW = 610, FROM = 360, TO = 1290, MON = Date.UTC(2027, 0, 4);
let seed = 7; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
let items, H, X, mine, nextId;
function makeUp() {
  seed = 7; items = []; X = {}; mine = new Set(); nextId = 1;
  for (let w = -2; w <= 8; w += 1) {
    WEEK.forEach(([wd, t, k, who], n) => {
      const cap = R.find((r) => r.id === K[k][2]).cap, near = w < 0 ? .8 : w === 0 ? .78 : w === 1 ? .5 : .15;
      const want = Math.round(cap * (near + rnd() * .45 - .1)), b = Math.max(0, Math.min(cap, want));
      items.push({ id: nextId++, d: w * 7 + wd, s: mins(t), m: K[k][1], k, t: who, r: K[k][2], cap, b, w: want > cap && w >= 0 ? want - cap : 0, series: `s${n}`, p: nextId * 5 });
    });
    if (w >= 0 && w < 3) PRIV.forEach(([wd, t, k, who], n) => { if (w === 0 || (n + w) % 2) items.push({ id: nextId++, d: w * 7 + wd, s: mins(t), m: K[k][1], k, t: who, r: K[k][2], cap: 1, b: 1, w: 0, client: person(nextId * 3) }); });
  }
  const at = (d, s, k) => items.find((i) => i.d === d && i.s === mins(s) && i.k === k);
  at(3, '12:15', 'gentle').t = ''; at(1, '9:30', 'flow').here = 7;
  items.push({ id: nextId++, d: 5, s: mins('15:00'), m: 120, k: 'birth', t: 'noor', r: 'main', cap: 12, b: 0, w: 0, draft: true });
  items.push({ id: nextId++, d: 4, s: mins('16:30'), m: 50, k: 'mat', t: 'maya', r: 'small', cap: 8, b: 0, w: 0 });
  const every = (days, ...spans) => days.flatMap((wd) => spans.map(([a, b]) => ({ wd, s: mins(a), m: mins(b) - mins(a) })));
  H = { jo: [...every([0, 1, 2, 4], ['13:00', '17:00']), ...every([5], ['11:30', '14:00'])], maya: every([1, 3], ['10:00', '11:00'], ['13:00', '17:00']), ines: every([0, 3], ['13:00', '16:00']), tess: every([1, 2], ['13:00', '16:30']), noor: [] };
}
// ---------- days and words
const date = (d) => new Date(MON + d * 864e5), fmt = (d, o) => date(d).toLocaleDateString('en-US', { timeZone: 'UTC', ...o });
const wdOf = (d) => ((d % 7) + 7) % 7, long = (d) => fmt(d, { weekday: 'long', month: 'long', day: 'numeric' }), short = (d) => fmt(d, { weekday: 'short', month: 'short', day: 'numeric' });
const clock = (m, tail = true) => `${((m / 60 | 0) + 11) % 12 + 1}${m % 60 ? `:${String(m % 60).padStart(2, '0')}` : ''}${tail ? (m % 1440 < 720 ? ' AM' : ' PM') : ''}`;
const span = (s, m) => `${clock(s, (s < 720) !== (s + m < 720))} to ${clock(s + m)}`;
const iso = (d) => date(d).toISOString().slice(0, 10), hhmm = (m) => `${String(m / 60 | 0).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
const teacher = (id) => T.find((t) => t.id === id), room = (id) => R.find((r) => r.id === id);
const nameOf = (i) => (i.client ? i.client : K[i.k][0]), isPrivate = (i) => Boolean(K[i.k]?.[4]);
const color = (i) => teacher(i.t)?.c ?? 'var(--t5)', isPast = (i) => i.d < TODAY || (i.d === TODAY && i.s <= NOW);
const people = (n) => (n === 1 ? '1 person' : `${n} people`), phone = () => innerWidth <= 760;
const byId = (id) => items.find((i) => i.id === id);
// ---------- state
const fresh = () => ({ side: location.hash === '#client' ? 'client' : 'staff', view: phone() ? 'day' : 'week', d: TODAY, by: 't', only: new Set(), room: '', open: null, draft: null, lift: null, hours: null, hour: null, undo: null, focus: null, cl: { what: 'classes', view: 'month', d: TODAY, t: '', k: '', pk: 'pr', slot: null } });
let S;
const say = (text) => { $('#live').textContent = ''; setTimeout(() => { $('#live').textContent = text; }, 30); };
const shown = () => items.filter((i) => (!S.only.size || S.only.has(i.t)) && (!S.room || i.r === S.room));
/** Why something can't be there, or nothing. */
function clash(i, among = items) {
  if (i.d < TODAY || (i.d === TODAY && i.s < NOW)) return 'That time is over';
  if (i.s + i.m > 1440) return 'It would go past midnight';
  const hit = among.find((o) => o.id !== i.id && !o.off && o.d === i.d && o.s < i.s + i.m && i.s < o.s + o.m && ((i.t && o.t === i.t) || o.r === i.r));
  if (!hit) return i.b > room(i.r).cap ? `Only ${room(i.r).cap} fit in the ${room(i.r).name}` : '';
  return i.t && hit.t === i.t ? `${teacher(i.t).first} has ${nameOf(hit)} then` : `${room(i.r).name} is taken by ${nameOf(hit)}`;
}
const hoursOn = (t, d) => X[`${t}|${d}`] ?? (H[t] ?? []).filter((h) => h.wd === wdOf(d));
const outside = (i) => i.t && isPrivate(i) && !hoursOn(i.t, i.d).some((h) => h.s <= i.s && h.s + h.m >= i.s + i.m);
const monday = (d) => d - wdOf(d);
function cols() {
  if (S.hours || S.view === 'week') { const first = phone() ? S.d : monday(S.d); return Array.from({ length: phone() ? 3 : 7 }, (_, n) => ({ d: first + n })); }
  if (phone() || S.by === 'one') return [{ d: S.d }];
  if (S.by === 'r') return R.filter((r) => !S.room || r.id === S.room).map((r) => ({ d: S.d, r: r.id, title: r.name }));
  const list = T.filter((t) => !S.only.size || S.only.has(t.id)).map((t) => ({ d: S.d, t: t.id, title: t.name }));
  return shown().some((i) => i.d === S.d && !i.t) ? [...list, { d: S.d, t: '', title: 'No teacher yet' }] : list;
}
const inCol = (i, c) => i.d === c.d && (c.t === undefined || i.t === c.t) && (c.r === undefined || i.r === c.r);
// ---------- drawing the staff side
function label() {
  if (S.view === 'day' && !S.hours) return fmt(S.d, phone() ? { weekday: 'short', month: 'short', day: 'numeric' } : { weekday: 'long', month: 'long', day: 'numeric' });
  if (S.view === 'month' && !S.hours) return fmt(S.d, { month: 'long', year: 'numeric' });
  if (S.view === 'list' && !S.hours) return `From ${fmt(S.d, { month: 'short', day: 'numeric' })}`;
  const c = cols(), a = c[0].d, b = c.at(-1).d, same = date(a).getUTCMonth() === date(b).getUTCMonth();
  return `${fmt(a, { month: 'short', day: 'numeric' })} to ${same ? date(b).getUTCDate() : fmt(b, { month: 'short', day: 'numeric' })}`;
}
const seg = (name, now, list, said) => `<div class="seg" role="group" aria-label="${said}">${list.map(([v, l]) => `<button data-do="${name}" data-v="${v}" data-f="${name}-${v}" aria-pressed="${now === v}">${l}</button>`).join('')}</div>`;
const nav = '<div class="nav"><button data-do="step" data-v="-1" data-f="back" aria-label="Earlier">‹</button><button class="now" data-do="today" data-f="now">Today</button><button data-do="step" data-v="1" data-f="on" aria-label="Later">›</button></div>';
function drawTools() {
  const open = $('#filters')?.classList.contains('open'); $('#tools').classList.toggle('tight', S.view === 'day' && !S.hours);
  if (S.hours) { $('#tools').innerHTML = `<h1>Free hours</h1>${nav}<h2>${label()}</h2><select data-set="hoursOf" data-f="hoursOf" aria-label="Whose hours">${T.map((t) => `<option value="${t.id}" ${t.id === S.hours ? 'selected' : ''}>${t.name}</option>`).join('')}</select><span class="quiet grow">${phone() ? '' : 'For private sessions. Drag to add, move or lengthen.'}</span><button class="main" data-do="hours" data-f="hours">Done</button>`; return; }
  const many = S.only.size + (S.room ? 1 : 0);
  $('#tools').innerHTML = `<h1>Calendar</h1>${nav}<h2>${label()}</h2>${seg('view', S.view, [['day', 'Day'], ['week', phone() ? '3 days' : 'Week'], ['month', 'Month'], ['list', 'List']], 'View')}<select class="vs" data-set="view" data-f="vs" aria-label="View">${opts([['day', 'Day'], ['week', '3 days'], ['month', 'Month'], ['list', 'List']], S.view)}</select>${S.view === 'day' && !phone() ? `<select data-set="by" data-f="by" aria-label="Columns"><option value="t" ${S.by === 't' ? 'selected' : ''}>By teacher</option><option value="r" ${S.by === 'r' ? 'selected' : ''}>By room</option><option value="one" ${S.by === 'one' ? 'selected' : ''}>Together</option></select>` : ''}<span class="grow"></span>
  <button id="fbtn" data-do="filter" data-f="filter" aria-expanded="${Boolean(open)}">Filter${many ? ` (${many})` : ''}</button><div id="filters" class="${open ? 'open' : ''}">${T.map((t) => `<button class="chip" style="--c:${t.c}" data-do="only" data-v="${t.id}" data-f="only-${t.id}" aria-pressed="${S.only.has(t.id)}"><i></i>${t.first}</button>`).join('')}<select data-set="room" data-f="room" aria-label="Room"><option value="">All rooms</option>${R.map((r) => `<option value="${r.id}" ${S.room === r.id ? 'selected' : ''}>${r.name}</option>`).join('')}</select></div>
  <button id="hours" data-do="hours" data-f="hours">Hours</button><button class="main" data-do="new" data-f="new">${phone() ? 'Plan' : 'Plan a class'}</button>`;
}
let PX = .8;
function pack(list) { // side by side where they overlap
  const out = new Map(); let group = [], end = -1;
  const close = () => { const lanes = []; for (const i of group) { let n = lanes.findIndex((e) => e <= i.s); if (n < 0) n = lanes.length; lanes[n] = i.s + i.m; out.set(i, n); } for (const i of group) out.set(i, [out.get(i), lanes.length]); group = []; };
  for (const i of [...list].sort((a, b) => a.s - b.s || b.m - a.m)) { if (i.s >= end) close(); group.push(i); end = Math.max(group.length > 1 ? end : 0, i.s + i.m); } close(); return out;
}
const fill = (i) => i.off ? 'Called off' : i.draft ? 'Draft' : isPrivate(i) ? K[i.k][0] : `${i.b}/${i.cap}`;
const marks = (i) => i.off || i.draft || isPrivate(i) ? '' : i.w ? ` <em>${i.w} waiting</em>` : i.b < i.cap && i.cap - i.b < 3 ? ` <em>${i.cap - i.b} left</em>` : '';
const said = (i) => `${K[i.k][0]}${i.client ? ` with ${i.client}` : ''}, ${long(i.d)}, ${span(i.s, i.m)}, ${teacher(i.t)?.name ?? 'no teacher yet'}, ${room(i.r).name}, ${i.off ? 'called off' : i.draft ? 'draft' : isPrivate(i) ? 'private' : `${i.b} of ${i.cap} booked${i.w ? `, ${i.w} waiting` : ''}`}`;
const look = (i) => ['ev', isPast(i) && 'past', i.draft && 'draft', i.off && 'off', isPrivate(i) && 'private', S.open === i.id && 'on', S.lift?.id === i.id && 'lifted', i.m < 80 && 'short'].filter(Boolean).join(' ');
function box(i, [lane, lanes], style = '') {
  const c = S.view === 'day' && S.by !== 'one' && !phone();
  return `<button class="${look(i)}" data-id="${i.id}" data-f="ev-${i.id}" tabindex="-1" aria-label="${esc(said(i))}" style="--c:${color(i)};top:${(i.s - FROM) * PX}px;height:${i.m * PX - 2}px;left:calc(${lane / lanes * 100}% + 2px);width:calc(${100 / lanes}% - 5px);${style}"><b>${clock(i.s, false)} ${esc(nameOf(i))}</b><span>${i.t ? (c && S.by === 't' ? room(i.r).name : teacher(i.t).first) : '<em class="bad">No teacher</em>'} · ${fill(i)}${marks(i)}</span>${isPast(i) || i.off ? '' : '<i class="grip"></i>'}</button>`;
}
function drawGrid() {
  const g = $('#grid'), keep = g.scrollTop, was = g.dataset.view, v = S.hours ? 'hours' : S.view; g.dataset.view = v;
  if (v === 'month') {
    const first = monday(S.d - date(S.d).getUTCDate() + 1), month = date(S.d).getUTCMonth();
    g.innerHTML = `<div class="heads" style="grid-template-columns:repeat(7,minmax(0,1fr))">${[0, 1, 2, 3, 4, 5, 6].map((n) => `<span>${fmt(n, { weekday: 'short' })}</span>`).join('')}</div><div class="month">${Array.from({ length: 42 }, (_, n) => first + n).filter((d, n) => n < 35 || date(first + 35).getUTCMonth() === month).map((d) => { const own = shown().filter((i) => i.d === d).sort((a, b) => a.s - b.s), most = phone() ? 12 : 4, part = own.length > most ? own.slice(0, most - 1) : own; return `<div class="mday ${date(d).getUTCMonth() === month ? '' : 'out'} ${d === TODAY ? 'today' : ''}" data-d="${d}"><button data-do="day" data-v="${d}" data-f="d-${d}" aria-label="${long(d)}, ${own.length} planned">${date(d).getUTCDate()}</button>${phone() ? '<br>' : ''}${part.map((i) => `<button class="${look(i)}" data-id="${i.id}" data-f="ev-${i.id}" tabindex="-1" aria-label="${esc(said(i))}" style="--c:${color(i)}">${clock(i.s, false)} ${esc(nameOf(i))}</button>`).join('')}${own.length > part.length ? `<small>and ${own.length - part.length} more</small>` : ''}</div>`; }).join('')}</div>`;
  } else if (v === 'list') {
    const days = Array.from({ length: 10 }, (_, n) => S.d + n);
    g.innerHTML = `<div class="agenda">${days.map((d) => { const own = shown().filter((i) => i.d === d).sort((a, b) => a.s - b.s); return own.length ? `<section><h3>${d === TODAY ? 'Today, ' : ''}${long(d)}</h3>${own.map((i) => `<button class="${look(i)}" data-id="${i.id}" data-f="ev-${i.id}" aria-label="${esc(said(i))}" style="--c:${color(i)}"><b>${clock(i.s)}</b><span style="white-space:normal;color:inherit"><b>${esc(nameOf(i))}</b><span>${teacher(i.t)?.name ?? '<em class="bad">No teacher</em>'} · ${room(i.r).name}</span></span><span>${fill(i)}${isPrivate(i) ? '' : ' booked'}${marks(i)}</span></button>`).join('')}</section>` : ''; }).join('')}</div>`;
  } else {
    const c = cols(), hours = (TO - FROM) / 60; PX = Math.max(phone() ? 54 : 46, Math.min(64, (g.clientHeight - 44) / hours)) / 60;
    const tpl = `grid-template-columns:${phone() ? 2.6 : 3.6}rem repeat(${c.length},minmax(${c.length > 3 ? '6rem' : 0},1fr))`;
    const shut = (t, d) => { let at = FROM, out = ''; for (const h of [...hoursOn(t, d).filter((x) => x.s < TO)].sort((a, b) => a.s - b.s)) { if (h.s > at) out += `<div class="shut" style="top:${(at - FROM) * PX}px;height:${(h.s - at) * PX}px"></div>`; at = h.s + h.m; } return at < TO ? `${out}<div class="shut" style="top:${(at - FROM) * PX}px;bottom:0"></div>` : out; };
    g.innerHTML = `<div class="heads" style="${tpl}"><span></span>${c.map((k) => k.title ? `<span style="--c:${teacher(k.t)?.c ?? 'transparent'}"><i class="dot" style="display:inline-block"></i> ${k.title}</span>` : `<button class="${k.d === TODAY ? 'today' : ''}" data-do="day" data-v="${k.d}" data-f="d-${k.d}" aria-label="${long(k.d)}">${fmt(k.d, { weekday: 'short' })} <small>${date(k.d).getUTCDate()}</small></button>`).join('')}</div>
    <div class="cols" style="${tpl};height:${(TO - FROM) * PX}px;--h:${60 * PX}px"><div class="hrs">${Array.from({ length: Math.ceil(hours) }, (_, n) => `<span style="top:${n * 60 * PX}px">${clock(FROM + n * 60)}</span>`).join('')}</div>${c.map((k, n) => {
      let inside = '';
      if (S.hours) {
        const own = shownAll().filter((i) => i.d === k.d && i.t === S.hours); const p = pack(own);
        inside = hoursOn(S.hours, k.d).map((h, x) => `<button class="ev hr ${S.hour?.d === k.d && S.hour.x === x ? 'on' : ''}" data-h="${k.d}|${x}" data-f="h-${k.d}-${x}" aria-label="Free ${long(k.d)}, ${span(h.s, h.m)}" style="top:${(h.s - FROM) * PX}px;height:${h.m * PX - 2}px;left:2px;right:3px"><b>Free</b>${span(h.s, h.m)}<i class="grip"></i></button>`).join('') + own.map((i) => box(i, p.get(i)).replace('class="ev', 'disabled class="ev under')).join('');
      } else {
        const own = shown().filter((i) => inCol(i, k)), p = pack(own), one = k.t || (S.only.size === 1 && [...S.only][0]);
        inside = (S.draft && isPrivate(S.draft) && one ? shut(one, k.d) : '') + own.map((i) => box(i, p.get(i))).join('');
      }
      return `<div class="col" data-n="${n}">${inside}${k.d === TODAY ? `<div class="nowline" style="top:${(NOW - FROM) * PX}px"></div>` : ''}</div>`;
    }).join('')}</div>`;
    if (S.draft && !S.lift) ghost(S.draft, clash(S.draft));
  }
  if (was === v || (was && v !== 'month' && v !== 'list')) g.scrollTop = keep; else g.scrollTop = phone() && (v === 'day' || v === 'week') ? 180 : 0;
  const evs = $$('.ev[data-id]', g); if (v !== 'list' && evs.length) (evs.find((e) => e.dataset.f === S.focus) ?? evs.find((e) => !e.classList.contains('past')) ?? evs[0]).tabIndex = 0;
}
const shownAll = () => items.filter((i) => !i.off);
const opts = (list, now) => list.map(([v, l]) => `<option value="${v}" ${String(v) === String(now) ? 'selected' : ''}>${esc(l)}</option>`).join('');
const when = (i) => `<label class="h">Day<input type="date" data-e="d" data-f="e-d" value="${iso(i.d)}"></label><label class="h">Time<input type="time" step="900" data-e="s" data-f="e-s" value="${hhmm(i.s)}"></label><label class="th">Minutes<input type="number" min="15" max="600" step="5" data-e="m" data-f="e-m" value="${i.m}"></label>`;
const whoWhere = (i) => `<label style="grid-column:span 4">Room<select data-e="r" data-f="e-r">${opts(R.map((r) => [r.id, r.name]), i.r)}</select></label><label>Teacher<select data-e="t" data-f="e-t">${opts([['', 'No one yet'], ...T.map((t) => [t.id, t.name])], i.t)}</select></label>`;
const top = (title, more = '') => `<div class="top"><h2 tabindex="-1" id="sideT">${esc(title)}</h2>${more}<button data-do="close" data-f="close" aria-label="Close">✕</button></div>`;
function drawSide() {
  const a = $('#side'), i = S.open && byId(S.open), n = S.draft; a.hidden = !(i || n || S.hour); if (a.hidden) return;
  if (S.hour) {
    const { d, x } = S.hour, h = hoursOn(S.hours, d)[x], only = Boolean(X[`${S.hours}|${d}`]); if (!h) { S.hour = null; a.hidden = true; return; }
    a.innerHTML = `${top(`${teacher(S.hours).first} is free`)}<p>${fmt(d, { weekday: 'long' })}, ${span(h.s, h.m)}</p>${seg('scope', only ? 'only' : 'every', [['every', `Every ${fmt(d, { weekday: 'long' })}`], ['only', `Only ${fmt(d, { month: 'short', day: 'numeric' })}`]], 'When it counts')}<div class="f"><label class="h">From<input type="time" step="900" data-e="hs" data-f="e-hs" value="${hhmm(h.s)}"></label><label class="h">Until<input type="time" step="900" data-e="he" data-f="e-he" value="${hhmm(h.s + h.m)}"></label></div><p class="quiet">Clients can book a private session in these hours. Booked ones stay.</p><button class="plain" data-do="noHour" data-f="noHour">Not free then</button>`; return;
  }
  if (n) {
    const no = clash(n), priv = isPrivate(n);
    a.innerHTML = `${top('Plan')}<div class="f"><label>What<select data-e="k" data-f="e-k">${opts(Object.entries(K).map(([k, v]) => [k, v[0]]), n.k)}</select></label>${priv ? `<label>Client<select data-e="client" data-f="e-client">${opts([4, 11, 15, 22, 31, 47].map((p) => [person(p), person(p)]), n.client)}</select></label>` : ''}${when(n)}${whoWhere(n)}${priv ? '' : `<label class="h">Places<input type="number" min="1" max="${room(n.r).cap}" data-e="cap" data-f="e-cap" value="${n.cap}"></label><label class="h">Repeats<select data-e="rep" data-f="e-rep">${opts([[0, 'Just once'], [1, 'Every week'], [2, 'Every second week']], n.rep)}</select></label>`}</div>${no ? `<p class="mark no">${esc(no)}.</p>` : outside(n) ? `<p class="mark few">Outside ${teacher(n.t).first}’s free hours. You can still book it.</p>` : ''}<div class="row"><button class="main" data-do="add" data-f="add" ${no ? 'disabled' : ''}>${priv ? 'Book' : 'Plan'} it</button>${priv ? '' : `<button data-do="addDraft" data-f="addDraft" ${no ? 'disabled' : ''}>Keep as draft</button>`}</div>`; return;
  }
  const past = isPast(i), priv = isPrivate(i), here = i.here ?? 0;
  a.innerHTML = `${top(nameOf(i), '<button data-do="prev" data-f="prev" aria-label="The one before">‹</button><button data-do="next" data-f="next" aria-label="The one after">›</button>')}<p>${long(i.d)}, ${span(i.s, i.m)}${i.series && !i.off ? '<br><span class="quiet">Repeats every week</span>' : ''}${priv ? `<br><span class="quiet">${K[i.k][0]}</span>` : ''}</p>
  ${i.off ? '<p class="mark no">Called off</p>' : ''}${priv || i.off ? '' : `<div class="row"><span class="meter ${i.b / i.cap >= .8 ? 'few' : ''}"><i style="width:${i.b / i.cap * 100}%"></i></span><span>${i.b} of ${i.cap} booked</span>${i.w ? `<span class="mark few">${i.w} waiting</span>` : ''}</div>`}
  ${past || i.off ? `<p>${teacher(i.t)?.name ?? ''} · ${room(i.r).name}</p>` : `<div class="f">${when(i)}${whoWhere(i)}</div>`}
  <div class="row">${i.draft ? '<button class="main" data-do="show" data-f="show">Show to clients</button>' : ''}${past || i.off ? '' : `<button data-do="move" data-f="move">Move</button>`}${priv ? '' : '<button data-do="copy" data-f="copy">Copy</button>'}${past || i.off ? '' : '<button class="plain" data-do="off" data-f="off">Call off</button>'}</div>
  ${i.off || i.draft || priv ? '' : `<h3>Who comes</h3><ul class="who">${Array.from({ length: i.b }, (_, n2) => `<li><span class="face" aria-hidden="true">${person(i.p + n2).split(' ').map((w) => w[0]).join('')}</span><span>${person(i.p + n2)}</span>${i.d === TODAY ? (n2 < here ? '<span class="mark here">✓ Here</span>' : `<button data-do="here" data-f="here-${n2}" aria-label="Check in ${person(i.p + n2)}">Check in</button>`) : ''}</li>`).join('')}</ul>${past ? '' : `<button data-do="book" data-f="book">${i.b < i.cap ? 'Book someone' : 'Add to the waiting list'}</button>`}`}`;
}
function draw(focus) {
  const now = focus ?? document.activeElement?.dataset?.f, at = $('#side').scrollTop, client = S.side === 'client';
  $('#staff').hidden = client; $('#staff').style.display = client ? 'none' : 'contents'; $('#client').hidden = !client;
  $('#asStaff').setAttribute('aria-pressed', !client); $('#asClient').setAttribute('aria-pressed', client);
  $('#menu').innerHTML = (client ? ['Schedule', 'Shop', 'My bookings'] : ['Home', 'Desk', 'Schedule', 'Clients', 'Money', 'Team', 'Marketing', 'Settings']).map((n) => `<span ${n === 'Schedule' ? 'aria-current="page"' : ''}>${n}</span>`).join(''); $('#me').textContent = client ? 'Hannah' : 'Ana';
  if (client) drawClient(); else { drawTools(); drawSide(); drawGrid(); drawMover(); }
  $('#side').scrollTop = at; if (now) $(`[data-f="${now}"]`)?.focus({ preventScroll: true });
}
// ---------- what was done, and back
let timer;
const snap = () => JSON.stringify([items, H, X, [...mine]]);
function did(text, before, mails = 0) {
  S.undo = before; const t = $('#toast'); clearInterval(timer); t.hidden = false; let left = 60;
  const line = () => { t.innerHTML = `<span>${esc(text)}${mails ? ` ${mails === 1 ? '1 email goes' : `${mails} emails go`} out in ${left} s.` : ''}</span><button id="undo">Undo</button>`; };
  line(); say(`${text}${mails ? ` ${mails} emails go out in a minute.` : ''}`);
  timer = setInterval(() => { left -= 1; if (left <= 0 || (!mails && left < 48)) { clearInterval(timer); t.hidden = true; S.undo = null; } else if (mails) { const s = $('span', t); s.textContent = s.textContent.replace(/in \d+ s/, `in ${left} s`); } }, 1000);
}
function back() { if (!S.undo) return; const [a, b, c, d] = JSON.parse(S.undo); items = a; H = b; X = c; mine = new Set(d); S.undo = null; clearInterval(timer); $('#toast').hidden = true; if (S.open && !byId(S.open)) S.open = null; S.hour = null; draw(); say('Put back. Nobody gets an email.'); }
function question(html, done) { const d = $('#ask'); d.innerHTML = `<form method="dialog">${html}</form>`; d.returnValue = ''; d.onclose = () => { const v = d.returnValue, all = $('input[name=all]:checked', d)?.value === 'all'; d.onclose = null; done(v === 'yes', all); }; d.showModal(); }
/** Takes something to another time, teacher or room. Asks first where that reaches people or other weeks. */
function change(next) {
  const i = byId(next.id), key = ['d', 's', 'm', 't', 'r'], same = key.every((k) => i[k] === next[k]); S.lift = null;
  if (same) return draw(`ev-${i.id}`);
  const no = clash({ ...i, ...next }); if (no) { draw(`ev-${i.id}`); did(`${no}. It stays where it was.`, snap()); $('#undo')?.remove(); S.undo = null; return; }
  const moved = (o) => ({ ...o, d: o.d + next.d - i.d, s: next.s, m: next.m, t: next.t, r: next.r });
  const later = i.series ? items.filter((o) => o.series === i.series && o.d >= i.d && !o.off && !o.own) : [];
  const rest = items.filter((o) => !later.includes(o)), bad = later.map((o) => [o, clash(moved(o), rest)]).find(([, w]) => w);
  const tell = (list) => list.reduce((n, o) => n + (o.draft ? 0 : o.b), 0), hears = next.d !== i.d || next.s !== i.s || next.m !== i.m || next.t !== i.t || next.r !== i.r;
  const go = (yes, all) => {
    if (!yes) return draw(`ev-${i.id}`);
    const before = snap(), list = all ? later : [i], mails = hears ? tell(list) : 0;
    for (const o of list) { Object.assign(o, moved(o)); if (!all && o.series) o.own = true; if (o.cap > room(o.r).cap) o.cap = room(o.r).cap; }
    if (!cols().some((c) => c.d === i.d) && S.view !== 'month' && S.view !== 'list') S.d = i.d;
    draw(`ev-${i.id}`); did(`${nameOf(i)}: ${next.t !== i.t || next.d + next.s !== i.d + i.s ? '' : ''}${short(i.d)}, ${clock(i.s)}${all ? `, and ${list.length - 1} more weeks` : ''}.`, before, mails);
  };
  if (!later.length && !i.b && !i.w) return go(true, false);
  const line = (o) => [`${short(o.d)}, ${span(o.s, o.m)}`, teacher(o.t)?.first ?? 'no teacher', room(o.r).name].join(' · ');
  question(`<h2 id="askT">Move ${esc(nameOf(i))}?</h2><div class="chg"><s>${line(i)}</s><b>${line({ ...i, ...next })}</b></div>${i.b && !i.draft ? `<p>${people(i.b)} booked${i.w ? `, ${i.w} waiting` : ''}. Who is booked keeps the place and gets an email.</p>` : ''}${outside({ ...i, ...next }) ? `<p>This is outside ${teacher(next.t).first}’s free hours.</p>` : ''}${later.length > 1 ? `<fieldset><legend class="vh">Which ones</legend><label><input type="radio" name="all" value="one" checked>Only this one</label><label><input type="radio" name="all" value="all" ${bad || i.d === TODAY ? 'disabled' : ''}>This one and the next ${later.length - 1} weeks${bad ? ` (not possible: ${esc(bad[1])} on ${short(moved(bad[0]).d)})` : i.d === TODAY ? ' (not from today on)' : tell(later) > i.b ? `, ${tell(later)} bookings` : ''}</label></fieldset>` : ''}<div class="row"><button class="main" value="yes">Move</button><button value="" autofocus>Leave it</button></div>`, go);
}
function callOff(i) { question(`<h2 id="askT">Call off ${esc(nameOf(i))}?</h2><p>${long(i.d)}, ${span(i.s, i.m)}</p><p>${i.b ? `${people(i.b)} booked. They get an email and their visit back.` : 'Nobody is booked.'}</p><div class="row"><button class="main" value="yes">Call off</button><button value="" autofocus>Leave it</button></div>`, (yes) => { if (!yes) return draw('off'); const before = snap(); i.off = true; draw('close'); did(`${nameOf(i)} is called off.`, before, i.b); }); }
// ---------- planning something new
function begin(at) {
  const k = S.draft?.k ?? 'flow', m = at.m ?? K[k][1], n = { id: 0, k, d: at.d, s: at.s, m, r: at.r ?? K[k][2], cap: 12, b: 0, w: 0, rep: S.draft?.rep ?? 0, client: isPrivate({ k }) ? person(4) : undefined };
  n.t = at.t ?? (S.only.size === 1 ? [...S.only][0] : undefined) ?? pickTeacher(n); if (!at.r) n.r = pickRoom(n); n.cap = isPrivate(n) ? 1 : room(n.r).cap;
  S.open = null; S.hour = null; S.draft = n; draw(phone() ? 'e-k' : 'e-k'); say(`New, ${long(n.d)}, ${span(n.s, n.m)}`);
}
const free = (n) => !clash(n), pickTeacher = (n) => K[n.k][3].find((t) => free({ ...n, t })) ?? K[n.k][3][0], pickRoom = (n) => [K[n.k][2], ...R.map((r) => r.id)].find((r) => free({ ...n, r })) ?? K[n.k][2];
function add(draft) {
  const n = S.draft, before = snap(), many = n.rep ? Math.ceil(9 / n.rep) : 1, series = n.rep ? `n${nextId}` : undefined; let left = 0, first;
  for (let w = 0; w < many; w += 1) { const o = { ...n, id: nextId++, d: n.d + w * 7 * (n.rep || 1), series, draft: draft || undefined, b: isPrivate(n) ? 1 : 0, p: nextId * 5 }; if (clash(o)) { left += 1; continue; } items.push(o); first ??= o; }
  S.draft = null; S.open = first.id; draw(`ev-${first.id}`); did(`${nameOf(first)} is ${draft ? 'kept as a draft' : isPrivate(first) ? 'booked' : 'planned'}${series ? `, ${many - left} weeks${left ? `. ${left} left out, because they clash` : ''}` : ''}.`, before, isPrivate(first) ? 1 : 0);
}
// ---------- hours
function hourList(d, only) { const t = S.hours, key = `${t}|${d}`; if (only ?? X[key]) return X[key] ??= hoursOn(t, d).map((h) => ({ ...h })); return null; }
function setHour(d, x, h) { // x: which, or -1 for a new one; h: nothing takes it out
  const before = snap(), own = hourList(d), list = hoursOn(S.hours, d), old = list[x], all = own ?? H[S.hours];
  if (!h) all.splice(all.indexOf(old), 1); else if (old) Object.assign(old, h, { wd: wdOf(h.d ?? d) }); else all.push({ ...h, wd: wdOf(d) });
  if (own && h?.d !== undefined && h.d !== d) { own.splice(own.indexOf(old), 1); (X[`${S.hours}|${h.d}`] ??= hoursOn(S.hours, h.d).map((o) => ({ ...o }))).push({ s: h.s, m: h.m, wd: wdOf(h.d) }); }
  const day = h?.d ?? d; if (h) delete h.d; const now = hoursOn(S.hours, day); S.hour = h ? { d: day, x: now.findIndex((o) => o.s === h.s && o.m === h.m) } : null;
  draw(h ? `h-${day}-${S.hour.x}` : 'hours'); did(`${teacher(S.hours).first}: ${own ? short(day) : `every ${fmt(day, { weekday: 'long' })}`}${h ? `, free ${span(h.s, h.m)}` : ', not free then'}.`, before);
}
// ---------- lifting: by mouse, finger and keyboard
function ghost(l, no) {
  $$('.ghost').forEach((e) => e.remove()); if (S.view === 'month' && !S.hours) { $$('.mday').forEach((e) => e.classList.toggle('over', Number(e.dataset.d) === l.d)); return; }
  const c = cols(), n = c.findIndex((k) => (S.hours ? k.d === l.d : inCol(l, k))), col = $(`.col[data-n="${n}"]`); if (!col) return;
  const e = document.createElement('div'); e.className = `ev ghost ${no ? 'no' : ''} ${S.hours ? 'hr' : ''}`; e.style.cssText = `${S.hours ? '' : `--c:${color(l)};`}top:${(l.s - FROM) * PX}px;min-height:${l.m * PX - 2}px!important;height:${no ? 'auto' : `${l.m * PX - 2}px`};left:2px;right:3px`;
  e.innerHTML = `<b>${span(l.s, l.m)}</b><span>${esc(no || (S.hours ? 'Free' : nameOf(l)))}</span>`; col.append(e);
}
const lifted = () => { const l = S.lift; ghost(l, S.hours ? '' : clash(l)); };
let P = null; const snapTo = (m) => Math.round(m / 15) * 15, held = (v, a, b) => Math.max(a, Math.min(b, v));
function place(x, y) { // which column and minute is under the pointer
  if (S.view === 'month' && !S.hours) { const e = document.elementsFromPoint(x, y).find((q) => q.classList.contains('mday')); return e && { d: Number(e.dataset.d) }; }
  const all = $$('.col'), n = all.findIndex((c, k) => x < c.getBoundingClientRect().right || k === all.length - 1); if (n < 0) return; const r = all[n].getBoundingClientRect(); return { n, col: cols()[n], min: FROM + (y - r.top) / PX };
}
function start(p) {
  P.on = true; const at = place(P.x, P.y); if (!at) return;
  if (P.ev?.dataset.h) { const [d, x] = P.ev.dataset.h.split('|').map(Number), h = hoursOn(S.hours, d)[x]; S.lift = { id: 'h', d, x, was: d, s: h.s, m: h.m }; }
  else if (P.ev) S.lift = { ...byId(Number(P.ev.dataset.id)) };
  else { const s = Math.floor(at.min / 15) * 15, k = S.draft?.k ?? 'flow'; S.lift = { id: 0, k, d: at.col.d, t: at.col.t ?? (S.only.size === 1 ? [...S.only][0] : ''), r: at.col.r ?? K[k][2], s, m: 15, b: 0 }; P.from = s; }
  P.grab = at.min - S.lift.s; P.ev?.classList.add('lifted'); if (p === 'touch') navigator.vibrate?.(12); drag(P.x, P.y);
}
function drag(x, y) {
  const at = place(x, y), l = S.lift; if (!at || !l) return;
  if (at.d !== undefined) l.d = at.d;
  else if (!P.ev) { const to = snapTo(at.min); l.s = Math.min(P.from, to); l.m = Math.max(15, Math.abs(to - P.from)); }
  else if (P.grip) l.m = held(snapTo(at.min) - l.s, 15, 600);
  else { l.s = held(snapTo(at.min - P.grab), FROM, TO - 15); l.d = at.col.d; if (at.col.t !== undefined) l.t = at.col.t; if (at.col.r !== undefined) l.r = at.col.r; }
  lifted(); const g = $('#grid'), r = g.getBoundingClientRect(); P.scroll = y > r.bottom - 36 ? 10 : y < r.top + 70 ? -10 : 0; P.at = [x, y];
}
setInterval(() => { if (P?.on && P.scroll) { const g = $('#grid'), was = g.scrollTop; g.scrollTop += P.scroll; if (g.scrollTop !== was) drag(...P.at); } }, 30);
let quiet = 0;
function drop() {
  const l = S.lift, p = P; P = null; S.lift = null; quiet = Date.now(); if (!l) return;
  if (l.id === 'h') return setHour(l.was, l.x, { d: l.d, s: l.s, m: l.m });
  if (S.hours) return setHour(l.d, -1, { s: l.s, m: l.m });
  if (l.id) return change(l);
  begin({ d: l.d, s: l.s, m: Math.max(15, l.m), t: p && cols()[0].t !== undefined ? l.t : undefined, r: cols()[0].r !== undefined ? l.r : undefined });
}
const stop = () => { if (P) clearTimeout(P.wait); const was = P?.on; P = null; if (was) { S.lift = null; quiet = Date.now(); draw(); } };
$('#grid').addEventListener('pointerdown', (e) => {
  if (e.button || S.lift || e.target.closest('.heads,.hrs,.agenda,[data-do]')) return; const ev = e.target.closest('.ev'), i = ev?.dataset.id && byId(Number(ev.dataset.id));
  if (!ev && !e.target.closest('.col')) return; if (i && (isPast(i) || i.off)) return; if (i && S.view === 'month' && phone()) return;
  P = { ev, grip: Boolean(e.target.closest('.grip')), x: e.clientX, y: e.clientY, touch: e.pointerType === 'touch', id: e.pointerId };
  if (P.touch) P.wait = setTimeout(() => { if (P) start('touch'); }, 350);
});
addEventListener('pointermove', (e) => { if (!P || e.pointerId !== P.id) return; const far = Math.hypot(e.clientX - P.x, e.clientY - P.y); if (P.on) drag(e.clientX, e.clientY); else if (P.touch) { if (far > 8) stop(); } else if (far > 4) { start(); drag(e.clientX, e.clientY); } });
addEventListener('pointerup', (e) => { if (!P || e.pointerId !== P.id) return; clearTimeout(P.wait); if (P.on) drop(); else P = null; });
addEventListener('pointercancel', stop);
$('#grid').addEventListener('touchmove', (e) => { if (P?.on) e.preventDefault(); }, { passive: false });
$('#grid').addEventListener('contextmenu', (e) => { if (P) e.preventDefault(); });
function lift(i) { S.lift = { ...i, keys: true }; S.draft = null; if (phone()) S.open = null; if (S.view === 'list') S.view = phone() ? 'day' : 'week'; if (!cols().some((c) => c.d === i.d)) S.d = i.d; draw(); lifted(); $('.ghost')?.scrollIntoView({ block: phone() ? 'center' : 'nearest' }); $('#mover [data-do=drop]')?.focus({ preventScroll: true }); say(`Lifted ${nameOf(i)}. Arrow keys move it, Shift with up or down makes it shorter or longer, Enter puts it down, Escape takes it back.`); }
function nudge(dx, dy, longer) {
  const l = S.lift, c = cols(), n = c.findIndex((k) => inCol(l, k));
  if (S.view === 'month') l.d += dx + dy * 7; else if (longer) l.m = held(l.m + dy * 15, 15, 600); else { l.s = held(l.s + dy * 15, FROM, TO - 15); if (dx) { const k = c[n + dx]; if (k) { l.d = k.d; if (k.t !== undefined) l.t = k.t; if (k.r !== undefined) l.r = k.r; } else if (c[0].t === undefined && c[0].r === undefined) { l.d += dx; S.d += dx * (S.view === 'week' && !phone() ? 7 : 1); } } }
  const keep = document.activeElement?.dataset?.f; draw(keep); lifted(); $('.ghost')?.scrollIntoView({ block: phone() ? 'center' : 'nearest' }); const no = clash(l); say(`${long(l.d)}, ${span(l.s, l.m)}, ${teacher(l.t)?.first ?? 'no teacher'}${no ? `. ${no}` : ''}`);
}
function drawMover() { const m = $('#mover'), l = S.lift; m.hidden = !l?.keys; if (!m.hidden) { const mo = S.view === 'month', no = clash(l); m.innerHTML = `<p><b>${esc(nameOf(l))}</b> ${short(l.d)}, ${span(l.s, l.m)}${no ? `<br>${esc(no)}` : ''}</p><button data-do="nudge" data-v="-1,0" data-f="n1" aria-label="${mo ? 'A day earlier' : 'To the left'}">←</button><button data-do="nudge" data-v="0,-1" data-f="n2" aria-label="${mo ? 'A week earlier' : '15 minutes earlier'}">↑</button><button data-do="nudge" data-v="0,1" data-f="n3" aria-label="${mo ? 'A week later' : '15 minutes later'}">↓</button><button data-do="nudge" data-v="1,0" data-f="n4" aria-label="${mo ? 'A day later' : 'To the right'}">→</button>${mo ? '' : '<button data-do="nudge" data-v="0,-1,1" data-f="n5">Shorter</button><button data-do="nudge" data-v="0,1,1" data-f="n6">Longer</button>'}<button data-do="drop" data-f="n7">Put it here</button><button data-do="unlift" data-f="n8">Leave it</button>`; } }
document.addEventListener('keydown', (e) => {
  const dx = { ArrowLeft: -1, ArrowRight: 1 }[e.key] ?? 0, dy = { ArrowUp: -1, ArrowDown: 1 }[e.key] ?? 0; if ($('#ask').open) return;
  if (S.lift?.keys) { if (dx || dy) { e.preventDefault(); nudge(dx, dy, e.shiftKey && dy); } else if (e.key === 'Escape') { const id = S.lift.id; S.lift = null; draw(`ev-${id}`); say('It stays where it was.'); } else if (e.key === 'Enter' && !e.target.closest('[data-do="nudge"],[data-do="unlift"]')) { e.preventDefault(); const l = S.lift; delete l.keys; change(l); } return; }
  if (e.key === 'Escape') { if (P?.on) return stop(); if ($('#filters')?.classList.contains('open')) { $('#filters').classList.remove('open'); $('#fbtn').focus(); return; } if (S.open || S.draft || S.hour) { const f = S.open ? `ev-${S.open}` : 'new'; S.open = S.draft = S.hour = null; draw(f); } return; }
  const ev = e.target.closest?.('#grid .ev[data-id]'); if (!ev) return; const i = byId(Number(ev.dataset.id));
  if (e.key === ' ' && !isPast(i) && !i.off) { e.preventDefault(); lift(i); return; }
  if (dx || dy) { e.preventDefault(); const r = ev.getBoundingClientRect(), to = $$('#grid .ev[data-id]').filter((o) => o !== ev).map((o) => { const q = o.getBoundingClientRect(), x = q.left - r.left, y = q.top - r.top; return [o, dx ? x * dx > 4 : y * dy > 4 && Math.abs(x) < r.width, dx ? Math.abs(x) * 3 + Math.abs(y) : Math.abs(y) * 3 + Math.abs(x)]; }).filter((o) => o[1]).sort((a, b) => a[2] - b[2])[0]; if (to) { ev.tabIndex = -1; to[0].tabIndex = 0; S.focus = to[0].dataset.f; to[0].focus(); } }
});
// ---------- presses
const DO = {
  step: (v) => { if (S.view === 'month' && !S.hours) { const d = date(S.d); S.d = Math.round((Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + Number(v), 1) - MON) / 864e5); } else S.d += v * (S.hours || S.view === 'week' ? (phone() ? 3 : 7) : S.view === 'day' ? 1 : 7); draw(); say(label()); },
  today: () => { S.d = TODAY; draw(); }, view: (v) => { S.view = v; draw(); }, day: (v) => { S.d = Number(v); S.view = 'day'; draw(); },
  filter: () => { const on = $('#filters').classList.toggle('open'); $('#fbtn').setAttribute('aria-expanded', on); }, only: (v) => { if (!S.only.delete(v)) S.only.add(v); draw(); },
  hours: () => { S.hours = S.hours ? null : (S.only.size === 1 ? [...S.only][0] : 'jo'); S.open = S.draft = S.hour = null; draw(); },
  new: () => { let s = S.d > TODAY ? 540 : 660; while (s < 1200 && clash({ id: 0, k: 'flow', d: Math.max(S.d, TODAY), s, m: 60, t: '', r: 'main', b: 0 })) s += 15; begin({ d: Math.max(S.d, TODAY), s }); },
  close: () => { const f = S.open ? `ev-${S.open}` : 'new'; S.open = S.draft = S.hour = null; draw(f); }, add: () => add(false), addDraft: () => add(true),
  prev: () => go(-1), next: () => go(1), move: () => lift(byId(S.open)), off: () => callOff(byId(S.open)),
  copy: () => { const i = byId(S.open), n = { ...i, id: 0, b: 0, w: 0, rep: 0, d: Math.max(i.d, TODAY), series: undefined, own: undefined, here: undefined, off: undefined, draft: undefined }; while (clash(n) && n.d < i.d + 60) { n.s += 15; if (n.s > 1200) { n.s = 540; n.d += 1; } } S.open = null; S.draft = n; if (!cols().some((c) => c.d === n.d)) S.d = n.d; draw('e-d'); },
  show: () => { const b = snap(); delete byId(S.open).draft; draw('move'); did('Clients can see it now.', b); }, here: () => { const i = byId(S.open); i.here = (i.here ?? 0) + 1; draw(`here-${i.here}`); },
  book: () => { const b = snap(), i = byId(S.open); if (i.b < i.cap) i.b += 1; else i.w += 1; draw('book'); did(i.w ? 'On the waiting list.' : `${person(i.p + i.b - 1)} is booked.`, b, 1); },
  nudge: (v) => nudge(...v.split(',').map(Number)), drop: () => { const l = S.lift; delete l.keys; change(l); }, unlift: () => { const id = S.lift.id; S.lift = null; draw(`ev-${id}`); },
  scope: (v) => { const key = `${S.hours}|${S.hour.d}`, b = snap(); if (v === 'only') hourList(S.hour.d, true); else if (X[key]) { const own = X[key]; delete X[key]; H[S.hours] = [...H[S.hours].filter((h) => h.wd !== wdOf(S.hour.d)), ...own]; } draw(); did(v === 'only' ? `Only ${short(S.hour.d)} is changed.` : `It counts every ${fmt(S.hour.d, { weekday: 'long' })}.`, b); },
  noHour: () => setHour(S.hour.d, S.hour.x, null),
  cw: (v) => { S.cl.what = v; S.cl.slot = null; draw(); }, cv: (v) => { S.cl.view = v; draw(); }, cd: (v) => { S.cl.d = Number(v); S.cl.slot = null; draw(); }, cstep: (v) => { S.cl.d = Math.max(TODAY, S.cl.view === 'week' ? monday(S.cl.d) + 7 * v : (() => { const d = date(S.cl.d); return Math.round((Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + Number(v), 1) - MON) / 864e5); })()); draw(); },
  cslot: (v) => { const [d, s, t] = v.split('|'); S.cl.slot = { d: Number(d), s: Number(s), t }; draw(); if (S.cl.view === 'week') DO.cyes(); },
  cyes: () => { const { d, s, t } = S.cl.slot, k = S.cl.pk; sure(`${K[k][0]} with ${teacher(t).first}`, d, s, K[k][1], () => { items.push({ id: nextId, d, s, m: K[k][1], k, t, r: K[k][2], cap: 1, b: 1, w: 0, client: 'Hannah Cole' }); mine.add(nextId++); S.cl.slot = null; }); },
  cbook: (v) => { const i = byId(Number(v)); sure(`${K[i.k][0]} with ${teacher(i.t)?.first ?? 'a teacher to be named'}`, i.d, i.s, i.m, () => { if (i.b < i.cap) i.b += 1; else i.w += 1; mine.add(i.id); }, i.b >= i.cap); },
};
const sure = (what, d, s, m, yes, waits) => question(`<h2 id="askT">${waits ? 'Join the waiting list?' : 'Book this?'}</h2><div class="chg"><b>${esc(what)}</b><span>${long(d)}, ${span(s, m)}</span></div><p class="quiet">${waits ? 'You get a place when one is free.' : 'Free to cancel until 12 hours before.'}</p><div class="row"><button class="main" value="yes" autofocus>${waits ? 'Join' : 'Book'}</button><button value="">Not now</button></div>`, (ok) => { if (ok) { const b = snap(); yes(); draw(); did(waits ? 'You are on the waiting list.' : 'You are booked.', b, 1); } else draw(); });
function go(n) { const list = shown().filter((i) => S.view !== 'day' || i.d === S.d || true).sort((a, b) => a.d - b.d || a.s - b.s || a.id - b.id), at = list.findIndex((i) => i.id === S.open) + n; if (!list[at]) return; S.open = list[at].id; if (S.view !== 'month' && S.view !== 'list' && !cols().some((c) => c.d === list[at].d)) S.d = list[at].d; draw(); $(`[data-f="ev-${S.open}"]`)?.scrollIntoView({ block: 'nearest' }); }
document.addEventListener('click', (e) => {
  if (Date.now() - quiet < 80) return; const b = e.target.closest('[data-do]'); if (b) { DO[b.dataset.do](b.dataset.v); return; } if (e.target.id === 'undo') return back();
  const h = e.target.closest('[data-h]'); if (h) { const [d, x] = h.dataset.h.split('|').map(Number); S.hour = { d, x }; draw(h.dataset.f); return; }
  const ev = e.target.closest('#grid .ev[data-id]'); if (ev && S.lift) return; if (ev) { S.open = Number(ev.dataset.id); S.draft = null; S.focus = ev.dataset.f; draw(ev.dataset.f); ev.scrollIntoView({ block: 'nearest' }); return; }
  if (!e.target.closest('#filters,#fbtn')) $('#filters')?.classList.remove('open'); if (S.lift) return;
  const col = e.target.closest('.col'), md = e.target.closest('.mday'); if (md && phone()) return DO.day(md.dataset.d); if (md) return begin({ d: Number(md.dataset.d), s: 540 });
  if (col) { const at = place(e.clientX, e.clientY), s = Math.floor(at.min / 30) * 30; if (S.hours) setHour(at.col.d, -1, { s, m: 120 }); else begin({ d: at.col.d, s, t: at.col.t || undefined, r: at.col.r }); }
});
document.addEventListener('change', (e) => {
  const q = e.target.closest('[data-set]'), f = e.target.closest('[data-e]'), c = e.target.closest('[data-c]'); if (c) { S.cl[c.dataset.c] = c.value; S.cl.slot = null; return draw(); }
  if (q) { if (q.dataset.set === 'hoursOf') { S.hours = q.value; S.hour = null; } else S[q.dataset.set] = q.value; return draw(); } if (!f) return; const k = f.dataset.e, v = f.value; if (v === '' && k !== 't') return draw();
  if (k === 'hs' || k === 'he') { const h = hoursOn(S.hours, S.hour.d)[S.hour.x], a = k === 'hs' ? mins(v) : h.s, b = k === 'he' ? mins(v) : h.s + h.m; if (b > a) setHour(S.hour.d, S.hour.x, { s: a, m: b - a }); else draw(); return; }
  const val = k === 'd' ? Math.round((Date.parse(v) - MON) / 864e5) : k === 's' ? mins(v) : ['m', 'cap', 'rep'].includes(k) ? Number(v) : v;
  if (S.draft) { const n = S.draft; n[k] = val; if (k === 'k') { n.m = K[val][1]; n.client = isPrivate(n) ? person(4) : undefined; n.t = pickTeacher(n); n.r = pickRoom(n); n.cap = isPrivate(n) ? 1 : room(n.r).cap; if (isPrivate(n)) n.rep = 0; } if (k === 'r') n.cap = Math.min(n.cap, room(n.r).cap); if (k === 'd' && !cols().some((x) => x.d === n.d)) S.d = n.d; draw(); return; }
  if (S.open) change({ ...byId(S.open), [k]: val });
});
// ---------- the client's page
function slots(d) { const k = S.cl.pk, m = K[k][1], out = []; for (const t of K[k][3]) { if (S.cl.t && S.cl.t !== t) continue; for (const h of hoursOn(t, d)) for (let s = h.s; s + m <= h.s + h.m; s += 30) { const o = { id: 0, k, d, s, m, t, r: K[k][2], b: 1 }; if ((d > TODAY || s > NOW + 120) && !clash(o) && !out.some((x) => x.s === s)) out.push({ d, s, t }); } } return out.sort((a, b) => a.s - b.s); }
const classes = (d) => items.filter((i) => i.d === d && !i.client && !i.draft && !i.off && !isPast(i) && (!S.cl.k || i.k === S.cl.k) && (!S.cl.t || i.t === S.cl.t)).sort((a, b) => a.s - b.s);
function drawClient() {
  const c = S.cl, priv = c.what === 'private', has = (d) => d >= TODAY && (priv ? slots(d) : classes(d)).length > 0, first = Math.round((Date.UTC(date(c.d).getUTCFullYear(), date(c.d).getUTCMonth(), 1) - MON) / 864e5), len = new Date(Date.UTC(date(c.d).getUTCFullYear(), date(c.d).getUTCMonth() + 1, 0)).getUTCDate();
  if (phone()) c.view = 'month'; const own = (d) => items.filter((i) => mine.has(i.id) && i.d === d), left = (i) => i.b >= i.cap ? 'Full' : i.cap - i.b < 3 ? `${i.cap - i.b} left` : `${i.cap - i.b} places`;
  const steps = `<div class="nav"><button data-do="cstep" data-v="-1" data-f="cb" aria-label="Earlier">‹</button><button data-do="cstep" data-v="1" data-f="cn" aria-label="Later">›</button></div>`;
  const filters = `<div class="row">${priv ? `<select data-c="pk" data-f="pk" aria-label="What">${opts([['pr', 'Private reformer, 50 minutes'], ['py', 'Private yoga, 60 minutes']], c.pk)}</select>` : `<select data-c="k" data-f="ck" aria-label="Class">${opts([['', 'All classes'], ...Object.entries(K).filter(([, v]) => !v[4]).map(([k, v]) => [k, v[0]])], c.k)}</select>`}<select data-c="t" data-f="ct" aria-label="Teacher">${opts([['', 'Any teacher'], ...T.filter((t) => !priv || K[c.pk][3].includes(t.id)).map((t) => [t.id, t.name])], c.t)}</select><span class="grow"></span><span class="wkbtn">${seg('cv', c.view, [['month', 'Month'], ['week', 'Week']], 'View')}</span></div>`;
  const row = (i) => `<div class="cls"><time>${clock(i.s)}</time><div><b>${K[i.k][0]}</b><br><span class="quiet">${teacher(i.t)?.first ?? 'Teacher to be named'} · ${i.m} min · ${i.b >= i.cap || i.cap - i.b > 2 ? left(i) : `<span class="mark few">${left(i)}</span>`}</span></div>${mine.has(i.id) ? '<span class="mark here">✓ Yours</span>' : `<button class="${i.b < i.cap ? 'main' : ''}" data-do="cbook" data-v="${i.id}" data-f="b-${i.id}" aria-label="${i.b < i.cap ? 'Book' : 'Waiting list for'} ${K[i.k][0]}, ${clock(i.s)}">${i.b < i.cap ? 'Book' : 'Wait'}</button>`}</div>`;
  let body;
  if (c.view === 'week') body = `<div class="row"><h2>${fmt(monday(c.d), { month: 'short', day: 'numeric' })} to ${fmt(monday(c.d) + 6, { month: 'short', day: 'numeric' })}</h2>${steps}</div><div class="wk">${[0, 1, 2, 3, 4, 5, 6].map((n) => monday(c.d) + n).map((d) => `<div><h3>${fmt(d, { weekday: 'short', day: 'numeric' })}</h3>${d < TODAY ? '' : priv ? slots(d).map((s) => `<button data-do="cslot" data-v="${d}|${s.s}|${s.t}">${clock(s.s)}<span>${teacher(s.t).first}</span></button>`).join('') : classes(d).map((i) => `<button data-do="cbook" data-v="${i.id}" ${mine.has(i.id) ? 'disabled' : ''}>${clock(i.s)}<br>${K[i.k][0]}<span>${teacher(i.t)?.first ?? ''} · ${mine.has(i.id) ? '✓ Yours' : left(i)}</span></button>`).join('')}</div>`).join('')}</div>`;
  else { const list = priv ? slots(c.d) : classes(c.d), pick = c.slot;
    body = `<div class="pick"><div class="card"><div class="row"><h2 class="grow">${fmt(c.d, { month: 'long', year: 'numeric' })}</h2>${steps}</div><div class="mini">${[0, 1, 2, 3, 4, 5, 6].map((n) => `<small>${fmt(n, { weekday: 'narrow' })}</small>`).join('')}${'<span></span>'.repeat(wdOf(first))}${Array.from({ length: len }, (_, n) => first + n).map((d) => `<button class="${own(d).length ? 'mine' : ''}" data-do="cd" data-v="${d}" data-f="cd-${d}" aria-pressed="${d === c.d}" aria-label="${long(d)}${own(d).length ? ', you have a booking' : ''}" ${has(d) || d === c.d ? '' : 'disabled'}>${date(d).getUTCDate()}</button>`).join('')}</div></div>
    <div class="card"><h2>${c.d === TODAY ? 'Today, ' : ''}${long(c.d)}</h2>${own(c.d).filter((i) => i.client).map((i) => `<p style="margin-top:.5rem"><span class="mark here">✓ Yours</span> ${K[i.k][0]}, ${clock(i.s)}</p>`).join('')}<div style="margin-top:.75rem" class="${priv ? 'slots' : ''}">${list.length ? priv ? list.map((s) => `<button data-do="cslot" data-v="${s.d}|${s.s}|${s.t}" data-f="cs-${s.s}" aria-pressed="${pick?.s === s.s}">${clock(s.s)}</button>`).join('') : list.map(row).join('') : '<p>Nothing on this day.</p>'}</div>${pick ? `<div class="row" style="margin-top:1rem"><span class="grow">${clock(pick.s)} with ${teacher(pick.t).first}</span><button class="main" data-do="cyes" data-f="cyes">Go on</button></div>` : ''}</div></div>`; }
  $('#client').innerHTML = `<div class="hero"><div><h2 style="font-size:1.7rem">Find a time</h2>${seg('cw', c.what, [['classes', 'Classes'], ['private', 'Private session']], 'What')}</div></div><div class="body">${filters}${body}</div>`;
}
const side = (v) => { S.side = v; S.lift = null; try { history.replaceState(null, '', `#${v}`); } catch {} draw(); };
$('#asStaff').onclick = () => side('staff'); $('#asClient').onclick = () => side('client'); addEventListener('hashchange', () => { if (location.hash === '#client' || location.hash === '#staff') side(location.hash.slice(1)); });
$('#again').onclick = () => { const v = S.side; makeUp(); clearInterval(timer); $('#toast').hidden = true; S = fresh(); S.side = v; draw(); };
let wide = innerWidth; addEventListener('resize', () => { if (innerWidth !== wide) { if (phone() !== wide <= 760 && phone() && S.view === 'week') S.view = 'day'; wide = innerWidth; draw(); } });
makeUp(); S = fresh(); draw();
}
