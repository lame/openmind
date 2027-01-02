import {
  type Query,
  type QueryClient,
  useIsFetching,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { createContext, useCallback, useContext, useState } from 'react';
import type {
  ActAnswer,
  ActInput,
  ActPath,
  Api,
  Failure,
  Outcome,
  ReadAnswer,
  ReadInput,
  ReadPath,
  Schemas,
} from './client.ts';
import { isPassing } from './client.ts';
import { useApi } from './context.ts';
import type { FileToSend } from './send-file.ts';
import type { VideoToSend, VideoWay } from './send-video.ts';

export interface Reading<T> {
  /** Missing until the first answer. */
  readonly outcome: Outcome<T> | undefined;
  /** The last try to read it again did not reach the server. */
  readonly isOld: boolean;
  /** Why the last try did not reach it, when it did not. */
  readonly failure: Failure | undefined;
  readonly again: () => void;
}

export function useRead<Path extends ReadPath>(
  path: Path,
  ...input: ReadInput<Path>
): Reading<ReadAnswer<Path>> {
  const api = useApi();
  return useKept([path, ...input], () => api.read(path, ...input));
}

/**
 * The same for what stands around a page and not on it, such as a line in the menu. It is read again
 * after each action too, but no button waits for it.
 */
export function useAside<Path extends ReadPath>(
  isWanted: boolean,
  path: Path,
  ...input: ReadInput<Path>
): Reading<ReadAnswer<Path>> {
  const api = useApi();
  return useKept([path, ...input], () => api.read(path, ...input), { isWanted, isAside: true });
}

/** The same, but only while it is wanted, such as once someone has signed in. */
export function useReadIf<Path extends ReadPath>(
  isWanted: boolean,
  path: Path,
  ...input: ReadInput<Path>
): Reading<ReadAnswer<Path>> {
  const api = useApi();
  return useKept([path, ...input], () => api.read(path, ...input), { isWanted });
}

/** Reads something before the screen that shows it is there, so that it need not wait for it. */
export async function readEarly<Path extends ReadPath>(
  { api, queries }: { readonly api: Api; readonly queries: QueryClient },
  path: Path,
  ...input: ReadInput<Path>
): Promise<Outcome<ReadAnswer<Path>>> {
  const queryKey = [path, ...input];
  const outcome = await queries.query({
    queryKey,
    structuralSharing: false,
    queryFn: () => api.read(path, ...input),
  });
  if (outcome.type !== 'ok') {
    // The screen asks again itself. One that is there already shows why, and how to try again.
    queries.removeQueries({ queryKey, exact: true, type: 'inactive' });
  }
  return outcome;
}

/** What was read before someone came in or went out. */
const fromBefore = new WeakSet<object>();

/** Someone else may sit here now, who must not see what the last person read. */
function forget(queries: QueryClient): void {
  for (const [, outcome] of queries.getQueriesData<Outcome<unknown>>({})) {
    if (outcome !== undefined) {
      fromBefore.add(outcome);
    }
  }
  queries.removeQueries({ type: 'inactive' });
  lostKeys.delete(queries);
}

/** For when the screen is left without signing out, such as by nobody touching it for long. */
export function useForget(): () => void {
  const queries = useQueryClient();
  return useCallback(() => {
    forget(queries);
    void queries.invalidateQueries();
  }, [queries]);
}

/** Never what was read before a sign-in, because that may have been someone else. */
function canStay(queries: QueryClient, key: readonly unknown[]): boolean {
  const outcome = queries.getQueryData<Outcome<unknown>>(key);
  return outcome?.type === 'ok' && !fromBefore.has(outcome);
}

/** What the server said when it was not reached, for a page that says why it is old. */
class Passing extends Error {
  readonly failure: Failure;
  constructor(failure: Failure) {
    super('The server was not reached');
    this.failure = failure;
  }
}

/**
 * What was read stays while the server can't be reached. An open form would close otherwise, with
 * all that was typed.
 */
function useKept<T>(
  key: readonly unknown[],
  read: () => Promise<Outcome<T>>,
  { isWanted = true, isAside = false }: { isWanted?: boolean; isAside?: boolean } = {},
): Reading<T> {
  const queries = useQueryClient();
  const { data, isError, error, refetch } = useQuery({
    queryKey: key,
    enabled: isWanted,
    meta: { isAside },
    // Each answer is a new object, so that `fromBefore` knows which came after a sign-in.
    structuralSharing: false,
    queryFn: async () => {
      const outcome = await read();
      if (outcome.type !== 'ok' && isPassing(outcome) && canStay(queries, key)) {
        // A failed query keeps its data, and is read again at the next chance.
        throw new Passing(outcome);
      }
      return outcome;
    },
  });
  return {
    outcome: data,
    isOld: isError,
    failure: error instanceof Passing ? error.failure : undefined,
    again: () => void refetch(),
  };
}

type Post = Schemas['PostInfo'];

/** All posts in a state or of a plan, however many pages they fill. */
export function useAllPosts(
  narrowed: { readonly state: Post['state'] } | { readonly plan_id: string },
): Reading<readonly Post[]> {
  const api = useApi();
  const path = '/api/v1/marketing/posts';
  return useKept([path, narrowed, 'all'], async () => {
    const all: Post[] = [];
    let after: string | null = null;
    do {
      const page: Outcome<ReadAnswer<typeof path>> = await api.read(path, {
        ...narrowed,
        ...(after === null ? {} : { after }),
      });
      if (page.type !== 'ok') {
        return page;
      }
      all.push(...page.value.items);
      after = page.value.next ?? null;
    } while (after !== null);
    return { type: 'ok', value: all };
  });
}

export type Confirming = 'fresh' | 'strong';
/** Asks the person to show again who they are. Answers whether they did. */
export type Confirm = (needs: Confirming) => Promise<boolean>;

export const Confirmation = createContext<Confirm>(() => Promise.resolve(false));
export const ConfirmProvider = Confirmation.Provider;

/** Whether anything on the screen is being read. An action ends only after that. */
export const useIsReading = (): boolean => useIsFetching() > 0;

export function needed(outcome: Outcome<unknown>): Confirming | null {
  if (outcome.type !== 'problem') {
    return null;
  }
  const { code } = outcome.problem;
  if (code === 'needs_fresh_sign_in') {
    return 'fresh';
  }
  return code === 'needs_strong_sign_in' || code === 'needs_second_factor' ? 'strong' : null;
}

/** These take the server a moment, and change with every booking or sale. */
const TOO_SLOW: ReadonlySet<unknown> = new Set<ReadPath>([
  '/api/v1/marketing/auto-emails/reach',
  '/api/v1/marketing/campaigns/audience',
  '/api/v1/marketing/codes/results',
  '/api/v1/marketing/plans/result',
  '/api/v1/marketing/referrals',
]);

/** When someone else changed something. What takes the server long is not asked for each time. */
export const readAfterOthers = (queries: QueryClient): Promise<void> =>
  queries.invalidateQueries({ predicate: ({ queryKey: [path] }) => !TOO_SLOW.has(path) });

/** Something on the page itself shows it, so a button that came back too early would stand next to
 * what was before. */
const isOnPage = ({ observers }: Query): boolean =>
  observers.some(({ options }) => options.meta?.['isAside'] !== true);

/** Reads everything again, and is done once the page shows it. */
async function readAgain(queries: QueryClient): Promise<void> {
  void queries.invalidateQueries({ predicate: (query) => !isOnPage(query) });
  await queries.invalidateQueries({ predicate: isOnPage });
}

type Progress = (sent: number) => void;

/** Sends something large, and says how much of it is there. */
function useSending<What>(
  sendIt: (api: Api, what: What, onProgress: Progress) => Promise<Outcome<unknown>>,
) {
  const api = useApi();
  const queries = useQueryClient();
  const [state, setState] = useState<{ sent: number | null; failure?: Failure }>({ sent: null });

  async function send(what: What): Promise<boolean> {
    setState({ sent: 0 });
    // How it is done may have to be loaded first, which fails without a connection.
    const outcome = await sendIt(api, what, (sent) => {
      setState({ sent });
    }).catch((): Failure => ({ type: 'offline' }));
    if (outcome.type === 'ok') {
      await readAgain(queries);
      setState({ sent: null });
      return true;
    }
    setState({ sent: null, failure: outcome });
    return false;
  }
  return { send, sent: state.sent, busy: state.sent !== null, failure: state.failure };
}

/** Sends a picture or video. */
export const useSendFile = (shrink: (picture: Blob) => Promise<Blob | null>) =>
  useSending(async (api, what: FileToSend, onProgress) => {
    // Most people never send a file, so how it is done comes with the first one.
    const { sendFile } = await import('./send-file.ts');
    return sendFile(api, what, { onProgress, shrink });
  });

/** Sends a video of the studio to the service that keeps it. */
export const useSendVideo = (way: Omit<VideoWay, 'onProgress' | 'pause'>) =>
  useSending(async (api, what: VideoToSend, onProgress) => {
    // Few send videos, so nobody else loads how it is done.
    const [{ sendVideo }, { pauseFor }] = await Promise.all([
      import('./send-video.ts'),
      import('./send-file.ts'),
    ]);
    return sendVideo(api, what, { ...way, onProgress, pause: pauseFor });
  });

/** Sends a file of the system that a studio leaves. */
export const useSendTable = (importId: string) =>
  useSending(async (api, file: File, onProgress) => {
    // A studio does this once, when it comes, so nobody else loads how it is done.
    const { sendTable } = await import('./send-table.ts');
    return sendTable(api, importId, file, { onProgress });
  });

const PHOTOS = { desk: '/api/v1/people/photo', self: '/api/v1/me/photo' } as const;

/** Sends the photo of a client, or of oneself and those one looks after. */
export const useSendPhoto = (by: keyof typeof PHOTOS, personId: string) =>
  useSending((api, photo: Blob) => api.send(PHOTOS[by], { person_id: personId }, photo));

/** Which paper the pages are of: one that was noted already, or one still missing, which notes it too. */
export type PaperOf =
  | { readonly form_answer_id: string }
  | { readonly person_id: string; readonly form_id: string; readonly edition: number };

const scanAbout = (studioId: string, paper: PaperOf, pages: readonly Blob[]) => ({
  studio_id: studioId,
  ...('form_answer_id' in paper
    ? { form_answer_id: paper.form_answer_id }
    : {
        person_id: paper.person_id,
        form_id: paper.form_id,
        edition: String(paper.edition),
      }),
  sizes: pages.map(({ size }) => String(size)).join(','),
});

/** Sends the pages of a form that was signed on paper, in one upload. */
export const useSendScan = (studioId: string, paper: PaperOf) =>
  useSending((api, pages: readonly Blob[]) =>
    api.send('/api/v1/people/forms/scan', scanAbout(studioId, paper, pages), new Blob([...pages])),
  );

/** What is on the screen is older than what the server has. */
const isBehind = (failure: Failure): boolean =>
  failure.type === 'offline' ||
  ['changed_meanwhile', 'wrong_moment', 'not_found', 'not_settled'].includes(failure.problem.code);

export interface Acting<Path extends ActPath> {
  /** `finishing` is what the key begins with, where it ends a form that was kept. */
  readonly act: (input: ActInput<Path>, finishing?: string) => Promise<Outcome<ActAnswer<Path>>>;
  readonly busy: boolean;
  /** Why the last try did not work. */
  readonly failure: Failure | undefined;
}

/**
 * What was sent into a lost connection may have arrived. So the same thing sent again keeps its key,
 * also from a form that was closed and opened again, and is not done twice.
 */
const lostKeys = new WeakMap<QueryClient, Map<string, string>>();

function lostIn(queries: QueryClient): Map<string, string> {
  const keys = lostKeys.get(queries) ?? new Map<string, string>();
  lostKeys.set(queries, keys);
  return keys;
}

/** Where one comes in and goes out. */
const SIGNING = '/api/v1/auth/';

/** Calls that end the session too, like erasing one's own record. */
const endsSession = (path: string): boolean =>
  path.startsWith(SIGNING) || path === '/api/v1/me/erase';

/** One button's worth of change. After it, everything on the screen is read again, and the button
 * waits for what is on the page. */
export function useAct<Path extends ActPath>(path: Path): Acting<Path> {
  const api = useApi();
  const queries = useQueryClient();
  const confirm = useContext(Confirmation);
  const [state, setState] = useState<{ busy: boolean; failure?: Failure }>({ busy: false });

  async function act(input: ActInput<Path>, finishing = ''): Promise<Outcome<ActAnswer<Path>>> {
    const lost = lostIn(queries);
    const text = `${path} ${finishing} ${JSON.stringify(input)}`;
    const key = lost.get(text) ?? `${finishing}${crypto.randomUUID()}`;
    setState({ busy: true });
    let outcome = await api.act(path, input, key);
    const needs = needed(outcome);
    if (needs !== null && (await confirm(needs))) {
      outcome = await api.act(path, input, key);
    }
    if (outcome.type === 'offline') {
      lost.set(text, key);
    } else {
      lost.delete(text);
    }
    if (outcome.type === 'ok') {
      if (endsSession(path)) {
        forget(queries);
      }
      await readAgain(queries);
      setState({ busy: false });
    } else {
      setState({ busy: false, failure: outcome });
      if (isBehind(outcome)) {
        void queries.invalidateQueries();
      }
    }
    return outcome;
  }
  return { act, busy: state.busy, failure: state.failure };
}
