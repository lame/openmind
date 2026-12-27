import { readFileSync } from 'node:fs';
import { extname } from 'node:path';
import type { Plugin } from 'vite';
import { forSites } from '../tools/gates/site-part.ts';
import { readProblems } from '../tools/gates/problems.ts';
import { problems } from './src/i18n/texts/problems.ts';

const read = (path: string): string => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

/** Each code with a sentence for visitors, in every language we have. */
function problemList(): string {
  const { next, codes } = readProblems(read('generated/problems.json'));
  const sentences = new Map(
    Object.entries(problems).map(([language, texts]) => [
      language,
      new Map<string, string>(Object.entries(texts)),
    ]),
  );
  const say = (code: string) =>
    Object.fromEntries([...sentences].map(([language, texts]) => [language, texts.get(code)]));
  return JSON.stringify(
    {
      about:
        'Each answer that is no success has one of these codes. "next" says what a page does then. In "say", what stands in braces comes from "params" of the answer, and {reference} from the answer itself. {day} is a date such as 2027-01-05: write it as people do. Where one is missing, use words of your own. A code that is not here is new: do what "give_up" says.',
      next,
      codes: codes.map((one) => ({ ...one, say: say(one.code) })),
    },
    null,
    1,
  );
}

/** The README of the kit. The example in it has an address of its own. */
const kitText = (readme: string): string =>
  readme.replace(
    /```js\nimport[^]*?```\n/,
    'It is at [class.js](/developers/examples/class.js).\n',
  );

const TYPES: Readonly<Record<string, string>> = {
  '.txt': 'text/plain',
  '.md': 'text/markdown',
  '.json': 'application/json',
  '.js': 'text/javascript',
};

/** What agents and people read who build something on an instance, by its address there. */
export const guide = (): ReadonlyMap<string, string> =>
  new Map([
    ['llms.txt', read('docs/guide/llms.txt')],
    ['openapi.json', read('generated/openapi.json')],
    ['developers/sites.md', read('docs/guide/sites.md')],
    ['developers/sdk.md', kitText(read('packages/sdk/README.md'))],
    ['developers/problems.json', problemList()],
    ['developers/sites-openapi.json', forSites(read('generated/openapi.json'))],
    ['developers/examples/class.js', read('packages/sdk/example/class.js')],
  ]);

/** Puts them beside the app, so that they always fit the release that runs. */
export const developers = (): Plugin => ({
  name: 'developers',
  generateBundle() {
    for (const [fileName, source] of guide()) {
      this.emitFile({ type: 'asset', fileName, source });
    }
  },
  configureServer({ middlewares }) {
    middlewares.use(({ url = '' }, response, next) => {
      const path = url.slice(1);
      const text = guide().get(path);
      if (text === undefined) {
        next();
        return;
      }
      response.setHeader('Content-Type', `${TYPES[extname(path)] ?? 'text/plain'}; charset=utf-8`);
      response.end(text);
    });
  },
});
