import { type ReactNode, useEffect, useRef, useState } from 'react';
import { hold, type Rule } from '../domain/rules/rules.ts';
import { type Typed, typed } from '../domain/typed.ts';
import { useLive } from '../parts/live-check.ts';
import { Heard, Input, toWrong } from '../ui/field.tsx';
import { Alert, Button, Note, Row, Stack } from '../ui/page.tsx';
import { AfterRoom } from './after.tsx';
import style from './live.module.css';
import { leftText } from './link.ts';
import { useHeld } from './part.ts';
import { Coming, Plain, useTitle } from './plain.tsx';
import {
  type BeforeRoom,
  type Dead,
  type EventInfo,
  HOUR,
  type View,
  type Visit,
} from './visit.ts';
import { useSpoken } from './words.ts';

/** Every few seconds is enough for a countdown in minutes. */
const TICK = 5_000;

/** What the page shows before and after the room. */
export function Screens({ visit }: { visit: Visit }) {
  const view = useHeld(visit.view);
  if (isBefore(view)) {
    return <Before visit={visit} view={view} />;
  }
  if (isDead(view)) {
    return <DeadEnd visit={visit} view={view} />;
  }
  switch (view.at) {
    case 'room':
      return null;
    case 'opening':
    case 'busy':
      return <InAMoment isBusy={view.at === 'busy'} />;
    case 'stop':
      return <StopAsk visit={visit} />;
    case 'stopped':
      return <Stopped visit={visit} />;
    case 'after':
      return <AfterRoom visit={visit} view={view} />;
  }
}

const isBefore = (view: View): view is BeforeRoom => ['waiting', 'name', 'door'].includes(view.at);
const isDead = (view: View): view is Dead =>
  ['no-link', 'problem', 'gone', 'called-off', 'elsewhere'].includes(view.at);

function InAMoment({ isBusy }: { isBusy: boolean }) {
  const { page } = useSpoken().texts;
  return (
    <Plain title={isBusy ? page.busy : page.opening} isNews>
      {isBusy && <p>{page.busyMore}</p>}
    </Plain>
  );
}

function Before({ visit, view }: { visit: Visit; view: BeforeRoom }) {
  switch (view.at) {
    case 'waiting':
      return <Waiting visit={visit} event={view.event} isShared={view.isShared} />;
    case 'name':
      return <NameForm visit={visit} event={view.event} isRefused={view.isRefused} />;
    case 'door':
      return <Door event={view.event} open={view.open} />;
  }
}

/** Where this page has nothing more to do by itself. */
function DeadEnd({ visit, view }: { visit: Visit; view: Dead }) {
  const { page } = useSpoken().texts;
  switch (view.at) {
    case 'no-link':
      return (
        <Plain title={page.noLink}>
          <p>{page.noLinkMore}</p>
          <Coming />
        </Plain>
      );
    case 'problem':
      return (
        <Plain title={page.problem} isNews>
          <p>{page.problemMore}</p>
          <Row>
            <Button onPress={visit.enter}>{page.again}</Button>
          </Row>
        </Plain>
      );
    case 'gone':
      return (
        <Plain title={page.gone}>
          <p>{page.goneMore}</p>
          <Coming />
        </Plain>
      );
    case 'called-off':
      return (
        <Plain title={page.calledOff} isNews>
          <p>{page.calledOffMore}</p>
        </Plain>
      );
    case 'elsewhere':
      return (
        <Plain title={page.elsewhere} isNews>
          <p>{page.elsewhereMore}</p>
          <p>
            <a href={view.address} rel="noreferrer">
              {page.elsewhereOpen}
            </a>
          </p>
        </Plain>
      );
  }
}

function useTick(): void {
  const [, setCount] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => {
      setCount((count) => count + 1);
    }, TICK);
    return () => {
      clearInterval(timer);
    };
  }, []);
}

function Waiting({
  visit,
  event,
  isShared,
}: {
  visit: Visit;
  event: EventInfo;
  isShared: boolean;
}) {
  const { language, texts } = useSpoken();
  const { page } = texts;
  const title = useTitle(event);
  useTick();
  const { starts_at, opens_at } = event;
  const now = visit.now();
  const left = Date.parse(starts_at) - now;
  const isSoon = Date.parse(opens_at) - now <= HOUR;
  const opens = new Date(opens_at);
  const day = new Intl.DateTimeFormat(language, { weekday: 'long', month: 'long', day: 'numeric' });
  const time = new Intl.DateTimeFormat(language, { timeStyle: 'short' });
  const whole = new Intl.DateTimeFormat(language, {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    timeZoneName: 'short',
  });
  return (
    <Plain title={title}>
      <p>
        <time dateTime={starts_at}>{whole.format(new Date(starts_at))}</time>
      </p>
      <p className={style['left']}>
        {page.startsIn} <strong>{leftText(left, language)}</strong>
      </p>
      {isSoon ? (
        <>
          <p>{page.soon}</p>
          <p>{page.devicesOff}</p>
        </>
      ) : (
        <p>
          {page.early(day.format(opens), time.format(opens))}
          {/* Later than this the last one may be on its way or gone. */}
          {!isShared && left > 3 * HOUR && ` ${page.reminder}`}
        </p>
      )}
      {!isShared && <CannotCome visit={visit} isQuiet label={page.cannotCome} isSo />}
    </Plain>
  );
}

/** Says that they can't come, or that they can after all. */
function CannotCome({
  visit,
  label,
  isSo,
  isQuiet = false,
  children,
}: {
  visit: Visit;
  label: string;
  isSo: boolean;
  isQuiet?: boolean;
  children?: ReactNode;
}) {
  const { page } = useSpoken().texts;
  const [state, setState] = useState<'busy' | 'failed'>();
  return (
    <>
      <Row>
        <Button
          quiet={isQuiet}
          busy={state === 'busy'}
          onPress={() => {
            setState('busy');
            void visit.cannotCome(isSo).then((worked) => {
              setState(worked ? undefined : 'failed');
            });
          }}
        >
          {label}
        </Button>
        {children}
      </Row>
      {state === 'failed' && <Alert>{page.wrong}</Alert>}
    </>
  );
}

function StopAsk({ visit }: { visit: Visit }) {
  const { page } = useSpoken().texts;
  return (
    <Plain title={page.stopAsk}>
      <p>{page.stopMore}</p>
      <CannotCome visit={visit} label={page.cannotCome} isSo>
        <Button quiet onPress={visit.keepPlace}>
          {page.stopKeep}
        </Button>
      </CannotCome>
    </Plain>
  );
}

function Stopped({ visit }: { visit: Visit }) {
  const { page } = useSpoken().texts;
  return (
    <Plain title={page.stopped} isNews>
      <p>{page.stoppedMore}</p>
      <CannotCome visit={visit} isQuiet label={page.stoppedUndo} isSo={false} />
    </Plain>
  );
}

/** One button. The press also lets a phone play the sound. */
function Door({ event, open }: { event: EventInfo; open: () => void }) {
  const { page } = useSpoken().texts;
  const title = useTitle(event);
  return (
    <Plain title={title} isNews>
      <p>{page.devicesOff}</p>
      <Row>
        <Button onPress={open}>{page.join}</Button>
      </Row>
    </Plain>
  );
}

/** The same as the server takes. */
const MOST_LETTERS = 40;
const NAME_RULE: Rule = {
  is: 'fields',
  of: { name: { is: 'line', least: 1, most: MOST_LETTERS } },
};
const NO_KINDS = { kinds: {}, shared: {}, paths: {} };
const NAME = {
  marks: {},
  names: ['name'],
  check: (typed: Typed) => hold(NO_KINDS, NAME_RULE, { name: typed.text('name') }),
};

/** A meeting has one link for everyone, so each person says who they are. */
function NameForm({
  visit,
  event,
  isRefused,
}: {
  visit: Visit;
  event: EventInfo;
  isRefused: boolean;
}) {
  const { page } = useSpoken().texts;
  const title = useTitle(event);
  const place = useRef<HTMLFormElement>(null);
  const live = useLive(place, NAME);
  const [isChanged, setIsChanged] = useState(false);
  const code = live.shown.get('name')?.code;
  const known = code === 'missing' ? page.nameNeeded : page.nameWrong;
  const wrong = code !== undefined || (isRefused && !isChanged) ? known : undefined;
  return (
    <Plain title={title}>
      <form
        ref={place}
        noValidate
        onInput={() => {
          setIsChanged(true);
          live.onType('name');
        }}
        onSubmit={(submitted) => {
          submitted.preventDefault();
          setIsChanged(false);
          if (live.onTry()) {
            visit.sayName(typed(new FormData(submitted.currentTarget)).text('name'));
          } else {
            toWrong(submitted.currentTarget);
          }
        }}
      >
        <Stack>
          <Input
            name="name"
            label={page.name}
            hint={page.nameHint}
            wrong={wrong}
            autoComplete="name"
            required
          />
          <Note>{page.devicesOff}</Note>
          <Row>
            <Button>{page.join}</Button>
          </Row>
          <Heard>{live.latest === null ? '' : (wrong ?? '')}</Heard>
        </Stack>
      </form>
    </Plain>
  );
}
