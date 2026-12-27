import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { LongTextField, SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { Tick } from '../../ui/field.tsx';
import { Alert, Button, Row, Stack } from '../../ui/page.tsx';
import { InLanguages, readCopies, untitled } from '../../parts/copy-fields.tsx';

type Body = Schemas['FormBody'];
type Question = Schemas['Question'];
type Kind = Question['kind']['type'];

const KINDS = ['text', 'yes_no', 'one_of'] as const satisfies readonly Kind[];
const COPY = 'content.copy';

/** The fields of one question begin with this. The key stays, because answers are kept under it. */
const at = (key: string, field: string): string => `question.${key}.${field}`;

const linesOf = (text: string): string[] =>
  text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');

/** Languages in the order in which each answer has them: the first line of each belongs together. */
function readOptions(typed: Typed, key: string, languages: readonly string[]) {
  const said = readCopies(typed, { path: at(key, 'options'), languages, title: 'text' }, (text) =>
    linesOf(text('text')),
  );
  const most = Math.max(0, ...Object.values(said).map((lines) => lines.length));
  return Array.from({ length: most }, (_, place) =>
    Object.fromEntries(
      Object.entries(said).flatMap(([tag, lines]) => {
        const line = lines[place];
        return line === undefined ? [] : [[tag, line] as const];
      }),
    ),
  );
}

function readKind(typed: Typed, key: string, languages: readonly string[]): Question['kind'] {
  const kind = KINDS.find((one) => one === typed.text(at(key, 'kind'))) ?? 'text';
  return kind === 'one_of'
    ? { type: 'one_of', options: readOptions(typed, key, languages) }
    : { type: kind };
}

/** A language without a title is not one of the form, so its questions are left out too. */
export function readBody(typed: Typed, languages: readonly string[]): Body {
  const copy = readCopies(typed, { path: COPY, languages, title: 'title' }, (text) => ({
    title: text('title'),
    text: text('text'),
  }));
  const used = Object.keys(copy);
  const questions = typed.all('question').map((key): Question => {
    const ask = readCopies(
      typed,
      { path: at(key, 'ask'), languages: used, title: 'text' },
      (text) => text('text'),
    );
    return {
      key,
      ask,
      kind: readKind(typed, key, used),
      required: typed.isOn(at(key, 'required')),
      sensitive: typed.isOn(at(key, 'sensitive')),
    };
  });
  return { copy, questions };
}

/** The names of a question's fields in this language. */
const asked = (typed: Typed, key: string, tag: string, isFirst: boolean): string[] => {
  const end = isFirst ? 'text' : `${tag}.text`;
  const isPicked = typed.text(at(key, 'kind')) === 'one_of';
  return [at(key, `ask.${end}`), ...(isPicked ? [at(key, `options.${end}`)] : [])];
};

/** What is missing in a language in which something was written: its title, and each question. */
export function missingTexts(typed: Typed, languages: readonly string[]): string[] {
  const keys = typed.all('question');
  const isUsed = (tag: string, place: number): boolean =>
    place === 0 || typed.text(`${COPY}.${tag}.title`) !== '';
  const questions = languages.flatMap((tag, place) =>
    isUsed(tag, place) ? keys.flatMap((key) => asked(typed, key, tag, place === 0)) : [],
  );
  const titles = untitled(typed, { path: COPY, languages, title: 'title' }, (fields, tag) => [
    `${fields}.text`,
    // The first language has names without its tag, and its title is needed anyway.
    ...keys.flatMap((key) => [at(key, `ask.${tag}.text`), at(key, `options.${tag}.text`)]),
  ]);
  return [...titles, ...questions];
}

/** One that no question has or had here. */
function newKey(taken: readonly string[]): string {
  let place = taken.length + 1;
  while (taken.includes(`question_${place}`)) {
    place += 1;
  }
  return `question_${place}`;
}

export function BodyFields({ now, languages }: { now: Body; languages: readonly string[] }) {
  const texts = useMessages().formsPage;
  return (
    <>
      <InLanguages path={COPY} languages={languages}>
        {({ tag, fields, label }) => (
          <>
            <TextField
              name={`${fields}.title`}
              required={fields === COPY}
              label={label(texts.heading)}
              value={now.copy[tag]?.title}
            />
            <LongTextField
              name={`${fields}.text`}
              required={fields === COPY}
              label={label(texts.text)}
              hint={texts.textHint}
              value={now.copy[tag]?.text}
            />
          </>
        )}
      </InLanguages>
      <Questions now={now.questions} languages={languages} />
    </>
  );
}

function Questions({ now, languages }: { now: readonly Question[]; languages: readonly string[] }) {
  const texts = useMessages().formsPage;
  const wrong = useWrongIn('content.questions');
  const [keys, setKeys] = useState(now.map(({ key }) => key));
  const [taken, setTaken] = useState(keys);
  const add = () => {
    const key = newKey(taken);
    setKeys([...keys, key]);
    setTaken([...taken, key]);
  };
  return (
    <>
      {keys.map((key, place) => (
        <fieldset key={key}>
          <legend>{texts.question(place + 1)}</legend>
          <Stack>
            <input type="hidden" name="question" value={key} />
            <OneQuestion id={key} now={now.find((one) => one.key === key)} languages={languages} />
            <Row>
              <Button
                quiet
                onPress={() => {
                  setKeys(keys.filter((one) => one !== key));
                }}
              >
                {texts.takeOut(place + 1)}
              </Button>
            </Row>
          </Stack>
        </fieldset>
      ))}
      {wrong !== undefined && <Alert>{`${texts.questions}: ${wrong}`}</Alert>}
      <Row>
        <Button quiet onPress={add}>
          {texts.addQuestion}
        </Button>
      </Row>
    </>
  );
}

function OneQuestion({
  id,
  now,
  languages,
}: {
  id: string;
  now: Question | undefined;
  languages: readonly string[];
}) {
  const texts = useMessages().formsPage;
  const [kind, setKind] = useState<Kind>(now?.kind.type ?? 'text');
  const options = now?.kind.type === 'one_of' ? now.kind.options : [];
  return (
    <>
      <InLanguages path={at(id, 'ask')} languages={languages}>
        {({ tag, fields, label }) => (
          <TextField
            name={`${fields}.text`}
            required={fields === at(id, 'ask')}
            label={label(texts.ask)}
            value={now?.ask[tag]}
          />
        )}
      </InLanguages>
      <SelectField
        name={at(id, 'kind')}
        label={texts.answer}
        value={kind}
        choices={KINDS.map((one) => [one, texts.answers[one]])}
        onPick={(picked) => {
          setKind(KINDS.find((one) => one === picked) ?? 'text');
        }}
      />
      {kind === 'one_of' && (
        <InLanguages path={at(id, 'options')} languages={languages}>
          {({ tag, fields, label }) => (
            <LongTextField
              name={`${fields}.text`}
              required={fields === at(id, 'options')}
              label={label(texts.options)}
              hint={languages.length > 1 ? texts.optionsHint : undefined}
              value={options.map((one) => one[tag] ?? '').join('\n')}
            />
          )}
        </InLanguages>
      )}
      <Tick name={at(id, 'required')} label={texts.required} on={now?.required ?? false} />
      <Tick name={at(id, 'sensitive')} label={texts.sensitive} on={now?.sensitive ?? false} />
    </>
  );
}
