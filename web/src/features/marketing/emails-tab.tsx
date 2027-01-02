import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { onClock } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useCompanyLanguages } from '../../parts/company.ts';
import { canFor, type Me, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Thumb, Words } from '../../ui/media.tsx';
import { Alert, Button, Note, Row, Section } from '../../ui/page.tsx';
import { AutoEmails } from './auto-emails.tsx';
import { type Email, EmailFields, missingIn, readEmail } from './email-fields.tsx';
import { PictureLacks, usePictureLacks, useShownPictures } from './email-pictures.tsx';
import { useMoment } from './facts.ts';
import { GroupSaid, oddCounts } from './group-fields.tsx';
import { readWhen, WhenFields } from './post-fields.tsx';
import { type RowForm, Rows } from './rows.tsx';
import { TestEmail } from './test-email.tsx';

type Studio = Schemas['StudioInfo'];

export function EmailsTab() {
  return (
    <>
      <ToGroups />
      <AutoEmails />
    </>
  );
}

function ToGroups() {
  const texts = useMessages().emailsPage;
  const places = useRead('/api/v1/places');
  return (
    <Section title={texts.title}>
      <Note>{texts.mean}</Note>
      <Shown reading={places}>
        {({ items }) => <Emails studios={items.map(({ studio }) => studio)} />}
      </Shown>
      <OpenForm label={texts.make}>
        {(close, cancel) => <NewEmail close={close} cancel={cancel} />}
      </OpenForm>
    </Section>
  );
}

function Emails({ studios }: { studios: readonly Studio[] }) {
  const texts = useMessages().emailsPage;
  const formsOf = useForms();
  return (
    <Shown reading={useRead('/api/v1/marketing/campaigns')}>
      {({ items, can_send }) => (
        <>
          {!can_send && <Alert>{texts.cannotSend}</Alert>}
          <Rows
            rows={items}
            idOf={({ campaign_id }) => campaign_id}
            nameOf={({ name }) => name}
            empty={texts.none}
            forms={(email) =>
              formsOf(
                email,
                studios.find(({ studio_id }) => studio_id === email.studio_id),
                can_send,
              )
            }
          >
            {(email) => (
              <Facts
                email={email}
                canSend={can_send}
                studio={studios.find(({ studio_id }) => studio_id === email.studio_id)}
              />
            )}
          </Rows>
        </>
      )}
    </Shown>
  );
}

function Facts({
  email,
  studio,
  canSend,
}: {
  email: Email;
  studio: Studio | undefined;
  canSend: boolean;
}) {
  const texts = useMessages().emailsPage;
  const me = useMe();
  const inWords = useMoment(studio?.time_zone ?? 'UTC');
  const { name, state, send_at, people } = email;
  const facts = [
    texts.states[state],
    studio?.name,
    studio !== undefined && send_at != null && inWords(send_at),
    ...reached(people, texts),
  ];
  return (
    <>
      {name}
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
      {canSend && state === 'draft' && !mayDo(me, 'send', email) && <Note>{texts.sentBy}</Note>}
    </>
  );
}

function reached(people: Email['people'], texts: Messages['emailsPage']): string[] {
  const said = [
    [people.sent, texts.sentTo],
    [people.waiting, texts.waiting],
    [people.skipped, texts.skipped],
    [people.failed, texts.failed],
  ] as const;
  return said.filter(([count]) => count > 0).map(([count, say]) => say(count));
}

type Step = 'look' | 'test' | 'send' | 'move' | 'change' | 'stop';

/** The server has the same list, and the last word. */
const STEPS: Readonly<Record<Email['state'], readonly Step[]>> = {
  draft: ['look', 'test', 'send', 'change', 'stop'],
  scheduled: ['look', 'test', 'move', 'change', 'stop'],
  sending: ['look', 'stop'],
  sent: ['look'],
  cancelled: ['look'],
};
const SENDS: readonly Step[] = ['send', 'move'];
const NEEDS_MAIL: readonly Step[] = [...SENDS, 'test'];

/** An email to every client takes someone who works for the whole company. */
function mayDo(me: Me | null | undefined, step: Step, { audience, studio_id }: Email): boolean {
  const permission = SENDS.includes(step) ? 'marketing.approve' : 'marketing.edit';
  return step === 'look' || canFor(me, permission, audience.of === 'company' ? null : studio_id);
}

function useForms(): (
  email: Email,
  studio: Studio | undefined,
  canSend: boolean,
) => readonly RowForm<Email>[] {
  const messages = useMessages();
  const me = useMe();
  const labels = { ...messages.emailsPage, change: messages.marketingPage.change };
  return (email, studio, canSend) =>
    STEPS[email.state]
      .filter((step) => mayDo(me, step, email) && (canSend || !NEEDS_MAIL.includes(step)))
      .map((step) => {
        const Form = FORMS[step];
        return {
          label: labels[step],
          show: (row, close, cancel) => (
            <Form email={row} zone={studio?.time_zone ?? 'UTC'} close={close} cancel={cancel} />
          ),
        };
      });
}

interface Doing {
  readonly email: Email;
  /** The clock of its studio. */
  readonly zone: string;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

const FORMS: Readonly<Record<Step, (doing: Doing) => ReactNode>> = {
  look: LookAtIt,
  test: TestIt,
  send: SendIt,
  move: SendIt,
  change: ChangeIt,
  stop: StopIt,
};

function TestIt({ email, close, cancel }: Doing) {
  return (
    <TestEmail
      path="/api/v1/marketing/campaigns/test"
      input={(language) => ({ campaign_id: email.campaign_id, language })}
      languages={Object.keys(email.letters)}
      pictures={email.pictures}
      close={close}
      cancel={cancel}
    />
  );
}

/** Each client reads their own, so every language of the company is asked for. */
const useLanguages = (letters: Email['letters']): readonly string[] => [
  ...new Set([...useCompanyLanguages(), ...Object.keys(letters)]),
];

const idOf = ({ campaign_id, version }: Email) => ({ campaign_id, version });

function LookAtIt({ email, close }: Doing) {
  const messages = useMessages();
  const isOpen = email.state === 'draft' || email.state === 'scheduled';
  return (
    <>
      <LettersOf email={email} />
      {mayDo(useMe(), 'change', email) && isOpen && <Reach email={email} />}
      <Row>
        <Button quiet onPress={close}>
          {messages.close}
        </Button>
      </Row>
    </>
  );
}

function LettersOf({ email }: { email: Email }) {
  const texts = useMessages().emailsPage;
  const [first, ...rest] = useShownPictures(email.pictures);
  return (
    <>
      {Object.entries(email.letters).map(([language, { subject, text }]) => (
        <div key={language} lang={language}>
          <p>
            <strong>{subject}</strong>
          </p>
          {first !== undefined && <Thumb medium={first} />}
          <Words>{text}</Words>
          {rest.map((medium) => (
            <Thumb key={medium.media_id} medium={medium} />
          ))}
        </div>
      ))}
      <Note>{texts.ends}</Note>
      <GroupSaid audience={email.audience} />
    </>
  );
}

const useReach = ({ campaign_id }: Email) =>
  useRead('/api/v1/marketing/campaigns/audience', { campaign_id });

function Reach({ email }: { email: Email }) {
  const texts = useMessages().emailsPage;
  const reading = useReach(email);
  return (
    <Shown reading={reading}>
      {({ people, agreed, emails }) => (
        <>
          <p>{texts.reach(people, agreed, emails)}</p>
          {emails === 0 && <Alert>{texts.reachesNobody}</Alert>}
          <Note>{texts.countedThen}</Note>
        </>
      )}
    </Shown>
  );
}

const MARKS = { send_at: ['day'] };

/** What was read for it. Whatever comes later pushes the button away from under the finger. */
function useIsComplete(email: Email): boolean {
  const isCounted = useReach(email).outcome !== undefined;
  const hasMedia = useRead('/api/v1/marketing/media').outcome !== undefined;
  return isCounted && (email.pictures.length === 0 || hasMedia);
}

/** Takes the keyboard along when what it was on made room for this. */
function Arrived({ children }: { children: ReactNode }) {
  const around = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) {
      around.current?.querySelector<HTMLElement>('select, input')?.focus();
    }
  }, []);
  return <div ref={around}>{children}</div>;
}

function SendIt({ email, zone, close, cancel }: Doing) {
  const texts = useMessages().emailsPage;
  const { now } = usePlatform();
  const isDraft = email.state === 'draft';
  const [usual] = useState(() =>
    onClock(zone, email.send_at ?? new Date(now().getTime() + 24 * 60 * 60 * 1000)),
  );
  const isComplete = useIsComplete(email);
  const pictureLacks = usePictureLacks(email.pictures);
  if (pictureLacks.length > 0) {
    return (
      <>
        <PictureLacks lacks={pictureLacks} />
        <Row>{cancel}</Row>
      </>
    );
  }
  if (!isComplete) {
    return (
      <>
        <LettersOf email={email} />
        <Reach email={email} />
        <Row>{cancel}</Row>
      </>
    );
  }
  return (
    <Arrived>
      <ActForm
        path="/api/v1/marketing/campaigns/schedule"
        submit={isDraft ? texts.send : texts.move}
        marks={MARKS}
        read={(typed) => {
          const when = readWhen(typed, zone, usual);
          return { ...idOf(email), send_at: when?.type === 'at' ? when.at : null };
        }}
        onDone={close}
        more={cancel}
      >
        <LettersOf email={email} />
        <Reach email={email} />
        <WhenFields choices={isDraft ? ['now', 'at'] : ['at', 'now']} usual={usual} />
      </ActForm>
    </Arrived>
  );
}

function ChangeIt({ email, close, cancel }: Doing) {
  const texts = useMessages().emailsPage;
  const languages = useLanguages(email.letters);
  return (
    <ActForm
      path="/api/v1/marketing/campaigns/change"
      needs={(typed) => missingIn(typed, languages)}
      misfits={oddCounts}
      read={(typed) => ({ ...idOf(email), ...readEmail(typed, languages) })}
      onDone={close}
      more={cancel}
    >
      {email.state === 'scheduled' && <Note>{texts.asksAgain}</Note>}
      <EmailFields studio={email.studio_id} email={email} languages={languages} />
    </ActForm>
  );
}

function StopIt({ email, close, cancel }: Doing) {
  const texts = useMessages().emailsPage;
  return (
    <ActForm
      path="/api/v1/marketing/campaigns/cancel"
      submit={texts.stop}
      read={() => idOf(email)}
      onDone={close}
      more={cancel}
    >
      <p>{texts.stops}</p>
    </ActForm>
  );
}

function NewEmail({ close, cancel }: { close: () => void; cancel: ReactNode }) {
  const languages = useLanguages({});
  const [chosen, setChosen] = useState<string>();
  return (
    <OpenStudio chosen={chosen} may={['marketing.edit']} onPick={setChosen}>
      {({ studio_id }) => (
        <ActForm
          path="/api/v1/marketing/campaigns/create"
          needs={(typed) => missingIn(typed, languages)}
          misfits={oddCounts}
          read={(typed) => ({ studio_id, ...readEmail(typed, languages) })}
          onDone={close}
          more={cancel}
        >
          <EmailFields studio={studio_id} languages={languages} />
        </ActForm>
      )}
    </OpenStudio>
  );
}
