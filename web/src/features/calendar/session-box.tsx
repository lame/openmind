import { type CSSProperties, Fragment } from 'react';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { DraftMark, FewLeft, Waiting } from '../../parts/marks.tsx';
import type { BoxFacts, MarkFacts } from './box-facts.tsx';
import type { Session } from './columns.ts';
import { type Held, type Reach, type Store, useHeldPart } from './held.ts';
import style from './session-box.module.css';
import { toneStyle } from './tone.ts';

export type BoxLayout = 'box' | 'line' | 'wide';

function markText(mark: MarkFacts, messages: Messages): string {
  switch (mark.kind) {
    case 'draft':
      return messages.schedulePage.states.draft;
    case 'waiting':
      return messages.deskPage.waiting(mark.people);
    case 'few':
      return messages.calendarPage.left(mark.places);
  }
}

function MarkOf({ mark }: { mark: MarkFacts }) {
  switch (mark.kind) {
    case 'draft':
      return <DraftMark />;
    case 'waiting':
      return <Waiting people={mark.people} />;
    case 'few':
      return <FewLeft places={mark.places} />;
  }
}

function secondClass(facts: BoxFacts): string | undefined {
  if (facts.teacherTone === 'none') {
    return style['noTeacher'];
  }
  return facts.isOwn ? style['own'] : undefined;
}

function boxClass(facts: BoxFacts, layout: BoxLayout, isOpen: boolean, isLifted: boolean): string {
  const look = [
    style['box'],
    layout === 'wide' ? style['wide'] : undefined,
    layout === 'line' ? style['line'] : undefined,
    facts.isOver ? style['over'] : undefined,
    facts.isPrivate && !facts.isOver ? style['private'] : undefined,
    facts.isDraft ? style['draft'] : undefined,
    facts.isCancelled ? style['cancelled'] : undefined,
    isOpen ? style['open'] : undefined,
    isLifted ? style['lifted'] : undefined,
  ];
  return look.filter((one) => one !== undefined).join(' ');
}

interface Words {
  readonly line1: string;
  readonly who: string;
  readonly extra: readonly string[];
  readonly mark: MarkFacts | undefined;
}

const whoOf = (facts: BoxFacts, layout: BoxLayout): string =>
  layout === 'wide' ? (facts.teacherFull ?? facts.teacher ?? '') : (facts.teacher ?? '');

const extraOf = (facts: BoxFacts, layout: BoxLayout): readonly string[] =>
  (layout === 'wide' ? [facts.room ?? '', facts.fill ?? ''] : [facts.fill ?? '']).filter(
    (one) => one !== '',
  );

function wordsOf(facts: BoxFacts, layout: BoxLayout): Words {
  return {
    line1: `${facts.time} ${facts.name}`,
    who: whoOf(facts, layout),
    extra: extraOf(facts, layout),
    mark: layout === 'line' ? undefined : facts.mark,
  };
}

/** What one sees comes first, as it stands there: whoever speaks to their device says that. */
function labelOf(facts: BoxFacts, words: Words, layout: BoxLayout, messages: Messages): string {
  const mark = words.mark === undefined ? '' : ` ${markText(words.mark, messages)}`;
  const second = `${[words.who, ...words.extra].filter((one) => one !== '').join(' ')}${mark}`;
  const seen = layout === 'line' ? [words.line1] : [words.line1, second.trim()];
  return [...seen, facts.said].filter((one) => one !== '').join(', ');
}

function extraClass(facts: BoxFacts, isClient: boolean): string | undefined {
  return facts.isPrivate && isClient ? style['who'] : style['fixed'];
}

function SecondLine({
  facts,
  who,
  extra,
  mark,
}: {
  readonly facts: BoxFacts;
  readonly who: string;
  readonly extra: readonly string[];
  readonly mark: MarkFacts | undefined;
}) {
  const hasWords = who !== '' || extra.length > 0;
  return (
    <span className={style['second']}>
      {who !== '' && <span className={`${style['who']} ${secondClass(facts) ?? ''}`}>{who}</span>}
      {extra.map((word, place) => (
        <Fragment key={word}>
          {(who !== '' || place > 0) && <span className={style['sep']} />}
          <span className={extraClass(facts, place === extra.length - 1)}> {word}</span>
        </Fragment>
      ))}
      {mark !== undefined && hasWords && ' '}
      {mark !== undefined && (
        <span className={style['fixed']}>
          <MarkOf mark={mark} />
        </span>
      )}
    </span>
  );
}

interface BoxProps {
  readonly session: Session;
  readonly facts: BoxFacts;
  readonly isOpen: boolean;
  readonly onOpen: (id: string) => void;
  readonly layout?: BoxLayout;
  readonly tabIndex?: number | undefined;
  readonly style?: CSSProperties | undefined;
  readonly isLifted?: boolean;
  readonly reach?: Reach | undefined;
}

/** One session, as a button that opens it. */
export function SessionBox({
  session,
  facts,
  isOpen,
  onOpen,
  layout = 'box',
  tabIndex,
  style: place,
  isLifted = false,
  reach,
}: BoxProps) {
  const messages = useMessages();
  const words = wordsOf(facts, layout);
  const tone = toneStyle(facts.color);
  const lifted = reach !== undefined && reach !== 'none' ? reach : undefined;
  return (
    <button
      type="button"
      className={boxClass(facts, layout, isOpen, isLifted)}
      aria-label={labelOf(facts, words, layout, messages)}
      aria-current={isOpen ? 'true' : undefined}
      data-stop={session.session_id}
      data-reach={lifted}
      tabIndex={tabIndex}
      style={{ ...tone, ...place }}
      onClick={() => {
        onOpen(session.session_id);
      }}
    >
      <strong className={style['first']}>{words.line1}</strong>
      {layout !== 'line' && (
        <>
          {' '}
          <SecondLine facts={facts} who={words.who} extra={words.extra} mark={words.mark} />
        </>
      )}
    </button>
  );
}

interface HeldBoxProps extends BoxProps {
  readonly store: Store<Held | undefined>;
}

/** A box that turns pale only while its own session is held. */
export function HeldBox({ store, ...props }: HeldBoxProps) {
  const isLifted = useHeldPart(
    store,
    (held) => held?.session.session_id === props.session.session_id,
  );
  return <SessionBox {...props} isLifted={isLifted} />;
}
