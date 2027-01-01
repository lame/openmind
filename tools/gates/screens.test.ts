import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { AREAS, NOT_HERE } from '../../tests/browser/screens.ts';

/** The whole path of each route, from the code, because the app itself needs a browser. */
function routes(): string[] {
  const code = readFileSync('web/src/app/routes.tsx', 'utf8');
  const found = code.matchAll(/getParentRoute: \(\) => (\w+),\s+path: '([^']+)'/g);
  return [...found].map(([, parent = '', path = '']) => {
    const before = parent === 'root' ? '' : `/${parent}`;
    return path === '/' && parent === 'marketing' ? before : `${before}${path}`;
  });
}

it('checks each screen of the staff in a browser, or says why not', () => {
  const all = routes().filter((path) => path !== '/settings' && path !== '/marketing');
  const code = readFileSync('web/src/app/routes.tsx', 'utf8');
  expect(routes()).toHaveLength(code.match(/\bcreateRoute\(/g)?.length ?? 0);
  const checked = Object.values(AREAS).flatMap((screens) => screens.map(({ path }) => path));
  const known = new Set([...checked, ...Object.keys(NOT_HERE)]);
  expect(all.filter((path) => !known.has(path))).toEqual([]);
  expect([...known].filter((path) => path !== '/marketing' && !all.includes(path))).toEqual([]);
});
