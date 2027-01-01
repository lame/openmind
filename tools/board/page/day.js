export const DAY_MS = 24 * 60 * 60 * 1000;

const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

export function inLast24(at, nowMs) {
  const ms = Date.parse(at);
  return Number.isFinite(ms) && ms >= nowMs - DAY_MS && ms <= nowMs;
}

export function last24(pieces, nowMs) {
  return (pieces || []).filter((piece) => inLast24(piece.at, nowMs));
}

export function minuteKey(at) {
  const date = new Date(at);
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()} ${date.getHours()}:${date.getMinutes()}`;
}

export function groupByMinute(pieces) {
  const groups = [];
  for (const piece of pieces) {
    const key = minuteKey(piece.at);
    const last = groups[groups.length - 1];
    if (last && last.key === key) {
      last.pieces.push(piece);
    } else {
      groups.push({ key, at: piece.at, pieces: [piece] });
    }
  }
  return groups;
}

export function checkWords(checks) {
  if (!checks || checks.length === 0) {
    return '';
  }
  if (checks.length === 1) {
    return `check ${checks[0]}`;
  }
  const earlier = checks.slice(0, -1).join(', ');
  const last = checks[checks.length - 1];
  return `checks ${earlier} and ${last}`;
}

export function stripV01(title) {
  const rest = String(title).replace(/^v0\.1:\s*/, '');
  return rest.charAt(0).toUpperCase() + rest.slice(1);
}

export function localTime(ms) {
  return new Date(ms).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
}

export function dayStart(ms) {
  const date = new Date(ms);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

export function dayName(ms, nowMs) {
  const start = dayStart(ms);
  const today = dayStart(nowMs);
  if (start === today) {
    return 'Today';
  }
  const previous = new Date(today);
  previous.setDate(previous.getDate() - 1);
  if (start === previous.getTime()) {
    return 'Yesterday';
  }
  const date = new Date(ms);
  return `${WEEKDAYS[date.getDay()]} ${date.getDate()} ${MONTHS[date.getMonth()]}`;
}

export function dayTimeLabel(ms, nowMs) {
  return `${dayName(ms, nowMs)}, ${localTime(ms)}`;
}

export function sinceLabel(ms, nowMs) {
  if (dayStart(ms) === dayStart(nowMs)) {
    return localTime(ms);
  }
  const date = new Date(ms);
  return `${WEEKDAYS[date.getDay()]} ${date.getDate()} ${MONTHS[date.getMonth()]}, ${localTime(ms)}`;
}

export function daySignature(board, nowMs) {
  const date = new Date(nowMs);
  const finished = last24(board.finished, nowMs);
  const opened = last24(board.opened, nowMs);
  const started = last24(board.started, nowMs);
  return JSON.stringify({
    day: `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`,
    finished: finished.map((piece) => `${piece.kind}:${piece.number}:${piece.at}`),
    opened: opened.map((piece) => `${piece.kind}:${piece.number}:${piece.at}`),
    started: started.map((piece) => `${piece.kind}:${piece.number}:${piece.at}`),
  });
}
