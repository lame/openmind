import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { Code, Item, List, Note, Row } from '../../ui/page.tsx';

type SaidThere = Schemas['SaidThere'];
type SaidDifference = Schemas['SaidDifference'];
type SaidSide = Schemas['SaidSide'];
type SaidPass = Schemas['SaidPass'];
type AnswerKeyMade = Schemas['AnswerKeyMade'];
type ClientSide = Extract<SaidSide, { type: 'client' }>;
type PageTexts = ReturnType<typeof useMessages>['practicePage'];
type AnswerWords = PageTexts['answers'];

const noClient: ClientSide = { type: 'client', classes: [], passes: [] };

/** What the studio's website passes on from the old system, next to what we would say. */
export function Answers({
  importId,
  answers,
  timeZone,
}: {
  importId: string;
  answers: SaidThere;
  timeZone: string;
}) {
  const texts = useMessages().practicePage;
  const [made, setMade] = useState<AnswerKeyMade>();
  const [isEnded, setIsEnded] = useState(false);
  const hasKey = made !== undefined || (answers.has_key && !isEnded);
  const keep = (next: AnswerKeyMade) => {
    setMade(next);
    setIsEnded(false);
  };
  const end = () => {
    setMade(undefined);
    setIsEnded(true);
  };
  return (
    <>
      <h3>{texts.answers.title}</h3>
      <Note>{texts.answers.why}</Note>
      {made !== undefined && <Made made={made} />}
      {hasKey ? (
        <Hears
          importId={importId}
          answers={answers}
          timeZone={timeZone}
          showsAddress={made === undefined}
          onMade={keep}
          onEnded={end}
        />
      ) : (
        <Makes importId={importId} onMade={keep} />
      )}
    </>
  );
}

function Made({ made }: { made: AnswerKeyMade }) {
  const texts = useMessages().practicePage.answers;
  return (
    <>
      <Note>{texts.address}</Note>
      <Code>{made.address}</Code>
      <CopyButton text={made.address} label={texts.copyAddress} />
      <p role="status">{texts.keyOnce}</p>
      <Code>{made.key}</Code>
      <CopyButton text={made.key} label={texts.copyKey} />
      <Note>{texts.keyHow}</Note>
    </>
  );
}

function Makes({ importId, onMade }: { importId: string; onMade: (made: AnswerKeyMade) => void }) {
  const texts = useMessages().practicePage.answers;
  return (
    <ActButton path="/api/v1/imports/answer-key" input={{ import_id: importId }} onDone={onMade}>
      {texts.makeKey}
    </ActButton>
  );
}

function Hears({
  importId,
  answers,
  timeZone,
  showsAddress,
  onMade,
  onEnded,
}: {
  importId: string;
  answers: SaidThere;
  timeZone: string;
  showsAddress: boolean;
  onMade: (made: AnswerKeyMade) => void;
  onEnded: () => void;
}) {
  const texts = useMessages().practicePage;
  const at = texts.answers;
  const language = useLanguage();
  const last = answers.last_at;
  return (
    <>
      {showsAddress && (
        <>
          <Note>{at.address}</Note>
          <Code>{answers.address}</Code>
          <CopyButton text={answers.address} label={at.copyAddress} />
        </>
      )}
      <Note>{last == null ? at.noAnswer : at.lastAnswer(momentText(last, language))}</Note>
      {!answers.hears_notices && <Note>{at.noticesFirst}</Note>}
      <Note>{at.classesCompared(answers.places.compared, answers.places.differ)}</Note>
      <Note>{at.clientsCompared(answers.clients.compared, answers.clients.differ)}</Note>
      {answers.skipped > 0 && <Note>{at.skipped(answers.skipped)}</Note>}
      {answers.unknown > 0 && <Note>{at.unknown(answers.unknown)}</Note>}
      <Row>
        <NewKey importId={importId} onMade={onMade} />
        <EndKey importId={importId} onEnded={onEnded} />
      </Row>
      {answers.differences.length > 0 && (
        <List>
          {answers.differences.map((one) => (
            <OneAnswer key={keyOf(one)} one={one} timeZone={timeZone} />
          ))}
        </List>
      )}
    </>
  );
}

function NewKey({ importId, onMade }: { importId: string; onMade: (made: AnswerKeyMade) => void }) {
  const texts = useMessages().practicePage.answers;
  return (
    <OpenForm label={texts.makeNew}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/answer-key"
          submit={texts.makeNew}
          read={() => ({ import_id: importId })}
          onDone={(next) => {
            onMade(next);
            close();
          }}
          more={cancel}
        >
          <Note>{texts.makeNewWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function EndKey({ importId, onEnded }: { importId: string; onEnded: () => void }) {
  const texts = useMessages().practicePage.answers;
  return (
    <OpenForm label={texts.endKey}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/answer-key/end"
          submit={texts.endKey}
          read={() => ({ import_id: importId })}
          onDone={() => {
            onEnded();
            close();
          }}
          more={cancel}
        >
          <Note>{texts.endKeyWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function keyOf(one: SaidDifference): string {
  const { about } = one;
  return about.type === 'class'
    ? `class-${about.name}-${about.starts_at}`
    : `client-${about.person_id}`;
}

function OneAnswer({ one, timeZone }: { one: SaidDifference; timeZone: string }) {
  const texts = useMessages().practicePage;
  const language = useLanguage();
  const when = (at: string): string => momentText(at, language, timeZone);
  return (
    <Item>
      {aboutText(one.about, when, texts)} · {texts.answers.since(when(one.since))}
      <Note>
        {texts.theirs}: {sideText(one.theirs, one.ours, texts)}
      </Note>
      <Note>
        {texts.ours}: {sideText(one.ours, one.theirs, texts)}
      </Note>
    </Item>
  );
}

function aboutText(
  about: Schemas['SaidAbout'],
  when: (at: string) => string,
  texts: PageTexts,
): string {
  switch (about.type) {
    case 'class':
      return texts.forClass(about.name, when(about.starts_at));
    case 'client':
      return about.person_name;
  }
}

function sideText(side: SaidSide, other: SaidSide, texts: PageTexts): string {
  if (side.type === 'places') {
    return texts.answers.placesLeft(side.left);
  }
  const otherClient = other.type === 'client' ? other : noClient;
  const items = sideItems(side, otherClient, texts);
  return items.length === 0 ? texts.answers.nothing : items.join(', ');
}

function sideItems(side: ClientSide, other: ClientSide, texts: PageTexts): readonly string[] {
  const classes = onlyClasses(side.classes, other.classes).map((id) =>
    texts.answers.classNumber(id),
  );
  const passes = differingPasses(side.passes, passMap(other.passes)).map((one) =>
    passText(one, texts.answers),
  );
  return [...classes, ...passes];
}

function onlyClasses(mine: readonly string[], theirs: readonly string[]): readonly string[] {
  const all = new Set(theirs);
  return mine.filter((id) => !all.has(id));
}

function leftOf(one: SaidPass): number | null {
  return one.left ?? null;
}

function passMap(passes: readonly SaidPass[]): ReadonlyMap<string, number | null> {
  const map = new Map<string, number | null>();
  for (const one of passes) {
    map.set(one.pass_id, leftOf(one));
  }
  return map;
}

function differingPasses(
  mine: readonly SaidPass[],
  theirs: ReadonlyMap<string, number | null>,
): readonly SaidPass[] {
  return mine.filter((one) => {
    const there = theirs.get(one.pass_id);
    return there === undefined || there !== leftOf(one);
  });
}

function passText(one: SaidPass, texts: AnswerWords): string {
  const visits = leftOf(one);
  return visits == null ? texts.passWithoutLimit(one.pass_id) : texts.passLeft(one.pass_id, visits);
}
