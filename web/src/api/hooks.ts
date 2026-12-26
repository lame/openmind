import { useQuery, useQueryClient } from '@tanstack/react-query';
import { createContext, useContext, useRef, useState } from 'react';
import type {
  ActAnswer,
  ActInput,
  ActPath,
  Failure,
  Outcome,
  ReadAnswer,
  ReadInput,
  ReadPath,
} from './client.ts';
import { useApi } from './context.ts';
import { type FileToSend, sendFile } from './send-file.ts';

export interface Reading<T> {
  /** Missing until the first answer. */
  readonly outcome: Outcome<T> | undefined;
  readonly again: () => void;
}

export function useRead<Path extends ReadPath>(
  path: Path,
  ...input: ReadInput<Path>
): Reading<ReadAnswer<Path>> {
  const api = useApi();
  const { data, refetch } = useQuery({
    queryKey: [path, ...input],
    queryFn: () => api.read(path, ...input),
  });
  return { outcome: data, again: () => void refetch() };
}

export type Confirming = 'fresh' | 'strong';
/** Asks the person to show again who they are. Answers whether they did. */
export type Confirm = (needs: Confirming) => Promise<boolean>;

const Confirmation = createContext<Confirm>(() => Promise.resolve(false));
export const ConfirmProvider = Confirmation.Provider;

function needed(outcome: Outcome<unknown>): Confirming | null {
  if (outcome.type !== 'problem') {
    return null;
  }
  const { code } = outcome.problem;
  if (code === 'needs_fresh_sign_in') {
    return 'fresh';
  }
  return code === 'needs_strong_sign_in' ? 'strong' : null;
}

/** Sends a picture or video, and says how much of it is there. */
export function useSendFile() {
  const api = useApi();
  const queries = useQueryClient();
  const [state, setState] = useState<{ sent: number | null; failure?: Failure }>({ sent: null });

  async function send(what: FileToSend): Promise<boolean> {
    setState({ sent: 0 });
    const onProgress = (sent: number) => {
      setState({ sent });
    };
    const outcome = await sendFile(api, what, { onProgress });
    if (outcome.type === 'ok') {
      await queries.invalidateQueries();
      setState({ sent: null });
      return true;
    }
    setState({ sent: null, failure: outcome });
    return false;
  }
  return { send, sent: state.sent, busy: state.sent !== null, failure: state.failure };
}

export interface Acting<Path extends ActPath> {
  readonly act: (input: ActInput<Path>) => Promise<Outcome<ActAnswer<Path>>>;
  readonly busy: boolean;
  /** Why the last try did not work. */
  readonly failure: Failure | undefined;
}

/** One button's worth of change. After it, everything on the screen is read again. */
export function useAct<Path extends ActPath>(path: Path): Acting<Path> {
  const api = useApi();
  const queries = useQueryClient();
  const confirm = useContext(Confirmation);
  const [state, setState] = useState<{ busy: boolean; failure?: Failure }>({ busy: false });
  // What was sent into a lost connection may have arrived, so the same press keeps its key.
  const lost = useRef<{ text: string; key: string } | null>(null);

  async function act(input: ActInput<Path>): Promise<Outcome<ActAnswer<Path>>> {
    const text = JSON.stringify(input);
    const key = lost.current?.text === text ? lost.current.key : crypto.randomUUID();
    setState({ busy: true });
    let outcome = await api.act(path, input, key);
    const needs = needed(outcome);
    if (needs !== null && (await confirm(needs))) {
      outcome = await api.act(path, input, key);
    }
    lost.current = outcome.type === 'offline' ? { text, key } : null;
    if (outcome.type === 'ok') {
      await queries.invalidateQueries();
      setState({ busy: false });
    } else {
      setState({ busy: false, failure: outcome });
    }
    return outcome;
  }
  return { act, busy: state.busy, failure: state.failure };
}
