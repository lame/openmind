import { describe, expect, it } from 'vitest';
import { compare, fromCargo, fromNpm, lines, type Finding } from './packages.ts';

const TODAY = '2026-03-01';
const HOLE: Finding = { id: 'GHSA-aaaa', name: 'left', severity: 'high', title: 'It leaks' };
const row = (until: string, why = 'Only in tests', name = 'left') =>
  `| \`GHSA-aaaa\` | \`${name}\` | ${until} | ${why} |\n`;

const via = { name: 'left', severity: 'high', title: 'It leaks', url: 'https://x.test/GHSA-aaaa' };
const npm = (vulnerabilities: unknown) => JSON.stringify({ vulnerabilities });
const crate = { name: 'old', version: '1.0.0' };
const cargo = (list: unknown[], warnings: object = {}, count = 3) =>
  JSON.stringify({
    lockfile: { 'dependency-count': count },
    vulnerabilities: { list },
    warnings,
  });

describe('check-packages, what npm says', () => {
  it('names each entry once, also when other packages bring the bad one in', () => {
    const answer = npm({ left: { via: [via] }, right: { via: ['left'] }, up: { via: [via] } });
    expect(fromNpm(answer)).toEqual([HOLE]);
    expect(fromNpm(npm({}))).toEqual([]);
  });

  it('never takes a failed request for "nothing found"', () => {
    expect(() => fromNpm('{"message":"offline"}')).toThrow('no answer: offline');
    const unexplained = [
      { right: { via: ['left'] }, up: { via: [via] } },
      { right: { via: ['left'] }, left: { via: ['right'] }, up: { via: [via] } },
      { right: { via: ['toString'] }, up: { via: [via] } },
      { right: { via: [] }, up: { via: [via] } },
    ];
    for (const packages of unexplained) {
      expect(() => fromNpm(npm(packages))).toThrow('without');
    }
  });
});

describe('check-packages, what cargo audit says', () => {
  it('counts vulnerabilities, unsound crates and versions taken back, and not who gave up', () => {
    const advisory = (id: string) => ({ package: crate, advisory: { id, title: 'Bad' } });
    const answer = cargo([advisory('RUSTSEC-1')], {
      unsound: [advisory('RUSTSEC-2')],
      unmaintained: [advisory('RUSTSEC-3')],
      yanked: [{ package: crate, advisory: null }],
    });
    expect(fromCargo(answer).map(({ id, name }) => [id, name])).toEqual([
      ['RUSTSEC-1', 'old'],
      ['RUSTSEC-2', 'old'],
      ['yanked 1.0.0', 'old'],
    ]);
  });

  it('never takes a failed run for "nothing found"', () => {
    expect(() => fromCargo('{}')).toThrow('gave no answer');
    expect(() => fromCargo(cargo([], {}, 0))).toThrow('saw no packages');
  });
});

describe('check-packages, the exceptions', () => {
  it('excuses the named package up to and with the last day', () => {
    expect(compare([HOLE], row(TODAY), TODAY)).toEqual({ open: [], rows: [] });
    expect(compare([HOLE], row(TODAY, 'Only in tests', 'other'), TODAY).open).toEqual([HOLE]);
    expect(compare([HOLE], '', TODAY).open).toEqual([HOLE]);
  });

  it.each([
    [row('2026-02-28'), 'the exception GHSA-aaaa ended on 2026-02-28'],
    [row('2026-12-31'), 'the exception GHSA-aaaa runs for more than 180 days'],
    [row('soon'), 'the exception GHSA-aaaa has no last day such as 2026-01-31'],
    [row(TODAY, ' '), 'the exception GHSA-aaaa has no reason'],
    ['| `GHSA-aaaa` |', 'the exception | `GHSA-aaaa` | can not be read'],
  ])('excuses nothing with %s', (list, problem) => {
    expect(compare([HOLE], list, TODAY)).toEqual({ open: [HOLE], rows: [problem] });
  });

  it('asks to remove a row that is no longer needed', () => {
    const { rows } = compare([], row(TODAY), TODAY);
    expect(rows).toEqual(['the exception GHSA-aaaa for left is no longer needed']);
  });
});

describe('check-packages, what it prints', () => {
  it('names a finding only where not everybody can read it', () => {
    const outcome = { open: [HOLE], rows: ['a row'] };
    expect(lines(outcome, false)).toEqual(['a row', 'left: GHSA-aaaa (high) It leaks']);
    const inPublic = lines(outcome, true).join('\n');
    expect(inPublic).toContain('1 without an exception');
    expect(inPublic).not.toMatch(/left|GHSA|leaks/);
    expect(lines({ open: [], rows: [] }, true)).toEqual([]);
  });
});
