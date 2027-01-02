import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';
import { minutesOf } from '../../domain/day-grid.ts';
import { dayText, placeInWeek } from '../../domain/days.ts';
import { freeOn, type Counts, type FreeBlock, type HoursChange } from '../../domain/free-hours.ts';
import type { OpenLine } from '../../domain/open-hours.ts';
import { clockAt } from '../../domain/moving.ts';
import { monthDayText, spanText } from '../../domain/short-times.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { DAYS } from '../../parts/plan-fields.tsx';
import { ChoicesField, Form, TextField } from '../../parts/form.tsx';
import { found } from '../../parts/use-rules.ts';
import { Button, Note } from '../../ui/page.tsx';
import { type Leaving, SidePanel } from '../../ui/side-panel.tsx';
import type { HoursPlanning } from './hours-grid.tsx';
import { markOf } from './plan-values.ts';
import type { HoursMoving, WriteResult } from './use-hours.ts';

export type HoursOpen =
  | {
      readonly key: number;
      readonly kind: 'block';
      readonly block: FreeBlock;
      readonly opener: HTMLElement | undefined;
    }
  | {
      readonly key: number;
      readonly kind: 'new';
      readonly day: string;
      readonly from: number;
      readonly to: number;
      readonly opener: HTMLElement | undefined;
    };

interface HoursPanelProps {
  readonly name: string;
  readonly open: HoursOpen;
  readonly lines: readonly OpenLine[];
  readonly isRead: boolean;
  readonly busy: boolean;
  readonly today: string;
  readonly moving: HoursMoving;
  readonly planning: HoursPlanning;
  readonly leaving: Leaving;
  readonly onWrite: (change: HoursChange) => Promise<WriteResult>;
  readonly onClose: () => void;
  readonly onFinished: (change: HoursChange, result: WriteResult) => void;
  readonly onMove: () => void;
}

const CLOCK = /^([01]\d|2[0-3]):[0-5]\d$/;

const readFrom = (text: string): number | undefined =>
  CLOCK.test(text) ? minutesOf(text) : undefined;

const readUntil = (text: string): number | undefined => {
  if (!CLOCK.test(text)) {
    return undefined;
  }
  const minute = minutesOf(text);
  return minute === 0 ? 1440 : minute;
};

const untilText = (minute: number): string => (minute === 1440 ? '00:00' : clockAt(minute));

interface CheckInput {
  readonly typed: Typed;
  readonly afterFrom: string;
}

function checkSpan({ typed, afterFrom }: CheckInput) {
  const from = readFrom(typed.text('from'));
  const until = readUntil(typed.text('until'));
  if (from === undefined || until === undefined || until > from) {
    return [];
  }
  return [found('until', 'wrong_form', afterFrom)];
}

interface FormProps {
  readonly day: string;
  readonly from: string;
  readonly until: string;
  readonly onFrom: (text: string) => void;
  readonly onUntil: (text: string) => void;
  readonly counts: Counts;
  readonly onCounts: (counts: Counts) => void;
  readonly isPastDay: boolean;
  readonly texts: Messages['calendarPage'];
  readonly messages: Messages;
  readonly language: string;
  readonly busy: boolean;
  readonly more: ReactNode;
  readonly onSend: (typed: Typed) => void;
}

function HoursForm(props: FormProps) {
  const { texts, messages, language, isPastDay, counts, onCounts } = props;
  const weekday = DAYS[placeInWeek(props.day)];
  const every = weekday === undefined ? '' : messages.bookingPage.every[weekday];
  const only = texts.hours.only(monthDayText(props.day, language));
  return (
    <Form
      acting={{ busy: props.busy, failure: undefined }}
      submit={messages.save}
      needs={() => ['from', 'until']}
      check={(typed) => checkSpan({ typed, afterFrom: texts.hours.afterFrom })}
      onSend={props.onSend}
      more={props.more}
    >
      <p>{dayText(props.day, language)}</p>
      {isPastDay ? (
        <p>{every}</p>
      ) : (
        <ChoicesField
          name="counts"
          kind="one"
          label={texts.hours.counts}
          chosen={[counts]}
          holds
          choices={[
            ['every', every],
            ['only', only],
          ]}
          onPick={(value) => {
            onCounts(value === 'only' ? 'only' : 'every');
          }}
        />
      )}
      <TextField
        name="from"
        type="time"
        label={messages.rulesPage.from}
        value={props.from}
        onType={props.onFrom}
      />
      <TextField
        name="until"
        type="time"
        label={messages.rulesPage.until}
        value={props.until}
        onType={props.onUntil}
      />
      <Note>{texts.hours.note}</Note>
    </Form>
  );
}

function PastOnly(props: {
  readonly day: string;
  readonly from: number;
  readonly to: number;
  readonly text: string;
}) {
  const language = useLanguage();
  const time = spanText(clockAt(props.from), props.to - props.from, language);
  return (
    <>
      <p>{`${dayText(props.day, language)}, ${time}`}</p>
      <Note>{props.text}</Note>
    </>
  );
}

function stillThere(lines: readonly OpenLine[], block: FreeBlock): boolean {
  return freeOn(lines, block.day).some((one) => one.from === block.from && one.to === block.to);
}

function initialValues(
  open: HoursOpen,
  today: string,
): {
  readonly day: string;
  readonly from: number;
  readonly to: number;
  readonly counts: Counts;
  readonly isPastDay: boolean;
  readonly pastOnly: boolean;
} {
  if (open.kind === 'block') {
    const isPastDay = open.block.day < today;
    const pastOnly = open.block.counts === 'only' && isPastDay;
    return {
      day: open.block.day,
      from: open.block.from,
      to: open.block.to,
      counts: isPastDay ? 'every' : open.block.counts,
      isPastDay,
      pastOnly,
    };
  }
  return {
    day: open.day,
    from: open.from,
    to: open.to,
    counts: 'every',
    isPastDay: open.day < today,
    pastOnly: false,
  };
}

interface MoreButtonsProps {
  readonly open: HoursOpen;
  readonly canMove: boolean;
  readonly texts: Messages['calendarPage'];
  readonly messages: Messages;
  readonly leaving: Leaving;
  readonly onClose: () => void;
  readonly onRemove: () => void;
  readonly onMove: () => void;
}

function MoreButtons(props: MoreButtonsProps) {
  const { open, canMove, texts, messages, leaving, onClose, onRemove, onMove } = props;
  return (
    <>
      <Button
        quiet
        onPress={() => {
          leaving.leave(onClose);
        }}
      >
        {messages.cancel}
      </Button>
      {open.kind === 'block' && (
        <Button quiet onPress={onRemove}>
          {texts.hours.notFreeThen}
        </Button>
      )}
      {open.kind === 'block' && canMove && (
        <Button
          quiet
          onPress={() => {
            leaving.leave(onMove);
          }}
        >
          {texts.moving.move}
        </Button>
      )}
    </>
  );
}

function usePanelMark(input: {
  readonly planning: HoursPlanning;
  readonly open: HoursOpen;
  readonly initial: ReturnType<typeof initialValues>;
  readonly fromText: string;
  readonly untilInput: string;
}): void {
  const { planning, open, initial, fromText, untilInput } = input;
  const fromMinute = readFrom(fromText);
  const untilMinute = readUntil(untilInput);
  const mark = useMemo(
    () =>
      markOf({
        date: initial.day,
        time: fromText,
        minutes:
          fromMinute !== undefined && untilMinute !== undefined && untilMinute > fromMinute
            ? untilMinute - fromMinute
            : 0,
        who: null,
        room: null,
        isPrivate: false,
        name: '',
      }),
    [initial.day, fromText, fromMinute, untilMinute],
  );
  const shouldMark =
    !initial.pastOnly &&
    (open.kind === 'new' || fromMinute !== open.block.from || untilMinute !== open.block.to);
  useEffect(() => {
    planning.mark.set(shouldMark ? mark : undefined);
  }, [planning.mark, mark, shouldMark]);
  useEffect(
    () => () => {
      planning.mark.set(undefined);
    },
    [planning.mark],
  );
}

interface Jobs {
  readonly open: HoursOpen;
  readonly write: (change: HoursChange) => Promise<WriteResult>;
  readonly onFinished: (change: HoursChange, result: WriteResult) => void;
  readonly onClose: () => void;
}

function closeAfter(jobs: Jobs, result: WriteResult, change: HoursChange): void {
  if (result.kind === 'ok') {
    jobs.onFinished(change, result);
    return;
  }
  if (result.kind === 'gone') {
    jobs.onClose();
  }
}

interface SaveInput {
  readonly jobs: Jobs;
  readonly day: string;
  readonly isPastDay: boolean;
  readonly counts: Counts;
  readonly from: number | undefined;
  readonly until: number | undefined;
}

async function saveNow(input: SaveInput): Promise<void> {
  const { jobs } = input;
  const open = jobs.open;
  if (input.from === undefined || input.until === undefined || input.until <= input.from) {
    return;
  }
  const picked = input.isPastDay ? 'every' : input.counts;
  if (
    open.kind === 'block' &&
    input.from === open.block.from &&
    input.until === open.block.to &&
    picked === open.block.counts
  ) {
    jobs.onClose();
    return;
  }
  const change: HoursChange = {
    was: open.kind === 'block' ? open.block : undefined,
    now: { day: input.day, from: input.from, to: input.until },
    counts: picked,
  };
  closeAfter(jobs, await jobs.write(change), change);
}

async function removeNow(input: {
  readonly jobs: Jobs;
  readonly block: FreeBlock;
  readonly counts: Counts;
}): Promise<void> {
  const change: HoursChange = { was: input.block, now: undefined, counts: input.counts };
  closeAfter(input.jobs, await input.jobs.write(change), change);
}

/** The panel in which one free block is changed, or new hours are added. */
export function HoursPanel(props: HoursPanelProps) {
  const {
    open,
    today,
    moving,
    planning,
    leaving,
    name,
    lines,
    isRead,
    busy,
    onClose,
    onWrite,
    onFinished,
    onMove,
  } = props;
  const messages = useMessages();
  const language = useLanguage();
  const texts = messages.calendarPage;
  const initial = initialValues(open, today);
  const [fromText, setFromText] = useState(() => untilText(initial.from));
  const [untilInput, setUntilInput] = useState(() => untilText(initial.to));
  const [counts, setCounts] = useState<Counts>(initial.counts);
  const writing = useRef(false);
  usePanelMark({ planning, open, initial, fromText, untilInput });
  const changed = texts.hours.changed;
  useEffect(() => {
    if (open.kind !== 'block' || !isRead || stillThere(lines, open.block)) {
      return;
    }
    if (!writing.current) {
      moving.refusal.set(changed);
      moving.said.set(changed);
    }
    onClose();
  }, [lines, isRead, open, onClose, moving, changed]);
  const title = open.kind === 'block' ? texts.hours.isFree(name) : messages.rulesPage.addHours;
  const blockId = open.kind === 'block' ? `free:${open.block.day}:${open.block.from}` : undefined;
  const canMove = blockId !== undefined && moving.reachAt(blockId) === 'all';
  const writeFromPanel = async (change: HoursChange): Promise<WriteResult> => {
    writing.current = true;
    const result = await onWrite(change);
    if (result.kind !== 'ok') {
      writing.current = false;
    }
    return result;
  };
  const jobs: Jobs = { open, write: writeFromPanel, onFinished, onClose };
  return (
    <SidePanel title={title} closing={messages.close} onClose={onClose} leaving={leaving}>
      {initial.pastOnly ? (
        <PastOnly day={initial.day} from={initial.from} to={initial.to} text={texts.moving.past} />
      ) : (
        <HoursForm
          day={initial.day}
          from={untilText(initial.from)}
          until={untilText(initial.to)}
          onFrom={setFromText}
          onUntil={setUntilInput}
          counts={counts}
          onCounts={setCounts}
          isPastDay={initial.isPastDay}
          texts={texts}
          messages={messages}
          language={language}
          busy={busy}
          more={
            <MoreButtons
              open={open}
              canMove={canMove}
              texts={texts}
              messages={messages}
              leaving={leaving}
              onClose={onClose}
              onRemove={() => {
                if (open.kind === 'block') {
                  void removeNow({
                    jobs,
                    block: open.block,
                    counts: initial.isPastDay ? 'every' : counts,
                  });
                }
              }}
              onMove={onMove}
            />
          }
          onSend={(typed) => {
            void saveNow({
              jobs,
              day: initial.day,
              isPastDay: initial.isPastDay,
              counts,
              from: readFrom(typed.text('from')),
              until: readUntil(typed.text('until')),
            });
          }}
        />
      )}
    </SidePanel>
  );
}
