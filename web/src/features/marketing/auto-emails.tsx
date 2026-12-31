import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { inLanguage } from '../../domain/copy.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useCompanyLanguages, useOwnLanguage } from '../../parts/company.ts';
import { InLanguages, readCopies } from '../../parts/copy-fields.tsx';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, type Me, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Thumb, Words } from '../../ui/media.tsx';
import { Alert, Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import {
  EmailPictures,
  PictureLacks,
  usePictureLacks,
  useShownPictures,
} from './email-pictures.tsx';
import { type RowForm, Rows } from './rows.tsx';
import { TestEmail } from './test-email.tsx';

type Auto = Schemas['AutoEmailInfo'];
type Gift = Schemas['AutoGift'];

/** What goes to one client by itself, and whether it does. */
export function AutoEmails() {
  const texts = useMessages().autoEmailsPage;
  const [chosen, setChosen] = useState<string>();
  return (
    <Section title={texts.title}>
      <Note>{texts.mean}</Note>
      <OpenStudio chosen={chosen} may={['marketing.edit']} onPick={setChosen}>
        {({ studio_id }) => <OfStudio studio={studio_id} />}
      </OpenStudio>
    </Section>
  );
}

function OfStudio({ studio }: { studio: string }) {
  return (
    <Shown reading={useRead('/api/v1/marketing/auto-emails')}>
      {({ items, can_send, gifts }) => (
        <OwnRows
          items={items.filter(({ studio_id }) => studio_id === studio)}
          canSend={can_send}
          gifts={gifts.filter(({ studio_id }) => studio_id === studio)}
        />
      )}
    </Shown>
  );
}

function OwnRows({
  items,
  canSend,
  gifts,
}: {
  items: readonly Auto[];
  canSend: boolean;
  gifts: readonly Gift[];
}) {
  const texts = useMessages().autoEmailsPage;
  const formsOf = useForms(gifts);
  return (
    <Rows
      rows={items}
      idOf={({ occasion }) => occasion}
      nameOf={({ occasion }) => texts.names[occasion]}
      empty=""
      forms={(email) => formsOf(email, canSend)}
    >
      {(email) => <Facts email={email} />}
    </Rows>
  );
}

function Facts({ email: { occasion, is_on, number, sent, taken } }: { email: Auto }) {
  const texts = useMessages().autoEmailsPage;
  const facts = [
    is_on ? texts.isOn : texts.isOff,
    texts.when[occasion](number),
    sent > 0 && texts.sent(sent),
    taken > 0 && texts.taken(taken),
  ];
  return (
    <>
      {texts.names[occasion]}
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </>
  );
}

type Step = 'look' | 'test' | 'turnOn' | 'turnOff' | 'change';

function stepsOf(
  me: Me | null | undefined,
  { studio_id, is_on, offer }: Auto,
  canSend: boolean,
): readonly Step[] {
  const mayGive = offer == null || canFor(me, 'passes.adjust', studio_id);
  const mayTurnOn = canSend && mayGive && canFor(me, 'marketing.approve', studio_id);
  const steps: Step[] = ['look'];
  if (canSend) {
    steps.push('test');
  }
  if (is_on) {
    steps.push('turnOff');
  } else if (mayTurnOn) {
    steps.push('turnOn');
  }
  steps.push('change');
  return steps;
}

function useForms(
  gifts: readonly Gift[],
): (email: Auto, canSend: boolean) => readonly RowForm<Auto>[] {
  const messages = useMessages();
  const me = useMe();
  const labels = {
    ...messages.autoEmailsPage,
    test: messages.emailsPage.test,
    change: messages.marketingPage.change,
  };
  return (email, canSend) =>
    stepsOf(me, email, canSend).map((step) => {
      const Form = FORMS[step];
      return {
        label: labels[step],
        show: (row, close, cancel) => (
          <Form email={row} gifts={gifts} close={close} cancel={cancel} />
        ),
      };
    });
}

interface Doing {
  readonly email: Auto;
  readonly gifts: readonly Gift[];
  readonly close: () => void;
  readonly cancel: ReactNode;
}

const FORMS: Readonly<Record<Step, (doing: Doing) => ReactNode>> = {
  look: LookAtIt,
  test: TestIt,
  turnOn: TurnOn,
  turnOff: TurnOff,
  change: ChangeIt,
};

function TestIt({ email, close, cancel }: Doing) {
  const lack = useLack(email);
  return (
    <TestEmail
      path="/api/v1/marketing/auto-emails/test"
      input={(language) => ({
        studio_id: email.studio_id,
        occasion: email.occasion,
        language,
      })}
      languages={Object.keys(email.letters)}
      pictures={email.pictures}
      otherLacks={lack === undefined ? [] : [lack]}
      close={close}
      cancel={cancel}
    />
  );
}

function LookAtIt({ email, gifts, close }: Doing) {
  const messages = useMessages();
  return (
    <>
      <AsItIs email={email} gifts={gifts} />
      <Answered email={email} />
      <Row>
        <Button quiet onPress={close}>
          {messages.close}
        </Button>
      </Row>
    </>
  );
}

/** Its words, whom it is for, and how many that would have been. */
function AsItIs({ email, gifts }: Pick<Doing, 'email' | 'gifts'>) {
  const texts = useMessages().autoEmailsPage;
  const { occasion, letters, link, needs_a_yes } = email;
  const [first, ...rest] = useShownPictures(email.pictures);
  return (
    <>
      {Object.entries(letters).map(([language, { subject, text, button, answers }]) => (
        <div key={language} lang={language}>
          <p>
            <strong>{subject}</strong>
          </p>
          {first !== undefined && <Thumb medium={first} />}
          <Words>{text}</Words>
          {rest.map((medium) => (
            <Thumb key={medium.media_id} medium={medium} />
          ))}
          <Words>{link == null ? button : `${button}: ${link}`}</Words>
          {answers.length > 0 && <Words>{answers.map((one) => `◦ ${one}`).join('\n')}</Words>}
        </div>
      ))}
      <Note>{texts.ends}</Note>
      <p>{texts.when[occasion](email.number)}</p>
      <Gives email={email} gifts={gifts} />
      <Note>{needs_a_yes ? texts.needsYes : texts.needsNoNo}</Note>
      <Reach email={email} />
    </>
  );
}

/** What someone can take on the page behind it. */
function Gives({ email: { offer }, gifts }: Pick<Doing, 'email' | 'gifts'>) {
  const texts = useMessages().autoEmailsPage;
  const nameOf = useGiftNames();
  if (offer == null) {
    return null;
  }
  if (offer.type === 'more_days') {
    return <p>{texts.givesDays(offer.days)}</p>;
  }
  const gift = gifts.find(({ product_id }) => product_id === offer.product_id);
  return gift === undefined ? <Alert>{texts.needsGift}</Alert> : <p>{texts.gives(nameOf(gift))}</p>;
}

function useGiftNames(): (gift: Gift) => string {
  const language = useLanguage();
  const own = useOwnLanguage();
  return ({ name }) => inLanguage(name, language, own) ?? '';
}

function Answered({ email: { answered } }: { email: Auto }) {
  const texts = useMessages().autoEmailsPage;
  return (
    answered.length > 0 && (
      <Section title={texts.answered}>
        <List>
          {answered.map(({ answer, count }) => (
            <Item key={answer}>{`${answer}: ${count}`}</Item>
          ))}
        </List>
      </Section>
    )
  );
}

function Reach({ email: { studio_id, occasion } }: { email: Auto }) {
  const texts = useMessages().autoEmailsPage;
  const reading = useRead('/api/v1/marketing/auto-emails/reach', { studio_id, occasion });
  return (
    <Shown reading={reading}>{({ people, emails }) => <p>{texts.reach(people, emails)}</p>}</Shown>
  );
}

/** What it can't go out without. */
function useLack({ occasion, link, offer }: Auto): string | undefined {
  const texts = useMessages().autoEmailsPage;
  const lacksLink = occasion === 'review' && link == null;
  const lacksGift = occasion === 'free_class' && offer == null;
  return (lacksLink && texts.needsLink) || (lacksGift && texts.needsGift) || undefined;
}

function TurnOn({ email, gifts, close, cancel }: Doing) {
  const texts = useMessages().autoEmailsPage;
  const lack = useLack(email);
  const pictureLacks = usePictureLacks(email.pictures);
  if (lack !== undefined || pictureLacks.length > 0) {
    return (
      <>
        {lack !== undefined && <Alert>{lack}</Alert>}
        <PictureLacks lacks={pictureLacks} />
        <Row>{cancel}</Row>
      </>
    );
  }
  return (
    <Turn email={email} isOn close={close} cancel={cancel}>
      <AsItIs email={email} gifts={gifts} />
      <Note>{texts.onNow}</Note>
    </Turn>
  );
}

function TurnOff({ email, close, cancel }: Doing) {
  const texts = useMessages().autoEmailsPage;
  return (
    <Turn email={email} isOn={false} close={close} cancel={cancel}>
      <p>{texts.offNow}</p>
    </Turn>
  );
}

function Turn({
  email: { studio_id, occasion, version },
  isOn,
  close,
  cancel,
  children,
}: Omit<Doing, 'gifts'> & { isOn: boolean; children: ReactNode }) {
  const texts = useMessages().autoEmailsPage;
  return (
    <ActForm
      path="/api/v1/marketing/auto-emails/turn"
      submit={isOn ? texts.turnOn : texts.turnOff}
      read={() => ({ studio_id, occasion, is_on: isOn, version })}
      onDone={close}
      more={cancel}
    >
      {children}
    </ActForm>
  );
}

const PATH = 'letters';
const PARTS = ['subject', 'text', 'button'];
/** The same as in the form for a group. The server has the last word on both. */
const LARGEST = 65_535;

const base = (language: string) => language.split('-')[0];

/** The company's own first. One that differs only by country needs no words of its own. */
function useLanguages(letters: Auto['letters']): readonly string[] {
  const [own, ...others] = useCompanyLanguages();
  const written = Object.keys(letters);
  const bases = [own, ...written].map(base);
  const more = others.filter((language) => !bases.includes(base(language)));
  return [...new Set([own, ...written, ...more])];
}

/** Of each language, all or nothing. The first is needed. */
function missingIn(typed: Typed, languages: readonly string[]): string[] {
  return languages.flatMap((language, at) => {
    const fields = PARTS.map((part) =>
      at === 0 ? `${PATH}.${part}` : `${PATH}.${language}.${part}`,
    );
    const empty = fields.filter((name) => typed.text(name) === '');
    const hasAnswers = typed.text(`${PATH}.${language}.answers`) !== '';
    return at > 0 && !hasAnswers && empty.length === fields.length ? [] : empty;
  });
}

const linesOf = (text: string): string[] =>
  text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');

const asks = ({ occasion }: Auto): boolean =>
  occasion === 'first_visit' || occasion === 'stayed_away';
const isOfPass = ({ occasion }: Auto): boolean =>
  occasion === 'pass_ends_soon' || occasion === 'pass_ends_last';

/** As it was typed. An empty number of days offers none. */
function readOffer(typed: Typed, email: Auto): NonNullable<Auto['offer']> | null {
  if (email.occasion === 'free_class') {
    return { type: 'free_class', product_id: typed.text('offer') };
  }
  return isOfPass(email) && typed.text('offer') !== ''
    ? { type: 'more_days', days: typed.number('offer') }
    : null;
}

/** What may not stay empty. */
function neededIn(typed: Typed, { occasion }: Auto, languages: readonly string[]): string[] {
  const more = { review: ['link'], free_class: ['offer'] } as const;
  const own = occasion === 'review' || occasion === 'free_class' ? more[occasion] : [];
  return ['number', ...own, ...missingIn(typed, languages)];
}

function ChangeIt({ email, gifts, close, cancel }: Doing) {
  const texts = useMessages().autoEmailsPage;
  const { studio_id, occasion, letters, is_on, version } = email;
  const languages = useLanguages(letters);
  const hasLink = occasion === 'review';
  return (
    <ActForm
      path="/api/v1/marketing/auto-emails/change"
      needs={(typed) => neededIn(typed, email, languages)}
      wholes={['number']}
      misfits={(typed) =>
        ['number', ...(isOfPass(email) ? ['offer'] : [])].filter(
          (name) => typed.number(name) > LARGEST,
        )
      }
      read={(typed) => ({
        studio_id,
        occasion,
        version,
        number: typed.number('number'),
        link: hasLink ? typed.text('link') : null,
        letters: readCopies(typed, { path: PATH, languages, title: 'subject' }, (text) => ({
          subject: text('subject'),
          text: text('text'),
          button: text('button'),
          answers: linesOf(text('answers')),
        })),
        offer: readOffer(typed, email),
        pictures: typed.all('pictures'),
      })}
      onDone={close}
      more={cancel}
    >
      {is_on && <Note>{texts.offAfter}</Note>}
      <Fields email={email} gifts={gifts} languages={languages} />
    </ActForm>
  );
}

function OfferField({ email, gifts }: Pick<Doing, 'email' | 'gifts'>) {
  const texts = useMessages().autoEmailsPage;
  const nameOf = useGiftNames();
  const { offer, occasion } = email;
  if (occasion === 'free_class') {
    return (
      <SelectField
        name="offer"
        label={texts.gift}
        hint={texts.giftHint}
        value={offer?.type === 'free_class' ? offer.product_id : ''}
        choices={[
          ['', texts.noGift],
          ...gifts.map((gift) => [gift.product_id, nameOf(gift)] as const),
        ]}
      />
    );
  }
  return (
    isOfPass(email) && (
      <TextField
        name="offer"
        type="number"
        label={texts.moreDays}
        hint={texts.moreDaysHint}
        value={offer?.type === 'more_days' ? offer.days : ''}
      />
    )
  );
}

function Fields({
  email,
  gifts,
  languages,
}: Pick<Doing, 'email' | 'gifts'> & { languages: readonly string[] }) {
  const { occasion, number, least, most, link, letters, pictures } = email;
  const { autoEmailsPage: texts, emailsPage } = useMessages();
  const textHint = isOfPass(email) ? texts.passHint : emailsPage.textHint;
  return (
    <>
      <TextField
        name="number"
        type="number"
        label={texts.numbers[occasion]}
        hint={texts.range(least, most)}
        value={number}
      />
      {occasion === 'review' && (
        <TextField name="link" label={texts.link} hint={texts.linkHint} value={link ?? ''} />
      )}
      <OfferField email={email} gifts={gifts} />
      <InLanguages path={PATH} languages={languages}>
        {({ tag, fields, label }) => (
          <>
            <TextField
              name={`${fields}.subject`}
              label={label(emailsPage.subject)}
              hint={fields === PATH ? undefined : emailsPage.otherHint}
              value={letters[tag]?.subject}
            />
            <LongTextField
              name={`${fields}.text`}
              label={label(emailsPage.text)}
              hint={fields === PATH ? textHint : undefined}
              value={letters[tag]?.text}
            />
            <TextField
              name={`${fields}.button`}
              label={label(texts.button)}
              value={letters[tag]?.button}
            />
            {asks(email) && (
              <LongTextField
                name={`${fields}.answers`}
                label={label(texts.answers)}
                hint={fields === PATH ? texts.answersHint : undefined}
                value={letters[tag]?.answers.join('\n')}
              />
            )}
          </>
        )}
      </InLanguages>
      <EmailPictures pictures={pictures} />
      <Note>{texts.ends}</Note>
    </>
  );
}
