import {
  type ComponentProps,
  createContext,
  type ReactNode,
  type RefObject,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';
import type { Failure, Schemas } from '../api/client.ts';
import type { ActPath } from '../api/client.ts';
import type { Acting } from '../api/hooks.ts';
import type { Mistake } from '../domain/rules/rules.ts';
import { type Typed, typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import { fill } from '../i18n/fill.ts';
import type { AppLanguage } from '../i18n/language.ts';
import type { Messages } from '../i18n/messages.ts';
import {
  Choices,
  FormBody,
  Heard,
  Input,
  labelOf,
  More,
  Select,
  TextArea,
  Tick,
  toWrong,
  FileInput,
} from '../ui/field.tsx';
import { Alert, Button, Row } from '../ui/page.tsx';
import { isInStep, stepOfWrong } from '../ui/step-of.ts';
import { useKept } from './kept.tsx';
import { type Check, type Marks, nameOf, placesOf, useLive } from './live-check.ts';
import type { Steps } from './steps.tsx';

/** What the server found wrong, by the name of the field. */
const Wrong = createContext<ReadonlyMap<string, string>>(new Map());
type Showing = (name: string) => () => void;
/** Whatever shows what is wrong with a field says so here. */
const Showers = createContext<Showing>(() => () => undefined);
/** The names of the fields that may not stay empty. */
const Needed = createContext<readonly string[]>([]);

export function Failed({ failure }: { failure: Failure | undefined }) {
  const language = useLanguage();
  return failure === undefined ? null : <Alert>{explain(failure, language)}</Alert>;
}

/** The same as the server would say it. */
export const wrongIn = (fields: readonly Schemas['FieldProblem'][]): Failure => ({
  type: 'problem',
  problem: { code: 'wrong_fields', status: 422, reference: '', fields },
});

/** What is wrong with a field, as a sentence for the person. */
export function sayWrong(
  { code, kind, least = 0, most, text: own }: Mistake,
  messages: Messages,
  language: AppLanguage,
): string {
  const texts: Readonly<Record<string, string | undefined>> = messages.fitting;
  const limits = {
    least: least.toLocaleString(language),
    most: (most ?? 0).toLocaleString(language),
  };
  const known = code === 'wrong_form' ? kindOf(kind, least, most) : most === undefined ? '' : code;
  const text = texts[known];
  if (own !== undefined) {
    return own;
  }
  return text === undefined ? messages.wrongFields[code] : fill(text, limits);
}

/** The largest number that a person would call a limit. Above, it is only what a computer holds. */
const LIMIT = 100_000_000;

function kindOf(kind = '', least = 0, most = Infinity): string {
  if (kind !== 'whole') {
    return kind;
  }
  if (most < LIMIT) {
    return 'whole_between';
  }
  return least > 0 ? 'whole_from' : 'whole';
}

type Texts = ReadonlyMap<string, string>;

/** What the server found. Its own names stay, for what shows them without a field. */
function saidByServer(
  failure: Failure | undefined,
  { marks, names }: { marks: Marks; names: readonly string[] },
  messages: Messages,
): Texts {
  const fields = failure?.type === 'problem' ? (failure.problem.fields ?? []) : [];
  return new Map(
    fields.flatMap(({ field, code }) =>
      [...new Set([...placesOf({ field }, names, marks), field])].map(
        (name) => [name, messages.wrongFields[code]] as const,
      ),
    ),
  );
}

/** The names under which something in the form shows what is wrong. */
function useShowing(): [readonly string[], Showing] {
  const [names, setNames] = useState<readonly string[]>([]);
  const show = useCallback((name: string) => {
    setNames((before) => [...before, name]);
    return () => {
      setNames((before) => before.toSpliced(before.indexOf(name), 1));
    };
  }, []);
  return [names, show];
}

/** What was found last, once whoever hears it has heard the field where they are now. */
function useSaidAloud(
  place: RefObject<HTMLFormElement | null>,
  name: string | null,
  wrong: Texts,
): string {
  const text = name === null ? '' : (wrong.get(name) ?? '');
  const [said, setSaid] = useState({ text: '', label: '' });
  useEffect(() => {
    const timer = setTimeout(() => {
      const form = place.current;
      setSaid({
        text,
        label: form === null || name === null ? '' : labelOf(form, name),
      });
    }, HEARD_AFTER);
    return () => {
      clearTimeout(timer);
    };
  }, [place, name, text]);
  return text === '' || said.text !== text ? '' : [said.label, text].filter(Boolean).join(': ');
}
/** So long, in milliseconds, that a screen reader has begun with where they are now. */
const HEARD_AFTER = 500;

/**
 * The names of the fields that may not stay empty. They follow from what the form shows, so it is read
 * again when someone types, and when fields come or go.
 */
function useNeeded(
  needs: ((typed: Typed) => readonly string[]) | undefined,
): [RefObject<HTMLFormElement | null>, readonly string[]] {
  const place = useRef<HTMLFormElement>(null);
  const watch = useCallback((again: () => void) => {
    const form = place.current;
    if (form === null) {
      return () => undefined;
    }
    const watcher = new MutationObserver(again);
    watcher.observe(form, { childList: true, subtree: true });
    form.addEventListener('input', again);
    return () => {
      watcher.disconnect();
      form.removeEventListener('input', again);
    };
  }, []);
  const names = useSyncExternalStore(watch, () =>
    place.current === null ? '' : (needs?.(typed(new FormData(place.current))) ?? []).join('\n'),
  );
  return [place, names.split('\n')];
}

const NOTHING: Check = () => [];

/** An answer can take a while, and whoever went on meanwhile must not be moved. */
const isStillAt = (from: Element): boolean => {
  const at = document.activeElement;
  return at === from || at === document.body;
};

const NO_STEPS: Pick<Steps, 'at' | 'onShow'> = { at: 0, onShow: () => undefined };

/**
 * After a try to send, goes to the first field that something is wrong with. It may be in another
 * step than the one that is open.
 */
function useGoingToWrong(
  place: RefObject<HTMLFormElement | null>,
  isWrong: boolean,
  steps: Steps | undefined,
) {
  // Where the person was when they sent it, until they type on.
  const sentFrom = useRef<Element | null>(null);
  const isOnTheWay = useRef(false);
  const { at, onShow } = steps ?? NO_STEPS;
  useEffect(() => {
    const from = sentFrom.current;
    const form = place.current;
    if (from === null || !isWrong || form === null) {
      return;
    }
    // What had the focus may be hidden since its step was left.
    const mayMove = isOnTheWay.current || isStillAt(from);
    const step = stepOfWrong(form) ?? at;
    isOnTheWay.current = mayMove && step !== at;
    if (isOnTheWay.current) {
      // The field can be reached once its step is open, so this comes here again.
      onShow(step);
      return;
    }
    sentFrom.current = null;
    if (mayMove) {
      toWrong(form);
    }
  });
  return useCallback((from: Element | null) => {
    sentFrom.current = from;
  }, []);
}

/** Sends the form, or goes on with its next step, and what else can be done. */
function FormButtons({
  submit,
  isBusy,
  steps,
  onLater,
  more,
}: {
  submit: string;
  isBusy: boolean;
  steps: Steps | undefined;
  onLater: () => void;
  more: ReactNode;
}) {
  const texts = useMessages().steps;
  return (
    <Row>
      <Button busy={isBusy}>{steps?.isLast === false ? texts.next : submit}</Button>
      {steps !== undefined && !steps.isFree && steps.at > 0 && (
        <Button quiet busy={isBusy} onPress={steps.onBack}>
          {texts.back}
        </Button>
      )}
      {steps?.canWait === true ? (
        <Button quiet busy={isBusy} onPress={onLater}>
          {texts.later}
        </Button>
      ) : (
        more
      )}
    </Row>
  );
}

/** A form that sends one action. Its fields have the names that the server uses. */
export function Form({
  acting,
  submit,
  marks = {},
  needs,
  check = NOTHING,
  onSend,
  onTyped,
  more,
  steps,
  children,
}: {
  acting: Pick<Acting<ActPath>, 'busy' | 'failure'>;
  submit: string;
  /** The fields that stand for one of the server's, where the names differ. */
  marks?: Marks | undefined;
  /** The names of the fields that may not stay empty, with what is typed now. They get a mark. */
  needs?: ((typed: Typed) => readonly string[]) | undefined;
  /** What can't be sent as it is typed now. It is said while someone types, and never sent. */
  check?: Check | undefined;
  onSend: (typed: Typed) => void;
  /** Someone began to change it. */
  onTyped?: (() => void) | undefined;
  /** Other things to do, next to the main button. */
  more?: ReactNode;
  /** Where one is, in a long form that is filled in step by step. */
  steps?: Steps | undefined;
  children: ReactNode;
}) {
  const messages = useMessages();
  const language = useLanguage();
  const [place, needed] = useNeeded(needs);
  const [names, show] = useShowing();
  const live = useLive(place, { check, marks, names });
  const [isStopped, setIsStopped] = useState(false);
  const failure = isStopped ? wrongIn([]) : acting.failure;
  const all = saidByServer(acting.failure, { marks, names }, messages);
  // What was changed since the server said so. Whether it is right now, its next answer tells. A try
  // may end before it is sent, such as for a card that is not complete.
  const [{ since, changed }, setChanged] = useState<{
    since: Failure | undefined;
    changed: readonly string[];
  }>({ since: undefined, changed: [] });
  const isMine = since === acting.failure;
  const isChanged = (field: string) =>
    [field, ...placesOf({ field }, names, marks)].some((name) => isMine && changed.includes(name));
  const told = [...all].filter(([name]) => !isStopped && !isChanged(name));
  const wrong = new Map([
    ...told,
    ...[...live.shown].map(([name, one]) => [name, sayWrong(one, messages, language)] as const),
  ]);
  const isMended = isStopped ? live.shown.size === 0 : all.size > 0 && told.length === 0;
  const heard = useSaidAloud(place, live.latest, wrong);
  const setSentFrom = useGoingToWrong(place, !acting.busy && failure !== undefined, steps);
  const isBusy = acting.busy || steps?.isBusy === true;
  return (
    <form
      ref={place}
      noValidate
      onInput={(event) => {
        onTyped?.();
        setSentFrom(null);
        const name = nameOf(event.target);
        if (name !== null) {
          setChanged({ since: acting.failure, changed: isMine ? [...changed, name] : [name] });
          live.onType(name);
          // Nobody types on in a file that was picked.
          if (event.target instanceof HTMLInputElement && event.target.type === 'file') {
            live.onLeave(name);
          }
        }
      }}
      onSubmit={(event) => {
        event.preventDefault();
        const form = event.currentTarget;
        setSentFrom(document.activeElement);
        const isNext = steps?.isLast === false;
        // What is in the other steps is looked at when all of it is sent.
        const isRight = live.onTry(isNext ? (name) => isInStep(form, steps.at, name) : undefined);
        setIsStopped(!isRight);
        if (isRight && isNext) {
          setSentFrom(null);
          steps.onNext(form);
        } else if (isRight) {
          onSend(typed(new FormData(form)));
        }
      }}
    >
      <Showers value={show}>
        <Wrong value={wrong}>
          <Needed value={needed}>
            <FormBody>{children}</FormBody>
          </Needed>
        </Wrong>
      </Showers>
      <Heard>{heard}</Heard>
      <Failed failure={isMended ? undefined : failure} />
      <FormButtons
        submit={submit}
        isBusy={isBusy}
        steps={steps}
        onLater={() => {
          if (place.current !== null) {
            steps?.onLater(place.current);
          }
        }}
        more={more}
      />
    </form>
  );
}

/** What is wrong with a field, for whatever shows it. */
export function useWrongIn(name: string): string | undefined {
  const show = useContext(Showers);
  useEffect(() => show(name), [show, name]);
  return useContext(Wrong).get(name);
}

/** What the form knows about one of its fields. */
function useStanding({ name, required = false }: { name: string; required?: boolean | undefined }) {
  const needed = useContext(Needed);
  return { wrong: useWrongIn(name), required: required || needed.includes(name) };
}

/** What was typed on another day comes before what would stand there. */
function useTextKept<V>({ name, value }: { name: string; value?: V }) {
  return { value: useKept(name)?.[0] ?? value };
}

/** Fields under a title that opens them, and one that is wrong opens it too. */
export function MoreFields({
  fields,
  ...facts
}: Omit<ComponentProps<typeof More>, 'wrong'> & { fields: readonly string[] }) {
  const wrong = useContext(Wrong);
  return <More {...facts} wrong={fields.some((field) => wrong.has(field)) ? wrong : undefined} />;
}

export const TextField = (facts: ComponentProps<typeof Input>) => (
  <Input {...facts} {...useStanding(facts)} {...useTextKept(facts)} />
);
export const FileField = (facts: ComponentProps<typeof FileInput>) => (
  <FileInput {...facts} {...useStanding(facts)} />
);
export const LongTextField = (facts: ComponentProps<typeof TextArea>) => (
  <TextArea {...facts} {...useStanding(facts)} {...useTextKept(facts)} />
);
export const SelectField = (facts: ComponentProps<typeof Select>) => {
  const kept = useKept(facts.name)?.[0];
  // What was picked may be gone since.
  const isThere = facts.choices.some(([value]) => value === kept);
  return <Select {...facts} {...useStanding(facts)} {...(isThere && { value: kept })} />;
};
export const ChoicesField = (facts: ComponentProps<typeof Choices>) => {
  const chosen = useKept(facts.name) ?? facts.chosen;
  return <Choices {...facts} {...useStanding(facts)} chosen={chosen} />;
};
export const TickField = (facts: ComponentProps<typeof Tick>) => {
  const kept = useKept(facts.name);
  return <Tick {...facts} on={kept === undefined ? facts.on : kept.length > 0} />;
};
