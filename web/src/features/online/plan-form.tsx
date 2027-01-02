import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { dayIn, later, onClock } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { InLanguages, readCopies } from '../../parts/copy-fields.tsx';
import { LongTextField, MoreFields, SelectField, TextField, TickField } from '../../parts/form.tsx';
import { useKept } from '../../parts/kept.tsx';
import { useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useStaff } from '../../parts/staff.ts';
import { Step } from '../../parts/steps.tsx';
import { usePlatform } from '../../platform/platform.ts';
import type { Choice } from '../../ui/field.tsx';
import { Note } from '../../ui/page.tsx';

type Plan = Schemas['LivePlan'];
type Copy = Schemas['LiveCopy'];
export type Kind = Schemas['LiveKind'];
export type LiveEvent = Schemas['OfficeLiveEvent'];

const COPY = 'copy';
/** Those in which the page of the room and its captions work, besides those of the company. */
const SPOKEN = ['en', 'es'];
const USUAL_MINUTES = 60;
const USUAL_SEATS = 100;
const USUAL_STAY = 30;

/** What a plan is about. */
export interface About {
  readonly studio: Studio;
  readonly kind: Kind;
  readonly languages: readonly string[];
  /** It opens at once, and has no other time. */
  readonly isNow: boolean;
  /** The one that is changed. */
  readonly now?: LiveEvent;
}

const readCopy = (typed: Typed, languages: readonly string[]): Record<string, Copy> =>
  readCopies(typed, { path: COPY, languages, title: 'title' }, (text) => ({
    title: text('title'),
    description: text('description'),
    handout: text('handout') || null,
  }));

const readGift = (typed: Typed): Plan['gift'] =>
  typed.isOn('has_gift')
    ? {
        product_id: typed.text('gift.product_id'),
        stays_for: typed.number('gift.stays_for'),
        needs_news: typed.isOn('gift.needs_news'),
        only_new: typed.isOn('gift.only_new'),
      }
    : null;

export function readPlan(typed: Typed, { kind, languages, isNow }: About): Plan {
  return {
    copy: readCopy(typed, languages),
    language: typed.text('language'),
    when: isNow
      ? { type: 'now' }
      : {
          type: 'at',
          day: typed.text('when.day'),
          time: typed.text('when.time'),
          minutes: typed.number('when.minutes'),
        },
    seats: kind === 'webinar' ? typed.number('seats') : null,
    host_id: typed.maybe('host_id'),
    elsewhere: typed.maybe('elsewhere'),
    gift: kind === 'webinar' ? readGift(typed) : null,
  };
}

export const needsOfPlan =
  ({ languages, isNow }: About) =>
  (typed: Typed): string[] => [
    `${COPY}.title`,
    ...languages
      .slice(1)
      .map((tag) => `${COPY}.${tag}`)
      .filter((fields) =>
        ['description', 'handout'].some((name) => typed.text(`${fields}.${name}`) !== ''),
      )
      .map((fields) => `${fields}.title`),
    ...(isNow ? [] : ['when.day', 'when.time']),
    ...(typed.isOn('has_gift') ? ['gift.product_id'] : []),
  ];

/** A field that is not shown is no number either, so these depend on the kind. */
export const wholesOf = ({ kind, isNow }: About): string[] => [
  ...(isNow ? [] : ['when.minutes']),
  ...(kind === 'webinar' ? ['seats'] : []),
];

/** A meeting is short. For a webinar, all of it stands in `Step`s. */
export function PlanFields({ about }: { about: About }): ReactNode {
  const { kind, now, isNow } = about;
  return kind === 'webinar' ? (
    <WebinarFields about={about} />
  ) : (
    <>
      <Words about={about} />
      {!isNow && <WhenFields about={about} />}
      <HostField about={about} />
      <SpokenField about={about} />
      <ElsewhereField now={now?.elsewhere ?? ''} />
    </>
  );
}

function WebinarFields({ about }: { about: About }) {
  const { now } = about;
  return (
    <>
      <Step at={0}>
        <Words about={about} />
      </Step>
      <Step at={1}>
        <WhenFields about={about} />
        <SeatsField seats={now?.seats} />
        <HostField about={about} />
        <SpokenField about={about} />
      </Step>
      <Step at={2}>
        <GiftFields now={now?.gift ?? undefined} />
        <ElsewhereField now={now?.elsewhere ?? ''} />
      </Step>
    </>
  );
}

function SeatsField({ seats }: { seats: number | null | undefined }) {
  const label = useMessages().onlinePage.seatsAsked;
  return <TextField name="seats" type="number" label={label} value={seats ?? USUAL_SEATS} />;
}

function ElsewhereField({ now }: { now: string }) {
  const texts = useMessages().onlinePage;
  return (
    <MoreFields title={texts.more} fields={['elsewhere']} isOpen={now !== ''}>
      <TextField name="elsewhere" label={texts.elsewhere} hint={texts.elsewhereHint} value={now} />
    </MoreFields>
  );
}

function Words({ about: { kind, languages, now, isNow } }: { about: About }) {
  const texts = useMessages().onlinePage;
  const none: Copy = { title: '', description: '', handout: null };
  return (
    <InLanguages path={COPY} languages={languages}>
      {({ tag, fields, label }) => {
        const usual = isNow && fields === COPY ? { ...none, title: texts.meeting } : none;
        const { title, description, handout } = now?.copy[tag] ?? usual;
        return (
          <>
            <TextField name={`${fields}.title`} label={label(texts.name)} value={title} />
            {!isNow && (
              <LongTextField
                name={`${fields}.description`}
                label={label(texts.description)}
                value={description}
              />
            )}
            {kind === 'webinar' && (
              <TextField
                name={`${fields}.handout`}
                label={label(texts.handout)}
                value={handout ?? ''}
              />
            )}
          </>
        );
      }}
    </InLanguages>
  );
}

function WhenFields({ about: { studio, now } }: { about: About }) {
  const texts = useMessages().onlinePage;
  const platform = usePlatform();
  const { time_zone } = studio;
  const at = now && onClock(time_zone, now.starts_at);
  const lasts = now && (Date.parse(now.ends_at) - Date.parse(now.starts_at)) / 60_000;
  return (
    <>
      <TextField
        name="when.day"
        type="date"
        label={texts.day}
        value={at?.day ?? later(dayIn(time_zone, platform.now()), 7)}
      />
      <TextField name="when.time" type="time" label={texts.time} value={at?.time} />
      <TextField
        name="when.minutes"
        type="number"
        label={texts.minutes}
        value={lasts ?? USUAL_MINUTES}
      />
    </>
  );
}

/** Whoever teaches here, whoever plans it, and whoever it is now. */
function HostField({ about: { studio, kind, now } }: { about: About }) {
  const texts = useMessages().onlinePage;
  const me = useMe();
  const { staff } = useStaff(studio.studio_id);
  const all = new Map(staff.map((one) => [one.person_id, fullName(one)]));
  if (me != null) {
    all.set(me.person_id, fullName(me));
  }
  if (now?.host != null) {
    all.set(now.host.person_id, now.host.name);
  }
  const nobody: readonly Choice[] = kind === 'webinar' ? [['', '–']] : [];
  // The names come a moment later than the form, and only then can the right one be picked.
  return (
    <SelectField
      key={all.size}
      name="host_id"
      label={texts.host}
      value={now === undefined ? me?.person_id : (now.host?.person_id ?? '')}
      choices={[...nobody, ...all]}
    />
  );
}

function SpokenField({ about: { languages, now } }: { about: About }) {
  const texts = useMessages().onlinePage;
  const names = new Intl.DisplayNames([useLanguage()], { type: 'language' });
  const all = [...new Set([...(now ? [now.language] : []), ...languages, ...SPOKEN])];
  return (
    <SelectField
      name="language"
      label={texts.spoken}
      hint={texts.spokenHint}
      value={all[0]}
      choices={all.map((tag) => [tag, names.of(tag) ?? tag])}
    />
  );
}

function GiftFields({ now }: { now: Schemas['LiveGift'] | undefined }) {
  const texts = useMessages().onlinePage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const kept = useKept('has_gift');
  const [hasGift, setHasGift] = useState(kept === undefined ? now !== undefined : kept.length > 0);
  const products = useRead('/api/v1/products/office');
  return (
    <>
      <TickField name="has_gift" label={texts.giftAsked} on={hasGift} onTick={setHasGift} />
      {hasGift && (
        <Shown reading={products}>
          {({ items }) => {
            const passes = items.filter(({ terms }) => ['pack', 'drop_in'].includes(terms.type));
            return passes.length === 0 ? (
              <Note>{texts.noPasses}</Note>
            ) : (
              <>
                <SelectField
                  name="gift.product_id"
                  label={texts.giftWhat}
                  value={now?.product_id}
                  choices={passes.map(({ product_id, copy }) => [
                    product_id,
                    inLanguage(copy, language, own)?.name ?? '…',
                  ])}
                />
                <TextField
                  name="gift.stays_for"
                  type="number"
                  label={texts.giftStays}
                  value={now?.stays_for ?? USUAL_STAY}
                />
                <TickField
                  name="gift.needs_news"
                  label={texts.giftNews}
                  on={now?.needs_news ?? false}
                />
                <TickField name="gift.only_new" label={texts.giftNew} on={now?.only_new ?? true} />
              </>
            );
          }}
        </Shown>
      )}
    </>
  );
}
