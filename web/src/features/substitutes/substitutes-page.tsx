import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayText, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useOffer } from '../../parts/company.ts';
import { useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Page } from '../../ui/page.tsx';

type Wanted = Schemas['SubstitutionInfo'];

/** The classes that need someone else, and what the reader can say to each. */
export function SubstitutesPage({
  studio: chosen,
  onPick,
}: {
  studio: string | undefined;
  onPick: (studio: string) => void;
}) {
  const texts = useMessages().substitutesPage;
  return (
    <Page title={texts.title}>
      <Note>{texts.what}</Note>
      <OpenStudio chosen={chosen} may={['schedule.view', 'bookings.edit']} onPick={onPick}>
        {({ studio_id }) => <OfStudio key={studio_id} studioId={studio_id} />}
      </OpenStudio>
    </Page>
  );
}

function OfStudio({ studioId }: { studioId: string }) {
  const texts = useMessages().substitutesPage;
  // What was answered leaves the list, so what became of it is said above.
  const [said, setSaid] = useState('');
  return (
    <>
      <p role="status">{said}</p>
      <Shown reading={useRead('/api/v1/substitutes', { studio_id: studioId })}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.nothing}</p>
          ) : (
            <List>
              {items.map((one) => (
                <One key={one.substitution_id} studioId={studioId} one={one} onSaid={setSaid} />
              ))}
            </List>
          )
        }
      </Shown>
    </>
  );
}

interface About {
  readonly studioId: string;
  readonly one: Wanted;
  readonly onSaid: (text: string) => void;
}

const minutesLong = ({ starts_at, ends_at }: Schemas['When']): number =>
  Math.round((Date.parse(ends_at) - Date.parse(starts_at)) / 60_000);

function One(about: About) {
  const messages = useMessages();
  const texts = messages.substitutesPage;
  const { minutes } = messages.schedulePage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const { one } = about;
  const { day, time } = one.when;
  const what = nameOf(one.service_id);
  const when = `${dayText(day, language)}, ${timeText(time, language)}`;
  const thing = `${what}, ${when}`;
  return (
    <Item
      actions={
        <>
          {one.can_answer && <Answers {...about} thing={thing} />}
          {one.can_decide && <Decisions {...about} thing={thing} />}
          {one.can_stop && <Stop {...about} thing={thing} />}
        </>
      }
    >
      <strong>{what}</strong>
      <Note>
        {when} · {minutes(minutesLong(one.when))}
      </Note>
      <Note>{stateOf(one, texts)}</Note>
      {one.note !== '' && <Note>{texts.note(one.note)}</Note>}
      {one.can_stop && <Others one={one} />}
    </Item>
  );
}

type Texts = ReturnType<typeof useMessages>['substitutesPage'];

const stateOf = ({ instructor, taken_by, state }: Wanted, texts: Texts): string =>
  [
    instructor && texts.insteadOf(fullName(instructor)),
    taken_by && texts.saidYes(fullName(taken_by)),
    texts.states[state],
  ]
    .filter(Boolean)
    .join(' · ');

const namesOf = (people: readonly Schemas['Colleague'][]): string =>
  people.map(fullName).join(', ');

function Others({ one: { free, said_no, state } }: { one: Wanted }) {
  const texts = useMessages().substitutesPage;
  return (
    <>
      {state === 'open' && (
        <Note>{free.length === 0 ? texts.nobodyFree : texts.free(namesOf(free))}</Note>
      )}
      {said_no.length > 0 && <Note>{texts.saidNo(namesOf(said_no))}</Note>}
    </>
  );
}

type Named = About & { readonly thing: string };

const inputOf = ({ studioId, one }: About) => ({
  studio_id: studioId,
  substitution_id: one.substitution_id,
});

function Answers({ thing, ...about }: Named) {
  const texts = useMessages().substitutesPage;
  const me = useMe();
  const { one, onSaid } = about;
  const answer = { ...inputOf(about), version: one.version };
  const isMine = one.taken_by != null && one.taken_by.person_id === me?.person_id;
  return (
    <>
      {!isMine && (
        <ActButton
          path="/api/v1/substitutes/answer"
          input={{ ...answer, yes: true }}
          said={texts.sayYes(thing)}
          onDone={({ state }) => {
            onSaid(state === 'found' ? texts.nowYours : texts.nowWaits);
          }}
        >
          {texts.yes}
        </ActButton>
      )}
      <ActButton
        path="/api/v1/substitutes/answer"
        input={{ ...answer, yes: false }}
        said={isMine ? texts.sayTakeBack(thing) : texts.sayNo(thing)}
        onDone={() => {
          onSaid(texts.nowNo);
        }}
      >
        {isMine ? texts.takeBack : texts.no}
      </ActButton>
    </>
  );
}

function Decisions({ thing, ...about }: Named) {
  const texts = useMessages().substitutesPage;
  const { one, onSaid } = about;
  const decision = { ...inputOf(about), version: one.version };
  const name = one.taken_by == null ? '' : fullName(one.taken_by);
  return (
    <>
      <ActButton
        path="/api/v1/substitutes/decide"
        input={{ ...decision, accept: true }}
        said={texts.sayAccept(name, thing)}
        onDone={() => {
          onSaid(texts.nowGiven);
        }}
      >
        {texts.accept(name)}
      </ActButton>
      <ActButton
        path="/api/v1/substitutes/decide"
        input={{ ...decision, accept: false }}
        said={texts.sayRefuse(thing)}
        onDone={() => {
          onSaid(texts.nowOn);
        }}
      >
        {texts.refuse}
      </ActButton>
    </>
  );
}

function Stop({ thing, ...about }: Named) {
  const texts = useMessages().substitutesPage;
  return (
    <ActButton
      path="/api/v1/substitutes/stop"
      input={inputOf(about)}
      said={texts.sayStop(thing)}
      onDone={() => {
        about.onSaid(texts.nowStopped);
      }}
    >
      {texts.stop}
    </ActButton>
  );
}
