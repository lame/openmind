import { afterAll, beforeAll, expect, it } from 'vitest';
import { longPicture } from './picture.ts';
import { serve } from './server.ts';
import { at, type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

const PDF = Buffer.from('%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n');

async function publishForm(): Promise<string> {
  const content = {
    copy: { en: { title: 'Taking part', text: 'I take part at my own risk.' } },
    questions: [],
  };
  const made = await owner.post('/api/v1/forms/create', {
    kind: 'waiver',
    name: 'Taking part',
    content,
    valid_days: null,
  });
  const form_id = textAt(made, 'form_id');
  const publish = { form_id, content, valid_days: null, sign_again: 'everyone', version: 1 };
  await owner.post('/api/v1/forms/publish', publish);
  return form_id;
}

const send = async (about: Record<string, string>, body: Buffer) =>
  server.fetch(`/api/v1/people/forms/scan?${new URLSearchParams(about).toString()}`, {
    method: 'POST',
    headers: { cookie: owner.cookie(), Origin: owner.origin },
    body: new Uint8Array(body),
  });

it('keeps the pages of a paper, and gives them back to no browser for long', async () => {
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  const details = { given_name: 'Nell', family_name: 'Client' };
  const made = await owner.post('/api/v1/people/create', { details });
  const about = {
    studio_id,
    person_id: textAt(made, 'person_id'),
    form_id: await publishForm(),
    edition: '1',
  };
  const picture = longPicture();
  const sizes = `${picture.length},${PDF.length}`;
  const sent = await send({ ...about, sizes }, Buffer.concat([picture, PDF]));
  expect(sent.status).toBe(200);
  const form_answer_id = textAt(await sent.json(), 'form_answer_id');

  const one = new URLSearchParams({ studio_id, form_answer_id }).toString();
  const form = await owner.get(`/api/v1/people/forms/one?${one}`);
  const load = async (page: number) =>
    server.fetch(textAt(form, 'pages', page, 'address'), { headers: { cookie: owner.cookie() } });
  const [first, second] = [await load(0), await load(1)];
  expect(at(form, ['pages', 1, 'is_pdf'])).toBe(true);
  expect(Buffer.from(await first.arrayBuffer()).equals(picture)).toBe(true);
  expect(Buffer.from(await second.arrayBuffer()).equals(PDF)).toBe(true);
  for (const [page, type] of [
    [first, 'image/png'],
    [second, 'application/pdf'],
  ] as const) {
    expect(page.headers.get('Content-Type')).toBe(type);
    expect(page.headers.get('Cache-Control')).toBe('private, no-store');
    expect(page.headers.get('X-Content-Type-Options')).toBe('nosniff');
    expect(page.headers.get('Content-Security-Policy')).toContain("default-src 'none'");
  }
  const stranger = await server.fetch(textAt(form, 'pages', 0, 'address'));
  expect(stranger.status).toBe(401);
  const tooLong = await send({ ...about, sizes: '1' }, Buffer.alloc(10 * 1024 * 1024 + 1));
  expect(tooLong.status).toBe(413);
});
