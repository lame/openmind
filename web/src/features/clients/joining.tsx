import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, OpenForm } from '../../parts/act.tsx';
import { PersonPicker } from '../../parts/person-picker.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';

type Side = Schemas['RecordSide'];
type Compared = Schemas['RecordsCompared'];

/** On the page of a client: finds their other record and joins the two. */
export function JoinWith({ person, onJoined }: { person: string; onJoined: OnJoined }) {
  const texts = useMessages().joiningPage;
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <OpenForm label={texts.begin}>
        {(close, cancel) => (
          <PickOther
            person={person}
            cancel={cancel}
            onJoined={(kept) => {
              close();
              onJoined(kept);
            }}
          />
        )}
      </OpenForm>
    </Section>
  );
}

export type OnJoined = (kept: string) => void;

function PickOther({
  person,
  cancel,
  onJoined,
}: {
  person: string;
  cancel: ReactNode;
  onJoined: OnJoined;
}) {
  const texts = useMessages().joiningPage;
  const [other, setOther] = useState<string>();
  return other === undefined || other === person ? (
    <>
      {other === person && <Note>{texts.itself}</Note>}
      <PersonPicker
        label={texts.find}
        onPick={({ person_id }) => {
          setOther(person_id);
        }}
      />
      <Row>{cancel}</Row>
    </>
  ) : (
    <Compare one={person} two={other} cancel={cancel} onJoined={onJoined} />
  );
}

/** Both beside each other. The first one stays, until someone says that it is the other. */
export function Compare({
  one,
  two,
  cancel,
  onJoined,
}: {
  one: string;
  two: string;
  cancel: ReactNode;
  onJoined: OnJoined;
}) {
  const texts = useMessages().joiningPage;
  const mayJoinAll = can(useMe(), 'passes.adjust');
  const [isSwapped, setIsSwapped] = useState(false);
  const [keep_id, other_id] = isSwapped ? [two, one] : [one, two];
  return (
    <Shown reading={useRead('/api/v1/people/compare', { keep_id, other_id })}>
      {(compared) => (
        <>
          <BothSides compared={compared} />
          <InTheWay obstacles={compared.obstacles} />
          <LostCards compared={compared} />
          {compared.takes_manager && !mayJoinAll && <Note>{texts.forManager}</Note>}
          <Row>
            {compared.obstacles.length === 0 && (mayJoinAll || !compared.takes_manager) && (
              <ActButton
                path="/api/v1/people/join"
                input={{ keep_id, other_id }}
                onDone={() => {
                  onJoined(keep_id);
                }}
              >
                {texts.join}
              </ActButton>
            )}
            <Button
              quiet
              onPress={() => {
                setIsSwapped(!isSwapped);
              }}
            >
              {texts.swap}
            </Button>
            {cancel}
          </Row>
        </>
      )}
    </Shown>
  );
}

/** The one that stays keeps its card only if nobody new gets in to it. */
function LostCards({ compared: { keep, other } }: { compared: Compared }) {
  const texts = useMessages().joiningPage;
  if (keep.has_card && other.signs_in) {
    return <Note>{texts.cardsGo}</Note>;
  }
  return other.has_card ? <Note>{texts.cardGoes}</Note> : null;
}

function InTheWay({ obstacles }: Pick<Compared, 'obstacles'>) {
  const texts = useMessages().joiningPage;
  return obstacles.length === 0 ? (
    <p>{texts.forGood}</p>
  ) : (
    <>
      <p>{texts.inTheWay}</p>
      <List>
        {obstacles.map((obstacle) => (
          <Item key={obstacle}>{texts.obstacles[obstacle]}</Item>
        ))}
      </List>
    </>
  );
}

function BothSides({ compared: { keep, other } }: { compared: Compared }) {
  const { joiningPage: texts, clientsPage } = useMessages();
  const language = useLanguage();
  const facts: readonly (readonly [string, (side: Side) => ReactNode])[] = [
    [texts.name, (side) => `${fullName(side)}${side.archived ? ` (${clientsPage.archived})` : ''}`],
    [texts.born, ({ born_on }) => (born_on == null ? '' : dateText(born_on, language))],
    [texts.contacts, ({ contacts }) => contacts.map(address).join(', ')],
    [texts.since, ({ since }) => dateText(since.slice(0, 10), language)],
    [texts.signsIn, ({ signs_in }) => (signs_in ? texts.yes : texts.no)],
    [texts.coming, ({ coming }) => coming],
    [texts.visits, ({ visits }) => visits],
    [texts.passes, ({ passes }) => passes],
    [texts.memberships, ({ memberships }) => memberships],
    [texts.credit, ({ has_credit }) => (has_credit ? texts.yes : texts.no)],
    [texts.card, ({ has_card }) => (has_card ? texts.yes : texts.no)],
  ];
  return (
    <Table
      heads={[texts.what, texts.stays, texts.goes]}
      rows={facts.map(([name, say]) => ({ id: name, cells: [name, say(keep), say(other)] }))}
    />
  );
}

const address = (contact: Schemas['ContactAddress']): string =>
  contact.type === 'email' ? contact.email : contact.phone;
