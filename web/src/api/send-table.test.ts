import { expect, it } from 'vitest';
import { connect } from './client.ts';
import { sendTable } from './send-table.ts';

/** Answers the parts with these, one after another, then well. */
function server(parts: (Response | 'lost')[]) {
  const got: string[] = [];
  const send = async (path: RequestInfo | URL, request?: RequestInit): Promise<Response> => {
    const at = typeof path === 'string' ? path : '';
    const { body } = request ?? {};
    const text = body instanceof Blob ? await body.text() : typeof body === 'string' ? body : '';
    const next = at.includes('/part') ? parts.shift() : undefined;
    if (next === 'lost') {
      throw new TypeError('lost');
    }
    if (next !== undefined) {
      return next;
    }
    got.push(`${at.split('/').at(-1) ?? ''} ${text}`);
    return Response.json({ file_id: 'fil_1', part_bytes: 4, parts: 2 });
  };
  return { api: connect(send), got };
}

async function sendTo(parts: (Response | 'lost')[]) {
  const { api, got } = server(parts);
  const seen: number[] = [];
  const outcome = await sendTable(api, 'imp_1', new File(['a,b\n1,2'], 'clients.csv'), {
    onProgress: (sent) => seen.push(sent),
    pause: () => Promise.resolve(),
  });
  return { outcome: outcome.type, got, seen };
}

const START = 'start {"import_id":"imp_1","name":"clients.csv","bytes":7}';

it('sends a table in parts, and a lost part again', async () => {
  expect(await sendTo(['lost'])).toEqual({
    outcome: 'ok',
    got: [START, 'part?file_id=fil_1&number=0 a,b\n', 'part?file_id=fil_1&number=1 1,2'],
    seen: [0.5, 1],
  });
});

it('takes away what arrived when the rest cannot follow', async () => {
  const refused = Response.json({ code: 'not_found', reference: 'ref_1' }, { status: 404 });
  expect(await sendTo([refused])).toEqual({
    outcome: 'problem',
    got: [START, 'set {"file_id":"fil_1","layout":null}'],
    seen: [],
  });
});
