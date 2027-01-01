import { describe, expect, it } from 'vitest';
import { blankFields, uncheckedForms, unlisted, untoldFields } from './fields.ts';

const file = (path: string, text: string) => ({
  path,
  text,
  bytes: text.length,
});
const describing = (schemas: Record<string, unknown>, first: string) =>
  JSON.stringify({
    components: { schemas },
    paths: {
      '/api/v1/tasks/create': {
        post: {
          requestBody: {
            content: {
              'application/json': {
                schema: { $ref: `#/components/schemas/${first}` },
              },
            },
          },
        },
      },
    },
  });

describe('fields of requests', () => {
  it('finds a text or a number of which nothing is known', () => {
    const task = {
      type: 'object',
      properties: {
        id: { type: 'string', pattern: '^tsk_[0-9a-z]{26}$' },
        title: { type: 'string', maxLength: 80, 'x-typed': 'line' },
        kind: { type: 'string', enum: ['call', 'visit'] },
        price: { type: 'integer', format: 'cents' },
        minutes: {
          type: 'integer',
          minimum: 1,
          maximum: 60,
          'x-typed': 'whole',
        },
        note: { type: ['string', 'null'], maxLength: 80 },
        places: { type: 'integer', minimum: 0 },
        steps: { type: 'array', items: { $ref: '#/components/schemas/Step' } },
        isDone: { type: 'boolean' },
      },
    };
    const step = {
      oneOf: [
        {
          properties: {
            next: { $ref: '#/components/schemas/Step' },
            word: { type: 'string' },
          },
        },
        { properties: { type: { type: 'string', const: 'end' } } },
      ],
    };
    const answer = { properties: { reference: { type: 'string' } } };
    expect(untoldFields(describing({ Task: task, Step: step, Answer: answer }, 'Task'))).toEqual([
      'Step.word',
      'Task.note',
      'Task.places',
    ]);
  });

  it('finds one that takes nothing for a mistake', () => {
    const text = [
      'pub struct SetName {',
      '    #[serde(default, deserialize_with = "or_blank")]',
      '    pub email: Option<Typed<Email>>,',
      '    #[serde(default)]',
      '    pub phone: Option<Typed<Phone>>,',
      '    pub site: Option<Typed<WebAddress>>,',
      '}',
    ].join('\n');
    expect(blankFields([file('crates/contract/src/names.rs', text)])).toEqual([
      'crates/contract/src/names.rs phone',
      'crates/contract/src/names.rs site',
    ]);
  });
});

it('finds a form that says nothing while someone types', () => {
  const uses = "import { Form, TextField } from '../../parts/form.tsx';\n";
  const files = [
    file('web/src/a.tsx', '<form onSubmit={send}>'),
    file('web/src/b.tsx', `${uses}<Form\n  acting={acting}\n>\n  <Ask check={one} />\n</Form>`),
    file('web/src/c.tsx', `${uses}<Form\n  check={useRules(PATH, read)}\n>\n</Form>`),
    file('web/src/d.tsx', 'function Form() {}\n<Form email={email} />'),
    file('web/src/e.test.tsx', '<form>'),
    file('web/src/parts/form.tsx', '<form>'),
  ];
  expect(uncheckedForms(files)).toEqual(['web/src/a.tsx', 'web/src/b.tsx']);
});

it('compares both ways with the list', () => {
  const list =
    '| Field | Why |\n| --- | --- |\n| `*.version`, `Task.*` | Why |\n| `Gone.name` | Why |\n';
  const wrong = unlisted(['Post.version', 'Task.note', 'Post.title'], list);
  expect(wrong.map((one) => one.split(': ').at(-1))).toEqual(['Post.title', 'Gone.name']);
});
