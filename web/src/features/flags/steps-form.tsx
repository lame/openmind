import { type ReactNode, useState } from 'react';
import type { ActInput, Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { momentOn, onClock } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { Form, LongTextField, SelectField, TextField, wrongIn } from '../../parts/form.tsx';
import { can, type Me, useMe } from '../../parts/me.ts';
import { usePlatform } from '../../platform/platform.ts';
import type { Environment, Flag } from './values.ts';

export type FlagStep = Schemas['FlagStep'];
type When = 'now' | 'at' | 'asked';

/** Where a setting is changed, and of what. */
export interface Place {
  readonly flag: Flag;
  readonly environment: Environment;
}

/** The server has the same rules, and the last word. */
function waysOf({ flag, environment }: Place, me: Me | null | undefined, isOff: boolean): When[] {
  const isLive = environment === 'live';
  const maySet = isOff || !isLive || (can(me, 'marketing.approve') && !flag.two_people);
  return [...(maySet ? (['now'] as const) : []), ...(isLive ? (['asked'] as const) : []), 'at'];
}

const DAY = 86_400_000;

type PlanInput = ActInput<'/api/v1/flags/plans/create'>;
type Steps = (typed: Typed, at: string) => readonly FlagStep[];

/** Makes the change, or writes it down for later. Whoever could make it alone now approves it as well. */
function useSend({ flag, environment }: Place, way: When | undefined, close: () => void) {
  const { now, timeZone } = usePlatform();
  const setting = useAct('/api/v1/flags/set');
  const planning = useAct('/api/v1/flags/plans/create');
  const approving = useAct('/api/v1/flags/plans/approve');
  const isAlone = can(useMe(), 'marketing.approve') && !flag.two_people;

  async function plan(change: Omit<PlanInput, 'at'>, at: string | null) {
    const outcome = await planning.act({ ...change, at });
    if (outcome.type === 'ok' && at !== null && change.environment === 'live' && isAlone) {
      // If that fails, it waits in the list, with a button to approve it.
      await approving.act({ flag_plan_id: outcome.value.flag_plan_id });
    }
    return outcome;
  }

  async function send(typed: Typed, steps: Steps) {
    const isAt = way === 'at';
    const moment = { day: typed.text('day'), time: typed.text('time') };
    const at = isAt ? momentOn(timeZone, moment) : now().toISOString();
    const change = {
      key: flag.key,
      environment,
      steps: steps(typed, at),
      note: typed.text('note'),
    };
    const { version } = flag[environment];
    const outcome =
      way === 'now'
        ? await setting.act({ ...change, version, flag_version: flag.version })
        : await plan(change, isAt ? at : null);
    if (outcome.type === 'ok') {
      close();
    }
  }
  const { busy, failure } = way === 'now' ? setting : planning;
  return { send, busy, failure };
}

const neededIn = (way: When | undefined): readonly string[] =>
  way === 'at' ? ['day', 'time'] : [];

/** One change of a setting: at once, at a time, or once someone else approved it. */
export function StepsForm({
  place,
  steps,
  submit,
  isOff = false,
  isWhole = false,
  close,
  cancel,
  children,
}: {
  place: Place;
  /** Gets the moment at which the change is made. */
  steps: Steps;
  submit?: string;
  /** Turning a flag off must be quick, so whoever may change it may do that. */
  isOff?: boolean;
  /** It replaces the whole setting, which can't wait: others may change it until then. */
  isWhole?: boolean;
  close: () => void;
  cancel: ReactNode;
  children?: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.flagsPage;
  const { now, timeZone } = usePlatform();
  const me = useMe();
  // Then it is the flag that needs a second person.
  const isAlone = can(me, 'marketing.approve');
  const ways = waysOf(place, me, isOff).filter((way) => !isWhole || way === 'now');
  const [way, setWay] = useState<string>();
  const picked = ways.find((one) => one === way) ?? ways[0];
  // As it was when the form opened, so nobody undoes what they did not see.
  const [seen] = useState(place);
  const [wrong, setWrong] = useState<readonly string[]>([]);
  const soon = onClock(timeZone, new Date(now().getTime() + DAY));
  const { send, ...acting } = useSend(seen, picked, close);
  const failure = wrongIn(wrong.map((field) => ({ field, code: 'wrong_form' })));
  const needed = neededIn(picked);
  if (picked === undefined) {
    return (
      <>
        <p>{isAlone ? texts.notInSteps : texts.onlyApprover}</p>
        {cancel}
      </>
    );
  }
  return (
    <Form
      acting={wrong.length > 0 ? { busy: false, failure } : acting}
      submit={submit ?? messages.save}
      marks={{ at: ['day', 'time'], chosen: ['key'] }}
      needs={() => needed}
      onSend={(typed) => {
        const found = needed.filter((name) => typed.text(name) === '');
        setWrong(found);
        if (found.length === 0) {
          void send(typed, steps);
        }
      }}
      more={cancel}
    >
      {children}
      {ways.length > 1 && (
        <SelectField
          name="when"
          label={texts.when}
          value={picked}
          choices={ways.map((one) => [one, texts.ways[one]])}
          onPick={setWay}
        />
      )}
      {picked === 'at' && (
        <>
          <TextField name="day" type="date" label={texts.day} value={soon.day} />
          <TextField name="time" type="time" label={texts.time} value={soon.time} />
        </>
      )}
      <LongTextField name="note" label={texts.note} hint={texts.noteHint} />
    </Form>
  );
}
