import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { type ActInput, type Failure, isPassing, type Schemas } from './client.ts';
import { useApi } from './context.ts';

export type Procedure = Schemas['Procedure'];
export type Started = Schemas['StartedForm'];
export type Answers = Started['answers'];

/**
 * Kept, or not: it went on on another device, or it is a form that is not kept at all, or what the
 * server said.
 */
export type Keeping = 'kept' | 'elsewhere' | 'nowhere' | Failure;

const PATH = '/api/v1/started';
const KEEP = '/api/v1/started/keep';

export interface StartedForm {
  /** What was there when the form opened. `undefined` until that is known. */
  readonly begun: Started | null | undefined;
  /** Why nobody knows what was there. */
  readonly failure: Failure | undefined;
  /** Whether it is a form that is kept. */
  readonly canKeep: boolean;
  /** Whether the server has any of it. */
  readonly isKept: boolean;
  readonly keep: (step: number, answers: Answers) => Promise<Keeping>;
  /** What the key of the last step begins with, so that the server ends the form together with it. */
  readonly finishing: () => Promise<string>;
  /** Whether it went on elsewhere, or was finished there. */
  readonly isElsewhere: () => Promise<boolean>;
  readonly drop: () => Promise<void>;
}

interface Kept {
  version: number;
  /** What was sent into a lost connection. It may have arrived. */
  unanswered: { readonly input: ActInput<typeof KEEP>; readonly key: string } | null;
}

interface Opened {
  readonly begun: Started | null | undefined;
  readonly failure?: Failure;
}

const keyFor = (procedure: Procedure | undefined, about: string, version: number): string =>
  procedure === undefined || version === 0
    ? ''
    : `finish:${procedure}:${String(version)}:${about}:`;

/** What is there when the form opens, and what this page knows of it since. */
function useOpened(procedure: Procedure | undefined, about: string) {
  const api = useApi();
  const [opened, setOpened] = useState<Opened>({
    begun: procedure === undefined ? null : undefined,
  });
  const [isKept, setIsKept] = useState(false);
  const kept = useRef<Kept>({ version: 0, unanswered: null });
  useEffect(() => {
    let isHere = true;
    const open = async (one: Procedure) => {
      // Never one that was read before: it may have gone on on another device since.
      const found = await ownOf(api, one, about);
      if (isHere) {
        kept.current = { version: found.begun?.version ?? 0, unanswered: null };
        setIsKept((found.begun ?? null) !== null);
        setOpened(found);
      }
    };
    if (procedure !== undefined) {
      void open(procedure);
    }
    return () => {
      isHere = false;
    };
  }, [api, procedure, about]);
  return { opened, isKept, setIsKept, kept };
}

/**
 * A long form that the server keeps for the one who fills it in. Unlike with other actions, the
 * screen is not read again after it: only the list of what was begun is.
 */
export function useStarted(procedure: Procedure | undefined, about: string): StartedForm {
  const api = useApi();
  const queries = useQueryClient();
  const { opened, isKept, setIsKept, kept } = useOpened(procedure, about);
  const listAgain = () => queries.invalidateQueries({ queryKey: [PATH] });
  const send = async (one: NonNullable<Kept['unanswered']>): Promise<Keeping> => {
    const outcome = await api.act(KEEP, one.input, one.key);
    if (outcome.type === 'ok') {
      kept.current = { version: outcome.value.version, unanswered: null };
      setIsKept(true);
      void listAgain();
      return 'kept';
    }
    if (isPassing(outcome)) {
      kept.current.unanswered = one;
      return outcome;
    }
    const isOlder = outcome.type === 'problem' && outcome.problem.code === 'changed_meanwhile';
    return isOlder ? 'elsewhere' : outcome;
  };
  /** With its own key, the server answers what it did then, or does it now. */
  const settle = async (): Promise<Keeping> => {
    const { unanswered } = kept.current;
    return unanswered === null ? 'kept' : send(unanswered);
  };
  return {
    begun: opened.begun,
    failure: opened.failure,
    canKeep: procedure !== undefined,
    isKept,
    keep: async (step, answers) => {
      if (procedure === undefined) {
        return 'nowhere';
      }
      const settled = await settle();
      if (settled !== 'kept') {
        return settled;
      }
      const input = { procedure, about, step, answers, version: kept.current.version };
      return send({ input, key: crypto.randomUUID() });
    },
    finishing: async () => {
      await settle();
      return keyFor(procedure, about, kept.current.version);
    },
    isElsewhere: async () => {
      if (procedure === undefined || kept.current.version === 0) {
        return false;
      }
      const found = await ownOf(api, procedure, about);
      return found.begun !== undefined && found.begun?.version !== kept.current.version;
    },
    drop: async () => {
      const { version } = kept.current;
      if (procedure !== undefined && version > 0) {
        await api.act(`${PATH}/drop`, { procedure, about, version }, crypto.randomUUID());
        await listAgain();
      }
    },
  };
}

async function ownOf(
  api: ReturnType<typeof useApi>,
  procedure: Procedure,
  about: string,
): Promise<Opened> {
  const outcome = await api.read(PATH);
  if (outcome.type !== 'ok') {
    return { begun: undefined, failure: outcome };
  }
  const isIt = (one: Started) => one.procedure === procedure && one.about === about;
  return { begun: outcome.value.items.find(isIt) ?? null };
}
