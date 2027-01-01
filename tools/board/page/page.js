import {
  checkWords,
  daySignature,
  dayTimeLabel,
  groupByMinute,
  last24,
  sinceLabel,
  stripV01,
} from './day.js';

const STATE_WORDS = {
  done: 'done',
  review: 'in review',
  building: 'being built',
  waiting: 'waits for something',
  decision: 'needs a decision',
  todo: 'not started',
  dropped: 'not planned',
};

const OPEN_KEY = 'openmind.board.openEpics';
const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

let current = { board: null, failed: null };
let lastKey = null;
let openEpics = loadOpen();
let othersOpen = false;
let timelineMeta = null;
let timelineNodes = null;
let howOpen = false;
let finishedMoreOpen = false;
let newIssuesOpen = false;
let lastDayKey = null;

const tooltip = document.getElementById('tooltip');

function loadOpen() {
  try {
    const raw = localStorage.getItem(OPEN_KEY);
    if (!raw) {
      return {};
    }
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return {};
    }
    const result = {};
    for (const [key, value] of Object.entries(parsed)) {
      if (value === true) {
        result[key] = true;
      }
    }
    return result;
  } catch (error) {
    return {};
  }
}

function saveOpen() {
  try {
    localStorage.setItem(OPEN_KEY, JSON.stringify(openEpics));
  } catch (error) {
    // Storage can be full or refused; the board still works without it.
  }
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) {
    node.className = className;
  }
  if (text !== undefined && text !== null) {
    node.textContent = String(text);
  }
  return node;
}

function externalLink(url, text, className, key) {
  let node;
  if (typeof url === 'string' && url.startsWith('https://github.com/')) {
    node = el('a', className, text);
    node.href = url;
    node.target = '_blank';
    node.rel = 'noreferrer';
  } else {
    node = el('span', className, text);
  }
  if (key) {
    node.dataset.key = key;
  }
  return node;
}

function ageText(readMs, nowMs) {
  const seconds = Math.max(0, Math.floor((nowMs - readMs) / 1000));
  if (seconds < 60) {
    return `${seconds} s ago`;
  }
  if (seconds < 3600) {
    return `${Math.floor(seconds / 60)} min ago`;
  }
  if (seconds < 86400) {
    return `${Math.floor(seconds / 3600)} h ago`;
  }
  return `${Math.floor(seconds / 86400)} d ago`;
}

function updateLive() {
  const dot = document.getElementById('live-dot');
  const text = document.getElementById('live-text');
  const board = current.board;
  const failed = current.failed;
  dot.className = 'dot';
  if (board === null) {
    dot.classList.add(failed ? 'bad' : 'wait');
    text.textContent = failed ? failed : 'Reading from GitHub…';
    return;
  }
  const readMs = Date.parse(board.readAt);
  const age = Number.isFinite(readMs) ? ageText(readMs, Date.now()) : 'just now';
  if (failed) {
    dot.classList.add('bad');
    text.textContent = `Last try failed, showing what was read ${age}: ${failed}`;
  } else {
    dot.classList.add('ok');
    text.textContent = `read ${age}`;
  }
}

function boardKey(board) {
  return JSON.stringify(board, (key, value) => (key === 'readAt' ? undefined : value));
}

async function load() {
  try {
    const response = await fetch('/api/board', { cache: 'no-store' });
    if (!response.ok) {
      throw new Error(`The board answered ${response.status}.`);
    }
    const data = await response.json();
    current = { board: data.board || null, failed: data.failed || null };
  } catch (error) {
    const message = error && error.message ? error.message : 'Could not reach the board.';
    current = { board: current.board, failed: message };
  }
  updateLive();
  updateBoard();
}

function updateBoard() {
  const sections = document.getElementById('sections');
  const board = current.board;
  if (board === null) {
    if (lastKey !== null) {
      sections.replaceChildren();
      lastKey = null;
      timelineMeta = null;
      timelineNodes = null;
      lastDayKey = null;
    }
    return;
  }
  const key = boardKey(board);
  if (key !== lastKey) {
    lastKey = key;
    renderSections(board);
    return;
  }
  const nowMs = Date.now();
  updateNow(nowMs);
  updateDay(nowMs);
}

function updateDay(nowMs) {
  const board = current.board;
  if (!board) {
    return;
  }
  const signature = daySignature(board, nowMs);
  if (signature === lastDayKey) {
    return;
  }
  const sections = document.getElementById('sections');
  const oldPanel = sections.querySelector('.day-panel');
  if (!oldPanel) {
    lastDayKey = signature;
    return;
  }
  const oldMore = oldPanel.querySelector('details.more');
  if (oldMore) {
    finishedMoreOpen = oldMore.open;
  }
  const oldNew = oldPanel.querySelector('details.new-issues');
  if (oldNew) {
    newIssuesOpen = oldNew.open;
  }
  const focusKey = focusKeyOf(document.activeElement);
  const scrollX = window.scrollX;
  const scrollY = window.scrollY;
  const panel = dayPanel(board, nowMs);
  oldPanel.replaceWith(panel);
  window.scrollTo(scrollX, scrollY);
  restoreFocus(sections, focusKey);
  lastDayKey = signature;
}

function updateNow(nowMs) {
  const board = current.board;
  if (!board || !timelineMeta || !timelineNodes) {
    return;
  }
  const meta = timelineMetaFor(board, nowMs);
  if (!sameRange(meta, timelineMeta)) {
    rebuildTimeline(nowMs);
    return;
  }
  timelineMeta = meta;
  positionDynamics(meta, board);
  layoutTimeline();
}

function sameRange(a, b) {
  return (
    a.startMs === b.startMs &&
    a.endMs === b.endMs &&
    a.days.length === b.days.length &&
    a.days.every((day, at) => dayLabel(day) === dayLabel(b.days[at]))
  );
}

function focusKeyOf(node) {
  if (!node || node === document.body) {
    return null;
  }
  if (node.id) {
    return node.id;
  }
  if (node.dataset && node.dataset.key) {
    return node.dataset.key;
  }
  return null;
}

function restoreFocus(root, key) {
  if (!key) {
    return;
  }
  const target = root.querySelector(`[data-key="${key}"]`);
  if (target && typeof target.focus === 'function') {
    target.focus({ preventScroll: true });
  }
}

function renderSections(board) {
  const sections = document.getElementById('sections');
  const oldHow = sections.querySelector('details.how');
  if (oldHow) {
    howOpen = oldHow.open;
  }
  const oldMore = sections.querySelector('details.more');
  if (oldMore) {
    finishedMoreOpen = oldMore.open;
  }
  const oldNew = sections.querySelector('details.new-issues');
  if (oldNew) {
    newIssuesOpen = oldNew.open;
  }
  const focusKey = focusKeyOf(document.activeElement);
  const oldTimeline = sections.querySelector('.timeline-scroll');
  // At first the newest days, at the right end.
  const scrollLeft = oldTimeline ? oldTimeline.scrollLeft : Number.MAX_SAFE_INTEGER;
  const scrollX = window.scrollX;
  const scrollY = window.scrollY;
  tooltip.hidden = true;
  const nowMs = Date.now();
  const fragment = document.createDocumentFragment();
  fragment.appendChild(progressPanel(board));
  fragment.appendChild(dayPanel(board, nowMs));
  if (board.problems && board.problems.length > 0) {
    fragment.appendChild(problemsPanel(board));
  }
  fragment.appendChild(timelinePanel(board, nowMs));
  fragment.appendChild(checksPanel(board));
  fragment.appendChild(allPanel(board));
  fragment.appendChild(footerPanel(board));
  sections.replaceChildren(fragment);
  lastDayKey = daySignature(board, nowMs);
  layoutTimeline();
  const newTimeline = sections.querySelector('.timeline-scroll');
  if (newTimeline) {
    newTimeline.scrollLeft = scrollLeft;
  }
  window.scrollTo(scrollX, scrollY);
  restoreFocus(sections, focusKey);
}

function rebuildTimeline(nowMs) {
  const board = current.board;
  if (!board) {
    return;
  }
  const sections = document.getElementById('sections');
  const oldPanel = sections.querySelector('.timeline-panel');
  if (!oldPanel) {
    renderSections(board);
    return;
  }
  const focusKey = focusKeyOf(document.activeElement);
  const oldTimeline = sections.querySelector('.timeline-scroll');
  const scrollLeft = oldTimeline ? oldTimeline.scrollLeft : 0;
  const scrollX = window.scrollX;
  const scrollY = window.scrollY;
  const panel = timelinePanel(board, nowMs);
  oldPanel.replaceWith(panel);
  layoutTimeline();
  const newTimeline = sections.querySelector('.timeline-scroll');
  if (newTimeline) {
    newTimeline.scrollLeft = scrollLeft;
  }
  window.scrollTo(scrollX, scrollY);
  restoreFocus(sections, focusKey);
}

function progressPanel(board) {
  const panel = el('section', 'panel');
  const summary = el('div', 'summary');
  summary.appendChild(el('div', 'percent', `${board.percent}%`));
  const counts = el('div', 'counts');
  counts.appendChild(el('div', null, `built ${board.built} of ${board.total}`));
  counts.appendChild(el('div', null, `proven ${board.proven} of ${board.total}`));
  summary.appendChild(counts);
  panel.appendChild(summary);
  panel.appendChild(progressNote(board));
  panel.appendChild(checksBar(board));
  const legend = el('div', 'legend');
  legend.appendChild(legendItem('swatch-built', 'built: it passes its tests'));
  legend.appendChild(legendItem('swatch-proven', 'proven: seen to work for real'));
  legend.appendChild(legendItem('swatch-active', 'being worked on now'));
  panel.appendChild(legend);
  panel.appendChild(howDetails(board));
  return panel;
}

function progressNote(board) {
  const first = 'It moves only when a whole check is done.';
  const next = board.pointsNext || 0;
  if (next === 0) {
    return el('p', 'dim move-note', first);
  }
  const perCheck = board.total > 0 ? Math.floor(100 / (2 * board.total)) : 0;
  const more =
    next === 1
      ? `1 check that is not built yet is being worked on now. It adds at least ${perCheck}%.`
      : `${next} checks that are not built yet are being worked on now. Each adds at least ${perCheck}%.`;
  return el('p', 'dim move-note', `${first} ${more}`);
}

function howDetails(board) {
  const details = el('details', 'how');
  details.open = howOpen;
  details.addEventListener('toggle', () => {
    howOpen = details.open;
  });
  const summary = el('summary', null, 'How it is counted');
  summary.dataset.key = 'how-toggle';
  details.appendChild(summary);
  details.appendChild(
    el(
      'p',
      'dim',
      `The finish line in the plan has ${board.total} checks. Each gives half a point when its software is built and half when it has worked for real, with real accounts.`,
    ),
  );
  return details;
}

function activeCheckNumbers(board) {
  const numbers = new Set();
  for (const piece of board.active || []) {
    for (const number of piece.checks || []) {
      numbers.add(number);
    }
  }
  return numbers;
}

function checksBar(board) {
  const active = activeCheckNumbers(board);
  const bar = el('div', 'checks-bar');
  for (const check of board.checks) {
    const segment = el('div', 'check-seg');
    const halves = el('div', 'check-halves');
    halves.appendChild(el('div', check.built ? 'half half-built on' : 'half half-built'));
    halves.appendChild(el('div', check.proven ? 'half half-proven on' : 'half half-proven'));
    segment.appendChild(halves);
    segment.appendChild(el('div', 'check-num', String(check.n)));
    if (active.has(check.n) && !check.proven) {
      segment.appendChild(el('div', 'check-active'));
    }
    bar.appendChild(segment);
  }
  return bar;
}

function legendItem(swatchClass, text) {
  const item = el('span', 'legend-item');
  item.appendChild(el('span', `swatch ${swatchClass}`));
  item.appendChild(el('span', null, text));
  return item;
}

function allPanel(board) {
  const panel = el('section', 'panel');
  panel.appendChild(el('h2', null, 'In all'));
  const row = el('div', 'tile-row');
  row.appendChild(tile('v0.1 issues closed', `${board.pieces.done} of ${board.pieces.total}`));
  row.appendChild(tile('Pull requests merged', String(board.merged)));
  const median =
    board.medianHours === null ? 'no merges yet' : `median ${board.medianHours.toFixed(1)} h`;
  row.appendChild(tile('From opening to merge', median));
  panel.appendChild(row);
  return panel;
}

function dayTile(value, label) {
  const node = el('div', 'day-tile');
  node.appendChild(el('div', 'day-tile-value', value));
  node.appendChild(el('div', 'day-tile-label', label));
  return node;
}

function dayPanel(board, nowMs) {
  const panel = el('section', 'panel day-panel');
  panel.appendChild(el('h2', null, 'Last 24 hours'));
  const active = board.active || [];
  const finishedAll = board.finished || [];
  const finished = last24(finishedAll, nowMs);
  const newIssues = last24(board.opened, nowMs);
  const started = last24(board.started, nowMs).length;
  const tilesRow = el('div', 'day-tiles');
  tilesRow.appendChild(dayTile(String(finished.length), 'finished'));
  tilesRow.appendChild(dayTile(String(started), 'started'));
  tilesRow.appendChild(dayTile(String(newIssues.length), 'new issues'));
  panel.appendChild(tilesRow);
  const lists = el('div', 'day-lists');
  lists.appendChild(finishedColumn(finishedAll, finished, nowMs));
  lists.appendChild(activeColumn(active, nowMs));
  panel.appendChild(lists);
  panel.appendChild(newIssuesSection(newIssues));
  return panel;
}

function activeColumn(active, nowMs) {
  const column = el('div', 'day-col');
  const heading = el('h3');
  heading.appendChild(el('span', null, 'Being worked on now'));
  heading.appendChild(el('span', 'count', String(active.length)));
  column.appendChild(heading);
  const list = el('div', 'work-list');
  for (const piece of active) {
    list.appendChild(activeRow(piece, nowMs));
  }
  column.appendChild(list);
  return column;
}

function activeRow(piece, nowMs) {
  const row = el('div', 'work-row');
  row.appendChild(el('span', `status-dot ${piece.state === 'review' ? 'review' : 'building'}`));
  const body = el('div', 'row-body');
  const titleLine = el('div', 'row-title');
  titleLine.appendChild(el('span', 'row-title-text', stripV01(piece.title)));
  const checks = piece.checks || [];
  if (piece.v01 || checks.length > 0) {
    titleLine.appendChild(el('span', 'pill', 'v0.1'));
  }
  body.appendChild(titleLine);
  const meta = el('div', 'row-meta');
  const parts = [];
  const words = checkWords(checks);
  if (words) {
    parts.push(words);
  }
  if (piece.epic) {
    parts.push(piece.epic);
  }
  const when = sinceLabel(Date.parse(piece.at), nowMs);
  parts.push(piece.state === 'review' ? `in review, begun ${when}` : `being built since ${when}`);
  meta.appendChild(document.createTextNode(`${parts.join(' · ')} · `));
  meta.appendChild(
    externalLink(
      piece.url,
      `#${piece.number}`,
      'row-num',
      `link-day-active-${piece.kind}-${piece.number}`,
    ),
  );
  body.appendChild(meta);
  row.appendChild(body);
  return row;
}

function finishedColumn(allFinished, finished, nowMs) {
  const column = el('div', 'day-col');
  const heading = el('h3');
  heading.appendChild(el('span', null, 'Finished'));
  heading.appendChild(el('span', 'count', String(finished.length)));
  column.appendChild(heading);
  if (finished.length === 0) {
    const last = allFinished[0];
    const text = last
      ? `Nothing was finished in the last 24 hours. The last was ${stripV01(last.title)}, ${dayTimeLabel(Date.parse(last.at), nowMs)}.`
      : 'Nothing was finished in the last 24 hours.';
    column.appendChild(el('p', 'empty-note', text));
    return column;
  }
  const entries = [];
  for (const group of groupByMinute(finished)) {
    const label = dayTimeLabel(Date.parse(group.at), nowMs);
    for (const piece of group.pieces) {
      entries.push({ piece, label });
    }
  }
  const first = entries.slice(0, 8);
  const rest = entries.slice(8);
  const list = el('div', 'work-list');
  appendFinishedEntries(list, first);
  column.appendChild(list);
  if (rest.length > 0) {
    const details = el('details', 'more');
    details.open = finishedMoreOpen;
    details.addEventListener('toggle', () => {
      finishedMoreOpen = details.open;
    });
    const summary = el('summary', null, `Show ${rest.length} more`);
    summary.dataset.key = 'finished-more-toggle';
    details.appendChild(summary);
    const more = el('div', 'work-list');
    appendFinishedEntries(more, rest);
    details.appendChild(more);
    column.appendChild(details);
  }
  return column;
}

function appendFinishedEntries(container, entries) {
  let current = null;
  for (const entry of entries) {
    if (entry.label !== current) {
      current = entry.label;
      container.appendChild(el('div', 'group-label', entry.label));
    }
    container.appendChild(finishedRow(entry.piece));
  }
}

function finishedRow(piece) {
  const row = el('div', 'work-row');
  row.appendChild(el('span', 'check-mark', '✓'));
  const body = el('div', 'row-body');
  const titleLine = el('div', 'row-title');
  titleLine.appendChild(el('span', 'row-title-text', stripV01(piece.title)));
  if (piece.v01) {
    titleLine.appendChild(el('span', 'pill', 'v0.1'));
  }
  body.appendChild(titleLine);
  const meta = el('div', 'row-meta');
  if (piece.epic) {
    meta.appendChild(document.createTextNode(`${piece.epic} · `));
  }
  meta.appendChild(
    externalLink(
      piece.url,
      `#${piece.number}`,
      'row-num',
      `link-day-finished-${piece.kind}-${piece.number}`,
    ),
  );
  body.appendChild(meta);
  row.appendChild(body);
  return row;
}

function newIssuesSection(newIssues) {
  const details = el('details', 'new-issues');
  details.open = newIssuesOpen;
  details.addEventListener('toggle', () => {
    newIssuesOpen = details.open;
  });
  const summary = el('summary');
  summary.dataset.key = 'new-issues-toggle';
  summary.appendChild(el('span', null, 'New issues'));
  summary.appendChild(el('span', 'count', String(newIssues.length)));
  details.appendChild(summary);
  const list = el('div', 'work-list');
  for (const piece of newIssues) {
    list.appendChild(newIssueRow(piece));
  }
  details.appendChild(list);
  return details;
}

function newIssueRow(piece) {
  const row = el('div', 'work-row');
  row.appendChild(el('span', 'status-dot grey'));
  const body = el('div', 'row-body');
  const titleLine = el('div', 'row-title');
  titleLine.appendChild(el('span', 'row-title-text', stripV01(piece.title)));
  if (piece.v01) {
    titleLine.appendChild(el('span', 'pill', 'v0.1'));
  }
  body.appendChild(titleLine);
  const meta = el('div', 'row-meta');
  if (piece.epic) {
    meta.appendChild(document.createTextNode(`${piece.epic} · `));
  }
  meta.appendChild(
    externalLink(
      piece.url,
      `#${piece.number}`,
      'row-num',
      `link-day-new-${piece.kind}-${piece.number}`,
    ),
  );
  body.appendChild(meta);
  row.appendChild(body);
  return row;
}

function tile(label, value) {
  const node = el('div', 'tile');
  node.appendChild(el('div', 'tile-label', label));
  node.appendChild(el('div', 'tile-value', value));
  return node;
}

function problemsPanel(board) {
  const panel = el('section', 'panel problems');
  const head = el('div', 'problem-head');
  head.appendChild(el('span', 'warn', '⚠'));
  head.appendChild(el('h2', null, 'Problems'));
  panel.appendChild(head);
  const list = el('ul', 'problem-list');
  for (const problem of board.problems) {
    list.appendChild(el('li', null, problem));
  }
  panel.appendChild(list);
  return panel;
}

function stateLegend() {
  const wrap = el('div', 'state-legend');
  wrap.appendChild(legendItem('swatch-worked', 'an epic was worked on'));
  const entries = [
    ['done', 'done'],
    ['review', 'in review'],
    ['building', 'being built'],
    ['waiting', 'waits for something'],
    ['decision', 'needs a decision'],
    ['todo', 'not started'],
  ];
  for (const [state, words] of entries) {
    wrap.appendChild(legendItem(`swatch-state-${state}`, words));
  }
  return wrap;
}

function collectItems(board) {
  const items = [];
  for (const epic of board.epics) {
    for (const item of epic.items) {
      items.push(item);
    }
  }
  for (const item of board.others) {
    items.push(item);
  }
  return items;
}

function dayFloor(ms) {
  const date = new Date(ms);
  date.setHours(0, 0, 0, 0);
  return date;
}

function estimateFor(item, board, nowMs) {
  if (!item.estimated || !board || board.likelyHours === null) {
    return null;
  }
  const likelyMs = board.likelyHours * 3600000;
  if (item.state === 'todo') {
    return { endMs: nowMs + likelyMs, past: false };
  }
  if (item.state === 'building' || item.state === 'review') {
    const endMs = Date.parse(item.start) + likelyMs;
    return { endMs, past: endMs <= nowMs };
  }
  return null;
}

function timelineMetaFor(board, nowMs) {
  let earliest = null;
  let latest = nowMs;
  for (const item of collectItems(board)) {
    const start = Date.parse(item.start);
    if (Number.isFinite(start) && (earliest === null || start < earliest)) {
      earliest = start;
    }
    const estimate = estimateFor(item, board, nowMs);
    if (estimate && estimate.endMs > latest) {
      latest = estimate.endMs;
    }
  }
  const first = dayFloor(earliest === null ? nowMs : earliest);
  const last = dayFloor(latest);
  last.setDate(last.getDate() + 1);
  if (last.getTime() <= first.getTime()) {
    last.setTime(first.getTime());
    last.setDate(last.getDate() + 1);
  }
  const days = [];
  const cursor = new Date(first.getTime());
  while (cursor.getTime() < last.getTime()) {
    days.push(new Date(cursor.getTime()));
    cursor.setDate(cursor.getDate() + 1);
  }
  return { startMs: first.getTime(), endMs: last.getTime(), days, nowMs };
}

function dayLabel(date) {
  return `${WEEKDAYS[date.getDay()]} ${date.getDate()} ${MONTHS[date.getMonth()]}`;
}

function percentOf(meta, ms) {
  return ((ms - meta.startMs) / (meta.endMs - meta.startMs)) * 100;
}

function clampPercent(value) {
  return Math.max(0, Math.min(100, value));
}

function positionNowMarker(node, meta) {
  const left = clampPercent(percentOf(meta, meta.nowMs));
  node.el.style.left = `${left}%`;
  if (node.label) {
    node.label.className = left > 90 ? 'now-label left-side' : 'now-label';
  }
}

function nowMarker(meta, withLabel) {
  const line = el('div', 'now-line');
  let label = null;
  if (withLabel) {
    label = el('span', 'now-label', 'now');
    line.appendChild(label);
  }
  const node = { el: line, label };
  if (timelineNodes) {
    timelineNodes.now.push(node);
  }
  positionNowMarker(node, meta);
  return line;
}

function timelineNote(board) {
  const parts = ['hatched: waits, so it has no date'];
  if (board.likelyHours !== null) {
    parts.push(
      `dashed: an estimate, because nine of ten pull requests were merged within ${board.likelyHours.toFixed(1)} h of opening`,
    );
  }
  return parts.join(' · ');
}

function timelinePanel(board, nowMs) {
  const panel = el('section', 'panel timeline-panel');
  panel.appendChild(el('h2', null, 'Timeline'));
  panel.appendChild(el('p', 'dim timeline-sub', timelineNote(board)));
  const meta = timelineMetaFor(board, nowMs);
  timelineMeta = meta;
  timelineNodes = { now: [], worked: [], items: [] };
  const tools = el('div', 'timeline-tools');
  const openAll = el('button', 'btn', 'Open all');
  openAll.type = 'button';
  openAll.dataset.key = 'open-all';
  openAll.addEventListener('click', () => {
    setAllOpen(true);
  });
  const closeAll = el('button', 'btn', 'Close all');
  closeAll.type = 'button';
  closeAll.dataset.key = 'close-all';
  closeAll.addEventListener('click', () => {
    setAllOpen(false);
  });
  tools.appendChild(openAll);
  tools.appendChild(closeAll);
  tools.appendChild(stateLegend());
  panel.appendChild(tools);
  const scroll = el('div', 'timeline-scroll');
  const gantt = el('div', 'gantt');
  gantt.style.setProperty('--day-w', `${100 / meta.days.length}%`);
  gantt.appendChild(timelineHead(meta));
  const v01 = board.epics.filter((epic) => epic.inV01);
  const later = board.epics.filter((epic) => !epic.inV01);
  if (v01.length > 0) {
    gantt.appendChild(groupHeading('Epics of v0.1'));
    for (const epic of v01) {
      appendEpic(gantt, epic, meta);
    }
  }
  if (later.length > 0) {
    gantt.appendChild(groupHeading('Later'));
    for (const epic of later) {
      appendEpic(gantt, epic, meta);
    }
  }
  appendOthers(gantt, board.others, meta);
  scroll.appendChild(gantt);
  panel.appendChild(scroll);
  positionDynamics(meta, board);
  return panel;
}

function groupHeading(text) {
  const heading = el('div', 'group-heading');
  heading.appendChild(el('span', null, text));
  return heading;
}

function timelineHead(meta) {
  const head = el('div', 'gantt-head');
  head.appendChild(el('div', 'label head-label'));
  const track = el('div', 'track day-track');
  for (const day of meta.days) {
    track.appendChild(el('div', 'day', dayLabel(day)));
  }
  track.appendChild(nowMarker(meta, true));
  head.appendChild(track);
  return head;
}

function setAllOpen(open) {
  if (!current.board) {
    return;
  }
  openEpics = {};
  for (const epic of current.board.epics) {
    if (open) {
      openEpics[String(epic.n)] = true;
    }
  }
  othersOpen = open;
  saveOpen();
  renderSections(current.board);
}

function appendEpic(gantt, epic, meta) {
  const key = String(epic.n);
  const open = openEpics[key] === true;
  const row = el('div', 'gantt-row epic-row');
  const label = el('div', 'label');
  const button = el('button', 'epic-toggle');
  button.type = 'button';
  button.dataset.key = `epic-${epic.n}`;
  button.setAttribute('aria-expanded', open ? 'true' : 'false');
  button.appendChild(el('span', 'caret', open ? '▾' : '▸'));
  button.appendChild(el('span', 'epic-name', epic.name));
  button.appendChild(el('span', 'pill', epic.state));
  button.addEventListener('click', () => {
    openEpics[key] = !open;
    saveOpen();
    if (current.board) {
      renderSections(current.board);
    }
  });
  label.appendChild(button);
  row.appendChild(label);
  const track = el('div', 'track');
  for (const span of epic.worked) {
    appendWorked(track, span, meta, epic.name);
  }
  track.appendChild(nowMarker(meta, false));
  row.appendChild(track);
  gantt.appendChild(row);
  for (const item of epic.items) {
    const always = epic.inV01 && item.v01;
    const itemRow = makeItemRow(item, meta);
    if (!always && !open) {
      itemRow.classList.add('row-hidden');
    }
    gantt.appendChild(itemRow);
  }
}

function appendOthers(gantt, others, meta) {
  const row = el('div', 'gantt-row epic-row');
  const label = el('div', 'label');
  const button = el('button', 'epic-toggle');
  button.type = 'button';
  button.dataset.key = 'others';
  button.setAttribute('aria-expanded', othersOpen ? 'true' : 'false');
  button.appendChild(el('span', 'caret', othersOpen ? '▾' : '▸'));
  button.appendChild(el('span', 'epic-name', 'Not in an epic'));
  button.addEventListener('click', () => {
    othersOpen = !othersOpen;
    if (current.board) {
      renderSections(current.board);
    }
  });
  label.appendChild(button);
  row.appendChild(label);
  const track = el('div', 'track');
  track.appendChild(nowMarker(meta, false));
  row.appendChild(track);
  gantt.appendChild(row);
  for (const item of others) {
    const itemRow = makeItemRow(item, meta);
    if (!othersOpen) {
      itemRow.classList.add('row-hidden');
    }
    gantt.appendChild(itemRow);
  }
}

function appendWorked(track, span, meta, name) {
  const startMs = Date.parse(span.start);
  const endMs = span.end === null ? null : Date.parse(span.end);
  if (!Number.isFinite(startMs) || (endMs !== null && !Number.isFinite(endMs))) {
    return;
  }
  const bar = el('div', 'worked');
  attachTooltip(bar, () => {
    const to = endMs === null ? Date.now() : endMs;
    return `${name}\nWorked on from ${formatLocal(startMs)} to ${formatLocal(to)}`;
  });
  const node = { el: bar, startMs, endMs };
  if (timelineNodes) {
    timelineNodes.worked.push(node);
  }
  positionWorked(node, meta);
  track.appendChild(bar);
}

function positionWorked(node, meta) {
  const end = node.endMs === null ? meta.nowMs : node.endMs;
  const left = clampPercent(percentOf(meta, node.startMs));
  const width = Math.max(0, percentOf(meta, Math.max(node.startMs, end)) - left);
  node.el.style.left = `${left}%`;
  node.el.style.width = `${width}%`;
}

function makeItemRow(item, meta) {
  const row = el('div', 'gantt-row item-row');
  const label = el('div', 'label item-label');
  label.appendChild(
    externalLink(item.url, `#${item.number}`, 'item-link', `link-${item.kind}-${item.number}`),
  );
  label.appendChild(el('span', 'item-title', item.title));
  row.appendChild(label);
  const track = el('div', 'track');
  track.appendChild(nowMarker(meta, false));
  const estimate = item.estimated ? el('div', 'estimate') : null;
  if (estimate) {
    track.appendChild(estimate);
  }
  const bar = el('div', `bar ${item.state}`);
  bar.tabIndex = 0;
  bar.setAttribute('role', 'img');
  bar.dataset.key = `item-${item.kind}-${item.number}`;
  attachTooltip(bar, () => itemTooltip(item, current.board, Date.now()));
  track.appendChild(bar);
  const stateText = el('span', 'state-text', STATE_WORDS[item.state] || item.state);
  track.appendChild(stateText);
  const node = {
    item,
    bar,
    estimate,
    stateText,
    startMs: Date.parse(item.start),
    endMs: item.end ? Date.parse(item.end) : null,
  };
  if (timelineNodes) {
    timelineNodes.items.push(node);
  }
  positionItem(node, meta, current.board);
  row.appendChild(track);
  return row;
}

function positionItem(node, meta, board) {
  const item = node.item;
  const nowMs = meta.nowMs;
  let barEnd = meta.endMs;
  if (item.state === 'done') {
    barEnd = node.endMs !== null ? node.endMs : nowMs;
  } else if (item.state === 'building' || item.state === 'review' || item.state === 'todo') {
    barEnd = nowMs;
  }
  const left = clampPercent(percentOf(meta, node.startMs));
  let width = Math.max(0, percentOf(meta, Math.max(node.startMs, barEnd)) - left);
  let textFrom = left + width;
  if (item.state === 'waiting' || item.state === 'decision') {
    width = Math.max(0, 100 - left);
    textFrom = 100;
  }
  if (node.estimate) {
    const estimate = estimateFor(item, board, nowMs);
    if (estimate === null || estimate.past) {
      node.estimate.hidden = true;
    } else {
      const estLeft = clampPercent(percentOf(meta, nowMs));
      const estWidth = Math.max(0, percentOf(meta, estimate.endMs) - estLeft);
      node.estimate.hidden = false;
      node.estimate.style.left = `${estLeft}%`;
      node.estimate.style.width = `${estWidth}%`;
      textFrom = Math.max(textFrom, estLeft + estWidth);
    }
  }
  node.bar.style.left = `${left}%`;
  node.bar.style.width = `${width}%`;
  node.bar.setAttribute('aria-label', itemTooltip(item, board, nowMs));
  node.stateText.dataset.start = String(clampPercent(left) / 100);
  node.stateText.dataset.end = String(clampPercent(textFrom) / 100);
}

function positionDynamics(meta, board) {
  if (!timelineNodes) {
    return;
  }
  for (const node of timelineNodes.now) {
    positionNowMarker(node, meta);
  }
  for (const node of timelineNodes.worked) {
    positionWorked(node, meta);
  }
  for (const node of timelineNodes.items) {
    positionItem(node, meta, board);
  }
}

function pad2(value) {
  return String(value).padStart(2, '0');
}

function formatLocal(ms) {
  if (!Number.isFinite(ms)) {
    return 'unknown';
  }
  const date = new Date(ms);
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())} ${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

function durationText(ms) {
  const minutes = Math.max(1, Math.round(ms / 60000));
  if (minutes < 90) {
    return `${minutes} min`;
  }
  const hours = ms / 3600000;
  if (hours < 48) {
    return `${hours.toFixed(1)} h`;
  }
  return `${(hours / 24).toFixed(1)} d`;
}

function itemTooltip(item, board, nowMs) {
  const startMs = Date.parse(item.start);
  const endMs = item.end ? Date.parse(item.end) : nowMs;
  const lines = [];
  lines.push(`#${item.number} ${item.title}`);
  lines.push(STATE_WORDS[item.state] || item.state);
  if (item.end) {
    const lasted = durationText(Math.max(0, endMs - startMs));
    lines.push(`From ${formatLocal(startMs)} to ${formatLocal(endMs)} (${lasted})`);
  } else if (item.state === 'building' || item.state === 'review') {
    const begun = durationText(Math.max(0, nowMs - startMs));
    lines.push(`Begun ${formatLocal(startMs)} (${begun})`);
  } else {
    const openedMs = Date.parse(item.opened);
    const openFor = durationText(Math.max(0, nowMs - openedMs));
    lines.push(`Open since ${formatLocal(openedMs)} (${openFor})`);
  }
  const estimate = estimateFor(item, board, nowMs);
  if (estimate) {
    if (estimate.past) {
      lines.push('Longer than nine of ten pull requests took');
    } else {
      const condition = item.state === 'todo' ? ', if work starts now' : '';
      lines.push(`Estimate: done by ${formatLocal(estimate.endMs)}${condition}`);
    }
  }
  if (item.pulls && item.pulls.length > 0) {
    lines.push(`Pull requests: ${item.pulls.map((number) => `#${number}`).join(', ')}`);
  }
  return lines.join('\n');
}

function attachTooltip(bar, source) {
  const textNow = () => (typeof source === 'function' ? source() : source);
  const show = () => {
    const text = textNow();
    bar.setAttribute('aria-label', text);
    tooltip.textContent = text;
    tooltip.hidden = false;
    const rect = bar.getBoundingClientRect();
    const box = tooltip.getBoundingClientRect();
    let left = rect.left;
    let top = rect.bottom + 8;
    if (left + box.width > window.innerWidth - 8) {
      left = window.innerWidth - box.width - 8;
    }
    if (left < 8) {
      left = 8;
    }
    if (top + box.height > window.innerHeight - 8) {
      top = rect.top - box.height - 8;
    }
    if (top < 8) {
      top = 8;
    }
    tooltip.style.left = `${left}px`;
    tooltip.style.top = `${top}px`;
  };
  const hide = () => {
    tooltip.hidden = true;
  };
  bar.addEventListener('mouseenter', show);
  bar.addEventListener('mouseleave', hide);
  bar.addEventListener('focus', show);
  bar.addEventListener('blur', hide);
}

function layoutTimeline() {
  const sections = document.getElementById('sections');
  const scroll = sections.querySelector('.timeline-scroll');
  const gantt = scroll ? scroll.querySelector('.gantt') : null;
  if (!scroll || !gantt || !timelineMeta) {
    return;
  }
  const labelWidth = window.innerWidth < 700 ? 170 : 340;
  const containerWidth = scroll.clientWidth > 0 ? scroll.clientWidth : window.innerWidth - 36;
  const trackWidth = Math.max(timelineMeta.days.length * 90, containerWidth - labelWidth);
  gantt.style.width = `${labelWidth + trackWidth}px`;
  for (const track of gantt.querySelectorAll('.track')) {
    track.style.width = `${trackWidth}px`;
  }
  placeStateTexts(gantt, trackWidth);
}

function placeStateTexts(gantt, trackWidth) {
  for (const text of gantt.querySelectorAll('.state-text')) {
    const start = Number(text.dataset.start || 0);
    const end = Number(text.dataset.end || 0);
    text.className = 'state-text';
    const width = text.offsetWidth;
    const gap = 8;
    if ((1 - end) * trackWidth - gap >= width) {
      text.classList.add('after');
      text.style.left = `${end * 100}%`;
    } else if (start * trackWidth - gap >= width) {
      text.classList.add('before');
      text.style.left = `${start * 100}%`;
    } else {
      text.classList.add('inside');
      text.style.left = '6px';
    }
  }
}

function checksPanel(board) {
  const panel = el('section', 'panel');
  panel.appendChild(el('h2', null, 'The finish line'));
  const wrap = el('div', 'table-wrap');
  const table = el('table', 'checks-table');
  const head = el('thead');
  const headRow = el('tr');
  for (const name of ['#', 'Question', 'Built', 'Proven', 'Today', 'Issues']) {
    headRow.appendChild(el('th', null, name));
  }
  head.appendChild(headRow);
  table.appendChild(head);
  const body = el('tbody');
  for (const check of board.checks) {
    const row = el('tr');
    row.appendChild(el('td', null, String(check.n)));
    row.appendChild(el('td', null, check.question));
    row.appendChild(el('td', 'answer', check.built ? '✓ yes' : 'no'));
    row.appendChild(el('td', 'answer', check.proven ? '✓ yes' : 'no'));
    row.appendChild(el('td', null, check.today));
    const issues = el('td');
    (check.links || []).forEach((link, index) => {
      if (index > 0) {
        issues.appendChild(document.createTextNode(', '));
      }
      issues.appendChild(
        externalLink(link.url, `#${link.number}`, null, `link-check-${check.n}-${link.number}`),
      );
      issues.appendChild(el('span', 'dim', ` (${STATE_WORDS[link.state] || link.state})`));
    });
    row.appendChild(issues);
    body.appendChild(row);
  }
  table.appendChild(body);
  wrap.appendChild(table);
  panel.appendChild(wrap);
  return panel;
}

function footerPanel(board) {
  const footer = el('footer', 'footer');
  const docUrl = `https://github.com/${board.repo}/blob/HEAD/docs/plan.md`;
  const repoUrl = `https://github.com/${board.repo}`;
  footer.appendChild(document.createTextNode('Read from '));
  footer.appendChild(externalLink(docUrl, 'docs/plan.md', null, 'link-plan'));
  footer.appendChild(document.createTextNode(' and the issues and pull requests of '));
  footer.appendChild(externalLink(repoUrl, board.repo, null, 'link-repo'));
  footer.appendChild(document.createTextNode('. Nothing is stored here.'));
  return footer;
}

document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') {
    load();
  }
});

window.addEventListener('resize', () => {
  layoutTimeline();
});

updateLive();
load();
setInterval(updateLive, 1000);
setInterval(() => {
  load();
}, 30000);
setInterval(() => {
  if (current.board) {
    const nowMs = Date.now();
    updateNow(nowMs);
    updateDay(nowMs);
  }
}, 60000);
