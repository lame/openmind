import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';
import { useInstructors } from '../../parts/instructors.ts';
import { type Entry, Known } from '../../parts/known.tsx';
import { useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import type { Place } from '../../parts/week-of-studio.tsx';
import { Select } from '../../ui/field.tsx';
import { Button, Item, List, Note, Page, Row, Section, Stack } from '../../ui/page.tsx';
import { ForAnyone, ForWhom } from '../../parts/for-whom.tsx';
import { type FreeTime, FreeTimes } from './free-times.tsx';
import { type Option, useOptionNames } from '../../parts/option-names.ts';
import { AskDialog, TimeDialog } from './private-dialogs.tsx';
import { WhichPlace } from './which-place.tsx';

type Studio = Schemas['StudioInfo'];

/** What the address says: what to book, where, and in which week. */
export interface Wish extends Place {
  readonly option?: string | undefined;
}

interface Going {
  readonly wish: Wish;
  readonly entry: Entry;
  readonly onGo: (wish: Wish) => void;
}

/** A studio may give some although it says that it is for classes. */
const privateFirst = (one: Studio, other: Studio): number =>
  Number(one.style === 'classes') - Number(other.style === 'classes');

/** Books a private session, or asks for one. */
export function PrivatePage(going: Going) {
  const texts = useMessages().bookingPage;
  return (
    <Page title={texts.private}>
      <Shown reading={useRead('/api/v1/studios')}>
        {({ items }) => <AtStudio studios={[...items].sort(privateFirst)} {...going} />}
      </Shown>
    </Page>
  );
}

function AtStudio({ studios, ...going }: Going & { studios: readonly Studio[] }) {
  const messages = useMessages();
  const { wish, onGo } = going;
  const options = useRead('/api/v1/appointments/options');
  const studio = studios.find(({ studio_id }) => studio_id === wish.studio) ?? studios[0];
  if (studio === undefined) {
    return <p>{messages.bookingPage.noOptions}</p>;
  }
  return (
    <>
      {studios.length > 1 && (
        <Select
          key={studio.studio_id}
          name="studio"
          label={messages.schedulePage.studio}
          value={studio.studio_id}
          choices={studios.map((one) => [one.studio_id, one.name])}
          onPick={(id) => {
            onGo({ ...wish, studio: id });
          }}
        />
      )}
      <Shown reading={options}>
        {({ items }) => <Choosing options={items} studio={studio} {...going} />}
      </Shown>
    </>
  );
}

function Choosing({
  options,
  studio,
  ...going
}: Going & { options: readonly Option[]; studio: Studio }) {
  const texts = useMessages().bookingPage;
  const nameOf = useOptionNames();
  const { wish, onGo } = going;
  const option = options.find(({ appointment_option_id }) => appointment_option_id === wish.option);
  if (option === undefined) {
    return (
      <OptionList
        options={options}
        onPick={(id) => {
          onGo({ ...wish, option: id });
        }}
      />
    );
  }
  return (
    <Section title={nameOf(option)}>
      <About option={option} />
      {options.length > 1 && (
        <Row>
          <Button
            quiet
            onPress={() => {
              onGo({ ...wish, option: undefined });
            }}
          >
            {texts.chooseOther}
          </Button>
        </Row>
      )}
      <Stack>
        <ForSomeone option={option} studio={studio} {...going} />
      </Stack>
    </Section>
  );
}

function OptionList({
  options,
  onPick,
}: {
  options: readonly Option[];
  onPick: (id: string) => void;
}) {
  const texts = useMessages().bookingPage;
  const { nameOf } = useOffer();
  const nameOfOption = useOptionNames();
  const services = [...new Set(options.map(({ service_id }) => service_id))];
  if (options.length === 0) {
    return <p>{texts.noOptions}</p>;
  }
  return services.map((service) => (
    <Section key={service} title={nameOf(service)}>
      <List>
        {options
          .filter(({ service_id }) => service_id === service)
          .map((option) => (
            <Item
              key={option.appointment_option_id}
              actions={
                <Button
                  said={`${texts.choose}: ${nameOfOption(option)}`}
                  onPress={() => {
                    onPick(option.appointment_option_id);
                  }}
                >
                  {texts.choose}
                </Button>
              }
            >
              <OptionName option={option} />
              <About option={option} />
            </Item>
          ))}
      </List>
    </Section>
  ));
}

function OptionName({ option }: { option: Option }) {
  const language = useLanguage();
  const own = useOwnLanguage();
  return <strong>{inLanguage(option.copy, language, own)?.name}</strong>;
}

function About({ option }: { option: Option }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const facts = [
    texts.minutes(option.minutes),
    texts.heldAt[option.held_at],
    option.people_max > 1 && texts.upTo(option.people_max),
    option.price != null && moneyText(option.price, option.currency, language),
    option.way === 'ask_first' && texts.onRequest,
  ];
  const summary = inLanguage(option.copy, language, own)?.summary ?? '';
  return (
    <>
      {summary !== '' && <p>{summary}</p>}
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </>
  );
}

interface Chosen extends Going {
  readonly option: Option;
  readonly studio: Studio;
}

/** A visitor sees the times too. Only a visit to someone's place needs to know who asks. */
function ForSomeone(chosen: Chosen) {
  const texts = useMessages().bookingPage;
  const me = useMe();
  const { option, entry } = chosen;
  if (option.held_at === 'client') {
    return (
      <Known entry={entry} why={texts.signIn}>
        {(known) => (
          <ForWhom me={known}>
            {(person) => (
              <WhichPlace key={person} person={person}>
                {(place) => <WithWhom {...chosen} person={person} place={place} />}
              </WhichPlace>
            )}
          </ForWhom>
        )}
      </Known>
    );
  }
  return (
    <ForAnyone me={me ?? null}>
      {(person) => <WithWhom {...chosen} person={person} place={null} />}
    </ForAnyone>
  );
}

interface Asking extends Chosen {
  readonly person: string | null;
  readonly place: string | null;
}

function WithWhom(asking: Asking) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const nameOf = useInstructors();
  const { option } = asking;
  const [instructor, setInstructor] = useState('');
  const chosen = option.instructors.find(({ instructor_id }) => instructor_id === instructor);
  return (
    <>
      {option.instructors.length > 0 && (
        <Select
          name="instructor_id"
          label={texts.withWhom}
          value={instructor}
          choices={[
            ['', texts.anyone],
            ...option.instructors.map(
              ({ instructor_id }) => [instructor_id, nameOf(instructor_id) ?? '…'] as const,
            ),
          ]}
          onPick={setInstructor}
        />
      )}
      {chosen === undefined && option.instructors.some(({ own_price }) => own_price != null) && (
        <Note>{texts.priceDepends}</Note>
      )}
      {chosen?.own_price != null && (
        <Note>{texts.dearer(moneyText(chosen.own_price, option.currency, language))}</Note>
      )}
      <Times {...asking} instructor={instructor || null} />
    </>
  );
}

function Times({
  option,
  studio,
  wish,
  entry,
  onGo,
  person,
  place,
  instructor,
}: Asking & { instructor: string | null }) {
  const texts = useMessages().bookingPage;
  const [picked, setPicked] = useState<FreeTime>();
  const [isAsking, setIsAsking] = useState(false);
  const about = { option, studio, instructor, place, entry };
  const close = () => {
    setPicked(undefined);
    setIsAsking(false);
  };
  return (
    <>
      <FreeTimes
        search={{ studio, option: option.appointment_option_id, instructor, person, place }}
        day={wish.day}
        onDay={(day) => {
          onGo({ ...wish, day });
        }}
        onPick={setPicked}
      />
      <Row>
        <span>{texts.noneFits}</span>
        <Button
          quiet
          onPress={() => {
            setIsAsking(true);
          }}
        >
          {texts.askAnother}
        </Button>
      </Row>
      {picked !== undefined && (
        <TimeDialog {...about} person={person} time={picked} onClose={close} />
      )}
      {isAsking && <AskDialog {...about} person={person} onClose={close} />}
    </>
  );
}
