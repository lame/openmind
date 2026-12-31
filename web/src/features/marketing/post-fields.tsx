import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { momentOn, type OnClock } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { CodeToTell } from './code-to-tell.tsx';
import { Counts } from './counts.tsx';
import { type Channel, useMedia } from './facts.ts';
import { MediaPicker } from './media-picker.tsx';
import { PlanField } from './plan-field.tsx';
import { LookOfForm } from './post-look.tsx';
import type { Body, Kind } from './said.ts';

type When = Schemas['PostWhen'];

/** What a post says and shows. */
export function PostFields({
  kinds,
  kind,
  body,
  plan,
  channels,
  isNew = false,
}: {
  kinds: readonly Kind[];
  kind: Kind;
  body: Partial<Body>;
  plan: string | null;
  /** Where it can go. Their networks say how long it may be. */
  channels: readonly Channel[];
  /** It is not written yet, so its channels are picked in this form. */
  isNew?: boolean;
}) {
  const texts = useMessages().marketingPage;
  const media = useMedia();
  const [picked, setPicked] = useState<readonly string[]>(body.media ?? []);
  return (
    <>
      <SelectField
        name="kind"
        label={texts.kind}
        value={kind}
        choices={kinds.map((one) => [one, texts.kinds[one]])}
      />
      <LongTextField name="body.text" label={texts.text} value={body.text ?? ''} />
      <Counts channels={channels} isNew={isNew} />
      <CodeToTell />
      <MediaPicker
        name="body.media"
        label={texts.pictures}
        empty={texts.noPictures}
        media={media}
        picked={picked}
        onPick={setPicked}
      />
      <TextField
        name="body.title"
        label={texts.postTitle}
        hint={texts.postTitleHint}
        value={body.title}
      />
      <LongTextField
        name="body.first_comment"
        label={texts.firstComment}
        hint={texts.firstCommentHint}
        value={body.first_comment ?? ''}
      />
      <PlanField chosen={plan} isNew={isNew} />
      <LookOfForm channels={channels} isNew={isNew} media={picked} />
    </>
  );
}

/** `asked`: as it was asked for. `open`: whoever approves it decides. `now`: at once. */
export type WhenChoice = 'now' | 'asked' | 'next_free_time' | 'at' | 'open';

const LONG_AGO = '2000-01-01T00:00:00Z';

/** `null` leaves the time as it was asked for, or to someone else. */
export function readWhen(typed: Typed, zone: string, usual: OnClock): When | null {
  const choice = typed.text('when');
  if (choice === 'next_free_time') {
    return { type: 'next_free_time' };
  }
  if (choice !== 'at') {
    return null;
  }
  const day = typed.text('day') || usual.day;
  const time = typed.text('time') || usual.time;
  // A year typed wrong is sent as a time that is over, so the server marks the field.
  return { type: 'at', at: /^2\d{3}-/.test(day) ? momentOn(zone, { day, time }) : LONG_AGO };
}

export function WhenFields({
  choices,
  usual,
}: {
  /** The first one is picked. */
  choices: readonly WhenChoice[];
  usual: OnClock;
}) {
  const texts = useMessages().marketingPage;
  const [choice, setChoice] = useState<string>(choices[0] ?? 'at');
  return (
    <>
      <SelectField
        name="when"
        label={texts.when}
        value={choice}
        choices={choices.map((one) => [one, texts.whens[one]])}
        onPick={setChoice}
      />
      {choice === 'at' && (
        <>
          <TextField
            name="day"
            type="date"
            label={texts.day}
            hint={texts.dayHint}
            value={usual.day}
          />
          <TextField name="time" type="time" label={texts.time} value={usual.time} />
        </>
      )}
    </>
  );
}
