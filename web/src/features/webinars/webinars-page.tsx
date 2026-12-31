import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { clockText, onClock, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';

import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Page, Prose, Row, Stack } from '../../ui/page.tsx';

type Webinar = Schemas['WebinarShown'];
type SignUpState = Schemas['SignUpState'];

/** What anyone can sign up for, without an account. */
export function WebinarsPage() {
  const texts = useMessages().webinarsPage;
  return (
    <Page title={texts.title}>
      <Shown reading={useRead('/api/v1/webinars')}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.none}</p>
          ) : (
            <List>
              {items.map((webinar) => (
                <OneWebinar key={webinar.live_event_id} webinar={webinar} />
              ))}
            </List>
          )
        }
      </Shown>
    </Page>
  );
}

function OneWebinar({ webinar }: { webinar: Webinar }) {
  const texts = useMessages().webinarsPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const { copy, is_full, starts_at, language: spoken } = webinar;
  const { title, description } = inLanguage(copy, language, own) ?? { title: '…', description: '' };
  const names = new Intl.DisplayNames([language], { type: 'language' });
  return (
    <Item actions={is_full ? texts.full : <SignUp webinar={webinar} title={title} />}>
      <strong>{title}</strong>
      <p>
        <time dateTime={starts_at}>
          <When webinar={webinar} />
        </time>
      </p>
      <Note>{texts.spoken(names.of(spoken) ?? spoken)}</Note>
      {description !== '' && <Prose>{description}</Prose>}
      <Gift webinar={webinar} />
    </Item>
  );
}

/** By the clock of the studio, and by that of the reader where it shows another time. */
function When({ webinar: { starts_at, ends_at, time_zone } }: { webinar: Webinar }) {
  const texts = useMessages().webinarsPage;
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const from = onClock(time_zone, starts_at);
  const until = onClock(time_zone, ends_at);
  const day = new Intl.DateTimeFormat(language, { dateStyle: 'full', timeZone: time_zone });
  const zone = new Intl.DateTimeFormat(language, { timeZone: time_zone, timeZoneName: 'long' });
  const zoneName = zone
    .formatToParts(new Date(starts_at))
    .find(({ type }) => type === 'timeZoneName')?.value;
  const said = texts.when(
    day.format(new Date(starts_at)),
    timeText(from.time, language),
    timeText(until.time, language),
  );
  const theirs = onClock(timeZone, starts_at);
  const isSame = theirs.day === from.day && theirs.time === from.time;
  return (
    <>
      {said} ({zoneName})
      {!isSame && <> · {texts.yourTime(clockText(timeZone, starts_at, language))}</>}
    </>
  );
}

function Gift({ webinar: { gift, gift_name } }: { webinar: Webinar }) {
  const texts = useMessages().webinarsPage;
  const language = useLanguage();
  const name = inLanguage(gift_name, language, useOwnLanguage());
  return gift == null || name === undefined ? null : (
    <Note>
      {texts.gift(gift.stays_for, name)} {gift.only_new && texts.giftNew}
    </Note>
  );
}

function SignUp({ webinar, title }: { webinar: Webinar; title: string }) {
  const texts = useMessages().webinarsPage;
  const [state, setState] = useState<SignUpState>();
  return (
    <OpenForm label={texts.signUp} said={`${texts.signUp}: ${title}`} title={title}>
      {(_, cancel) =>
        state === undefined ? (
          <SignUpForm webinar={webinar} onDone={setState} cancel={cancel} />
        ) : (
          <Stack>
            <p role="status">{texts.states[state]}</p>
            <Row>{cancel}</Row>
          </Stack>
        )
      }
    </OpenForm>
  );
}

function SignUpForm({
  webinar,
  onDone,
  cancel,
}: {
  webinar: Webinar;
  onDone: (state: SignUpState) => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().webinarsPage;
  const language = useLanguage();
  return (
    <ActForm
      path="/api/v1/webinars/sign-up"
      submit={texts.signUp}
      needs={() => ['given_name', 'email']}
      read={(typed) => ({
        live_event_id: webinar.live_event_id,
        given_name: typed.text('given_name'),
        family_name: typed.text('family_name'),
        email: typed.text('email'),
        language,
        // The very words, so that later it is known what they agreed to.
        news_words: typed.isOn('news') ? texts.news : null,
      })}
      onDone={({ state }) => {
        onDone(state);
      }}
      more={cancel}
    >
      <p>{texts.why}</p>
      <TextField name="given_name" label={texts.givenName} autoComplete="given-name" />
      <TextField name="family_name" label={texts.familyName} autoComplete="family-name" />
      <TextField name="email" type="email" label={texts.email} autoComplete="email" />
      <Tick name="news" label={texts.news} on={false} />
    </ActForm>
  );
}
