import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { equalParts, toBps } from '../../domain/percent.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { FormBody, Input, TextArea, Tick } from '../../ui/field.tsx';
import { Alert, Button, Note, Row } from '../../ui/page.tsx';

type Test = Schemas['ExperimentInfo'];
type Version = Schemas['VersionInfo'];

const GOALS = ['clicked', 'schedule_seen'] as const satisfies readonly Test['goal'][];
const FEWEST = 2;
const MOST = 4;
const USUAL_DAYS = 7;

/** Each version has every field, so what stands at one place in every list belongs together. */
export function readTest(typed: Typed): Schemas['CreateExperiment'] {
  const all = (name: string, place: number): string => (typed.all(name)[place] ?? '').trim();
  return {
    name: typed.text('name'),
    slot: typed.text('slot'),
    goal: GOALS.find((one) => one === typed.text('goal')) ?? 'clicked',
    // What does not fit a small number is refused by name.
    goal_days: Math.min(Math.max(typed.number('goal_days'), 0), 255),
    moves: typed.isOn('moves'),
    versions: typed.all('versions.name').map((_, place) => ({
      name: all('versions.name', place),
      is_present: place === 0,
      share_bps: toBps(all('versions.share', place)),
      content: {
        heading: all('versions.heading', place),
        text: all('versions.text', place),
        button: all('versions.button', place),
        link: all('versions.link', place) || null,
      },
    })),
  };
}

export function TestFields({ test }: { test?: Test }) {
  const texts = useMessages().testsPage;
  return (
    <>
      <TextField name="name" label={texts.name} value={test?.name} />
      <TextField name="slot" label={texts.slot} hint={texts.slotHint} value={test?.slot} />
      <SelectField
        name="goal"
        label={texts.goal}
        value={test?.goal}
        choices={GOALS.map((one) => [one, texts.goals[one]])}
      />
      <TextField
        name="goal_days"
        type="number"
        label={texts.goalDays}
        hint={texts.goalDaysHint}
        value={test?.goal_days ?? USUAL_DAYS}
      />
      <Tick name="moves" label={texts.moves} on={test?.moves ?? false} />
      <Note>{texts.movesMean}</Note>
      <Versions before={test?.versions ?? []} />
    </>
  );
}

function Versions({ before }: { before: readonly Version[] }) {
  const texts = useMessages().testsPage;
  const isWrong = useWrongIn('versions') !== undefined;
  const [count, setCount] = useState(Math.max(before.length, FEWEST));
  // Only the last one comes and goes, so its place is a good key.
  const parts = equalParts(count).map((part, at) => ({ part, at }));
  const place = useRef<HTMLDivElement>(null);
  const shown = useRef(count);
  // The button that was pressed may be gone by now, so the keyboard goes on in the last version.
  useEffect(() => {
    if (shown.current !== count) {
      shown.current = count;
      const names = place.current?.querySelectorAll<HTMLInputElement>('[name="versions.name"]');
      names?.item(count - 1).focus();
    }
  }, [count]);
  // The one that is there now comes first, also from the server.
  return (
    <div ref={place}>
      {parts.map(({ part, at }) => {
        const version = before[at];
        const isSame = count === before.length && version !== undefined;
        return (
          <VersionFields
            key={at}
            place={at}
            version={version}
            count={count}
            share={isSame ? version.share_bps / 100 : part}
          />
        );
      })}
      <WrongInOne />
      {isWrong && <Alert>{texts.wrongShares}</Alert>}
      <Row>
        {count < MOST && (
          <Button
            quiet
            onPress={() => {
              setCount(count + 1);
            }}
          >
            {texts.more}
          </Button>
        )}
        {count > FEWEST && (
          <Button
            quiet
            onPress={() => {
              setCount(count - 1);
            }}
          >
            {texts.fewer}
          </Button>
        )}
      </Row>
    </div>
  );
}

/** The server does not say which version it means, so it is not said at each of them. */
function WrongInOne() {
  const messages = useMessages();
  const texts = messages.testsPage;
  const wrong = [
    [messages.marketingPage.name, useWrongIn('versions.name')],
    [texts.heading, useWrongIn('versions.heading')],
    [texts.text, useWrongIn('versions.text')],
    [texts.button, useWrongIn('versions.button')],
    [texts.link, useWrongIn('versions.link')],
  ] as const;
  return wrong.map(([label, what]) =>
    what === undefined ? null : <Alert key={label}>{texts.inOne(label, what)}</Alert>,
  );
}

function VersionFields({
  place,
  version,
  count,
  share,
}: {
  place: number;
  version: Version | undefined;
  count: number;
  share: number;
}) {
  const messages = useMessages();
  const texts = messages.testsPage;
  const title = place === 0 ? texts.present : texts.other(place + 1);
  return (
    <div role="group" aria-label={title}>
      <FormBody>
        <strong>{title}</strong>
        {place === 0 && <Note>{texts.presentMeans}</Note>}
        <Input
          name="versions.name"
          label={messages.marketingPage.name}
          hint={texts.nameHint}
          value={version?.name ?? title}
        />
        <Input
          // With one more or less, everyone gets an equal part again.
          key={count}
          name="versions.share"
          type="number"
          label={texts.share}
          hint={texts.shareHint}
          value={share}
        />
        <WordsFields words={version?.content} />
      </FormBody>
    </div>
  );
}

function WordsFields({ words }: { words: Version['content'] | undefined }) {
  const texts = useMessages().testsPage;
  return (
    <>
      <Input
        name="versions.heading"
        label={texts.heading}
        hint={texts.headingHint}
        value={words?.heading}
      />
      <TextArea name="versions.text" label={texts.text} value={words?.text} />
      <Input name="versions.button" label={texts.button} value={words?.button} />
      <Input
        name="versions.link"
        label={texts.link}
        hint={texts.linkHint}
        value={words?.link ?? ''}
      />
    </>
  );
}
