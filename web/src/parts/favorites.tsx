import { useId, useState } from 'react';
import { flushSync } from 'react-dom';
import { useAct, useRead } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Button, Dialog, Item, List, Note, Row } from '../ui/page.tsx';
import { type Destination, destinationsFor, type Group } from './destinations.ts';
import style from './favorites.module.css';
import { FavoritesRoom } from './favorites-room.tsx';
import { Failed } from './form.tsx';
import { useHas } from './has.ts';
import { can, type Me, useMe } from './me.ts';
import { kept, MOST, moved, pageOf, shownOf, startFor, wholeStart } from './own-favorites.ts';
import { Shown } from './shown.tsx';
import { ToDestination } from './to-destination.tsx';

const SET = '/api/v1/me/favorites/set';
const GROUPS = [
  'desk',
  'schedule',
  'clients',
  'money',
  'marketing',
  'team',
  'settings',
  'mine',
] as const satisfies readonly Group[];

interface Facts {
  /** As the server keeps them. Null for the start of the role. */
  readonly chosen: readonly string[] | null;
  readonly me: Me;
  /** All that the reader may use. */
  readonly may: readonly Destination[];
}

/** What the reader may use, once all of it is known. Before, a favorite would come and go. */
function useMay(): Omit<Facts, 'chosen'> | undefined {
  const me = useMe();
  const has = useHas();
  // Who does not see the schedule is never told of these two.
  const asked = can(me, 'schedule.view') ? [has.private, has.courses] : [];
  const isKnown = [has.videos, ...asked].every((one) => one !== undefined);
  return me == null || !isKnown ? undefined : { me, may: destinationsFor(me, has) };
}

/** The actions and pages that someone uses most, and a way to choose them. For whoever works here. */
export function Favorites() {
  const known = useMay();
  const reading = useRead('/api/v1/me/favorites');
  const { outcome } = reading;
  if (outcome?.type === 'ok' && known !== undefined) {
    return <Chosen {...known} chosen={outcome.value.keys ?? null} />;
  }
  return outcome === undefined || outcome.type === 'ok' ? (
    <FavoritesRoom />
  ) : (
    <Shown reading={reading}>{() => null}</Shown>
  );
}

function Chosen(facts: Facts) {
  const texts = useMessages().favorites;
  const id = useId();
  const [isOpen, setIsOpen] = useState(false);
  const shown = shownOf(facts.chosen ?? startFor(facts.me, facts.may), facts.may);
  return (
    <section aria-labelledby={id} className={style['all']}>
      <div className={style['head']}>
        <h2 id={id}>{texts.title}</h2>
        <Button
          plain
          said={texts.changeThem}
          onPress={() => {
            setIsOpen(true);
          }}
        >
          {texts.change}
        </Button>
      </div>
      {shown.length === 0 ? (
        <Note>{texts.none}</Note>
      ) : (
        <ul role="list" className={style['tiles']}>
          {shown.map((one) => (
            <Tile key={one.key} one={one} />
          ))}
        </ul>
      )}
      {isOpen && (
        <Choose
          {...facts}
          onDone={() => {
            setIsOpen(false);
          }}
        />
      )}
    </section>
  );
}

function Tile({ one }: { one: Destination }) {
  const messages = useMessages();
  const page = pageOf(one);
  return (
    <li className={style[one.kind === 'action' ? 'action' : 'tile']}>
      <ToDestination one={one}>
        {one.name(messages)}
        {page !== undefined && <span className={style['of']}>{page.name(messages)}</span>}
      </ToDestination>
    </li>
  );
}

/** The favorites as someone changes them, from what there was when they began. */
interface Draft {
  /** With what they can't see now. */
  readonly before: readonly string[];
  readonly seen: readonly string[];
  readonly keys: readonly string[];
  /** It goes on with the start of the role, also when that changes one day. */
  readonly isStart: boolean;
}

const draftOf = (before: readonly string[], may: Facts['may'], isStart: boolean): Draft => {
  const seen = shownOf(before, may).map(({ key }) => key);
  return { before, seen, keys: seen, isStart };
};

/** Nothing is kept until they save. */
function useDraft({ chosen, me, may }: Facts) {
  const start = () => draftOf(wholeStart(me, may), may, true);
  const [first] = useState(() => (chosen === null ? start() : draftOf(chosen, may, false)));
  const [draft, setDraft] = useState(first);
  return {
    keys: draft.keys,
    isStart: draft.isStart,
    isChanged: draft.isStart !== first.isStart || draft.keys.join(' ') !== first.keys.join(' '),
    all: kept(draft.before, draft.seen, draft.keys),
    setKeys: (keys: readonly string[]) => {
      setDraft({ ...draft, keys, isStart: false });
    },
    startAgain: () => {
      setDraft(start());
    },
  };
}

/** Does it at once, and keeps the focus: some browsers let go of a button that moves with its line. */
function keepingFocus(change: () => void) {
  const pressed = document.activeElement;
  flushSync(change);
  if (pressed instanceof HTMLElement && pressed.isConnected) {
    pressed.focus({ preventScroll: true });
  }
}

function Choose({ onDone, ...facts }: Facts & { onDone: () => void }) {
  const messages = useMessages();
  const texts = messages.favorites;
  const { keys, isStart, isChanged, all, setKeys, startAgain } = useDraft(facts);
  const [said, setSaid] = useState('');
  const acting = useAct(SET);
  const change = (next: readonly string[], what: string) => {
    keepingFocus(() => {
      setKeys(next);
      setSaid(what);
    });
  };
  const save = async () => {
    const outcome = await acting.act({ keys: isStart ? null : all });
    if (outcome.type === 'ok') {
      onDone();
    }
  };
  return (
    <Dialog title={texts.changeThem} isChanged={isChanged} onClose={onDone}>
      <div className={style['part']}>
        <p role="status" className={style['said']}>
          {said}
        </p>
        <Yours chosen={shownOf(keys, facts.may)} keys={keys} onChange={change} />
        <Row>
          <Button
            quiet
            off={isStart}
            onPress={() => {
              startAgain();
              setSaid(texts.isStart);
            }}
          >
            {texts.startAgain}
          </Button>
        </Row>
        <More
          rest={facts.may.filter(({ key }) => !keys.includes(key))}
          isFull={all.length >= MOST}
          onAdd={(one) => {
            change([...keys, one.key], texts.isAdded(one.name(messages)));
          }}
        />
        <Failed failure={acting.failure} />
        <div className={style['end']}>
          <Row>
            <Button busy={acting.busy} onPress={() => void save()}>
              {messages.save}
            </Button>
            <Button quiet onPress={onDone}>
              {messages.cancel}
            </Button>
          </Row>
        </div>
      </div>
    </Dialog>
  );
}

function Yours({
  chosen,
  keys,
  onChange,
}: {
  chosen: readonly Destination[];
  keys: readonly string[];
  onChange: (next: readonly string[], said: string) => void;
}) {
  const messages = useMessages();
  const texts = messages.favorites;
  return (
    <>
      <h3>{texts.yours}</h3>
      {chosen.length === 0 && <Note>{texts.none}</Note>}
      <List>
        {chosen.map((one, at) => {
          const name = one.name(messages);
          const move = (by: -1 | 1) => () => {
            onChange(moved(keys, one.key, by), texts.isNow(name, at + 1 + by, keys.length));
          };
          return (
            <Item
              key={one.key}
              actions={
                <>
                  <Button quiet off={at === 0} said={`${texts.up}: ${name}`} onPress={move(-1)}>
                    {texts.up}
                  </Button>
                  <Button
                    quiet
                    off={at === chosen.length - 1}
                    said={`${texts.down}: ${name}`}
                    onPress={move(1)}
                  >
                    {texts.down}
                  </Button>
                  <Button
                    quiet
                    said={`${messages.remove}: ${name}`}
                    onPress={() => {
                      onChange(
                        keys.filter((key) => key !== one.key),
                        texts.isRemoved(name),
                      );
                    }}
                  >
                    {messages.remove}
                  </Button>
                </>
              }
            >
              <Named one={one} />
            </Item>
          );
        })}
      </List>
    </>
  );
}

/** What is left to choose, by what it is about. Each part opens by itself, so nobody reads it all. */
function More({
  rest,
  isFull,
  onAdd,
}: {
  rest: readonly Destination[];
  isFull: boolean;
  onAdd: (one: Destination) => void;
}) {
  const messages = useMessages();
  const texts = messages.favorites;
  const parts = GROUPS.map((group) => ({
    group,
    items: rest.filter((one) => one.group === group),
  })).filter(({ items }) => items.length > 0);
  return (
    <>
      <h3>{texts.add}</h3>
      {isFull && <Note>{texts.full(MOST)}</Note>}
      {parts.map(({ group, items }) => (
        <details key={group}>
          <summary>{texts.groups[group]}</summary>
          <List>
            {items.map((one) => (
              <Item
                key={one.key}
                actions={
                  <Button
                    quiet
                    off={isFull}
                    said={`${texts.addThis}: ${one.name(messages)}`}
                    onPress={() => {
                      onAdd(one);
                    }}
                  >
                    {texts.addThis}
                  </Button>
                }
              >
                {one.name(messages)}
              </Item>
            ))}
          </List>
        </details>
      ))}
    </>
  );
}

function Named({ one }: { one: Destination }) {
  const messages = useMessages();
  const page = pageOf(one);
  return (
    <>
      {one.name(messages)}
      {page !== undefined && <div className={style['of']}>{page.name(messages)}</div>}
    </>
  );
}
