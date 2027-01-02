import { createContext, type ReactNode, useContext, useState } from 'react';
import { type Failure, isPassing } from '../api/client.ts';
import { type Keeping, type Procedure, type Started, useStarted } from '../api/started.ts';
import { momentText } from '../domain/days.ts';
import { type Typed, typedBefore } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import { fill } from '../i18n/fill.ts';
import { usePlatform } from '../platform/platform.ts';
import { Alert, Button, Note, Row } from '../ui/page.tsx';
import { StepList, StepPart } from '../ui/steps.tsx';
import { savingOf } from '../ui/typed-in.ts';
import { answersIn, KeptProvider } from './kept.tsx';

/** What a form has to know to be filled in step by step. */
export interface Steps {
  readonly at: number;
  readonly isLast: boolean;
  /** Each step can be saved by itself, in any order: for a change to something that is there. */
  readonly isFree: boolean;
  readonly isBusy: boolean;
  /** The server has what was typed, so one can stop here. */
  readonly canWait: boolean;
  /** What stood in the form when one went on last. */
  readonly now: Typed | null;
  /** What is typed in this step is right. */
  readonly onNext: (form: HTMLFormElement) => void;
  readonly onBack: () => void;
  /** Keeps it as it is, right or not, and closes it. */
  readonly onLater: (form: HTMLFormElement) => void;
  /** Something is wrong there. */
  readonly onShow: (step: number) => void;
  /** What the key of the last step begins with. */
  readonly finishing: () => Promise<string>;
  /** The server did not take the last step. */
  readonly onRefused: (failure: Failure) => void;
}

interface Place {
  readonly titles: readonly string[];
  readonly at: number;
  readonly isLed: boolean;
}
const Places = createContext<Place>({ titles: [], at: 0, isLed: false });

/** The fields of one step, counted from 0. */
export function Step({ at, children }: { at: number; children: ReactNode }) {
  const texts = useMessages().steps;
  const place = useContext(Places);
  const title = place.titles[at] ?? '';
  return (
    <StepPart
      step={at}
      title={fill(texts.at, { at: at + 1, all: place.titles.length, title })}
      isOpen={place.at === at}
      isLed={place.isLed}
    >
      {children}
    </StepPart>
  );
}

interface Asked {
  readonly titles: readonly string[];
  /** Closes the form around it. */
  readonly onClose: () => void;
  readonly children: (steps: Steps) => ReactNode;
}

/** A change to something that is there. Every step can be opened, and saved by itself. */
export function AnyStep({ titles, children }: Pick<Asked, 'titles' | 'children'>) {
  const texts = useMessages().steps;
  const [{ at, isLed }, setPlace] = useState({ at: 0, isLed: false });
  const steps: Steps = {
    at,
    isLast: true,
    isFree: true,
    isBusy: false,
    canWait: false,
    now: null,
    onNext: nothing,
    onBack: nothing,
    onLater: nothing,
    finishing: () => Promise.resolve(''),
    onRefused: nothing,
    onShow: (step) => {
      setPlace({ at: step, isLed: false });
    },
  };
  return (
    <Places value={{ titles, at, isLed }}>
      <StepList
        label={texts.list}
        titles={titles}
        at={at}
        canOpen={() => true}
        onOpen={(step) => {
          setPlace({ at: step, isLed: true });
        }}
      />
      {children(steps)}
    </Places>
  );
}
const nothing = () => undefined;

/**
 * Something new that takes long. With each step that is done, the server keeps what was typed, for
 * the one who types it: they can stop, and go on another day or on another device. Nobody else sees
 * it, and nothing comes of it before the last step. Without a `procedure` nothing is kept, such as
 * before anyone can sign in.
 */
export function StepByStep({
  procedure,
  about = '',
  ...asked
}: Asked & { procedure?: Procedure; about?: string }) {
  const [round, setRound] = useState(0);
  return (
    <OneRound
      key={round}
      procedure={procedure}
      about={about}
      onAgain={() => {
        setRound((before) => before + 1);
      }}
      {...asked}
    />
  );
}

/** Why the last step is not kept. */
type Trouble = 'elsewhere' | Failure | null;

const troubleOf = (keeping: Keeping): Trouble =>
  keeping === 'kept' || keeping === 'nowhere' ? null : keeping;

/** What was typed elsewhere meanwhile comes first: here it would only be lost later. And what the
 * server does not take now, it does not take with the next step either. */
const mayGoOn = (trouble: Trouble): boolean =>
  trouble === null || (trouble !== 'elsewhere' && isPassing(trouble));

function OneRound({
  procedure,
  about,
  onAgain,
  ...asked
}: Asked & { procedure: Procedure | undefined; about: string; onAgain: () => void }) {
  const messages = useMessages();
  const started = useStarted(procedure, about);
  const { begun, failure } = started;
  if (failure !== undefined) {
    // An empty form would say that nothing was begun.
    return (
      <>
        <Said failure={failure} />
        <Button quiet onPress={onAgain}>
          {messages.tryAgain}
        </Button>
      </>
    );
  }
  if (begun === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  return (
    <KeptProvider value={begun?.answers ?? {}}>
      {begun !== null && (
        <Begun
          at={begun.kept_at}
          onAnew={() => {
            void started.drop().then(onAgain);
          }}
        />
      )}
      <Filling begun={begun} started={started} onAgain={onAgain} {...asked} />
    </KeptProvider>
  );
}

function Begun({ at, onAnew }: { at: string; onAnew: () => void }) {
  const texts = useMessages().steps;
  const when = momentText(at, useLanguage(), usePlatform().timeZone);
  return (
    <Row>
      <Note>{fill(texts.begunOn, { when })}</Note>
      <Button quiet onPress={onAnew}>
        {texts.anew}
      </Button>
    </Row>
  );
}

const firstPlace = (begun: Started | null, all: number, isLed: boolean) => ({
  at: Math.min(begun?.step ?? 1, all) - 1,
  // Reading what was kept took a moment, and the dialog around it had nothing to go to until now.
  isLed,
  now: begun === null ? null : typedBefore(begun.answers),
});

function Filling({
  titles,
  begun,
  started,
  onAgain,
  onClose,
  children,
}: Asked & {
  begun: Started | null;
  started: ReturnType<typeof useStarted>;
  onAgain: () => void;
}) {
  const texts = useMessages().steps;
  const [{ at, isLed, now }, setPlace] = useState(() =>
    firstPlace(begun, titles.length, started.canKeep),
  );
  const [isBusy, setIsBusy] = useState(false);
  const [trouble, setTrouble] = useState<Trouble>(null);

  const keep = async (form: HTMLFormElement, step: number) => {
    const answers = answersIn(form);
    const onSaved = savingOf(form);
    setIsBusy(true);
    const keeping = await started.keep(step + 1, answers);
    setIsBusy(false);
    const now = troubleOf(keeping);
    setTrouble(now);
    if (keeping === 'kept') {
      onSaved();
    }
    return { keeping, canGoOn: mayGoOn(now), now: typedBefore(answers) };
  };
  const steps: Steps = {
    at,
    isLast: at === titles.length - 1,
    isFree: false,
    isBusy,
    canWait: started.isKept && trouble === null,
    now,
    onNext: (form) => {
      void keep(form, at + 1).then(({ canGoOn, now }) => {
        if (canGoOn) {
          setPlace({ at: at + 1, isLed: true, now });
        }
      });
    },
    onLater: (form) => {
      void keep(form, at).then(({ keeping }) => {
        if (keeping === 'kept') {
          onClose();
        }
      });
    },
    onBack: () => {
      setPlace({ at: at - 1, isLed: true, now });
    },
    onShow: (step) => {
      setPlace({ at: step, isLed: false, now });
    },
    finishing: async () => {
      setIsBusy(true);
      const key = await started.finishing();
      setIsBusy(false);
      return key;
    },
    onRefused: (failure) => {
      if (failure.type === 'problem' && failure.problem.code === 'changed_meanwhile') {
        void started.isElsewhere().then((isIt) => {
          setTrouble(isIt ? 'elsewhere' : null);
        });
      }
    },
  };
  return (
    <Places value={{ titles, at, isLed }}>
      <StepList
        label={texts.list}
        titles={titles}
        at={at}
        canOpen={(step) => step < at && !isBusy}
        onOpen={(step) => {
          setPlace({ at: step, isLed: true, now });
        }}
      />
      {children(steps)}
      <div role="status">
        {steps.canWait && <Note>{texts.kept}</Note>}
        {trouble !== null && mayGoOn(trouble) && <Note urgent>{texts.lost}</Note>}
      </div>
      {!mayGoOn(trouble) && <NotKept trouble={trouble} onAgain={onAgain} />}
    </Places>
  );
}

function NotKept({ trouble, onAgain }: { trouble: Trouble; onAgain: () => void }) {
  const texts = useMessages().steps;
  if (trouble !== 'elsewhere') {
    return trouble !== null && <Said failure={trouble} />;
  }
  return (
    <>
      <Alert>{texts.elsewhere}</Alert>
      <Button quiet onPress={onAgain}>
        {texts.newest}
      </Button>
    </>
  );
}

function Said({ failure }: { failure: Failure }) {
  return <Alert>{explain(failure, useLanguage())}</Alert>;
}
