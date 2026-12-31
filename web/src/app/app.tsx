import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { type RouterHistory, RouterProvider } from '@tanstack/react-router';
import { StrictMode, Suspense, useState } from 'react';
import { connect } from '../api/client.ts';
import { ApiProvider } from '../api/context.ts';
import { LanguageProvider } from '../i18n/context.ts';
import type { AppLanguage } from '../i18n/messages.ts';
import { type Platform, PlatformProvider } from '../platform/platform.ts';
import { takeArrival } from './arrival.ts';
import { type Moved, MovedTo } from './moved.ts';
import { hereAt, placeAt } from '../domain/place-at.ts';
import { readStartEarly } from './read-early.ts';
import { makeRouter } from './routes.tsx';

export interface Surroundings {
  readonly send: typeof fetch;
  readonly language: AppLanguage;
  readonly platform: Platform;
  readonly history: RouterHistory;
}

/** Everything the screens need, and the screen of the address. */
export function App({ send, language, platform, history }: Surroundings) {
  const [moved, setMoved] = useState<Moved | null>(null);
  // As the person came: some tags and codes leave the address at once, and are wanted at the new one.
  const [start] = useState(() => ({ href: history.location.href, isOver: false, hasLeft: false }));
  const [api] = useState(() =>
    connect(
      async (...asked) => {
        const answer = await send(...asked);
        start.isOver ||= answer.ok;
        return answer;
      },
      (address) => {
        if (start.hasLeft) {
          return;
        }
        start.hasLeft = true;
        const href = start.isOver ? history.location.href : start.href;
        const place = placeAt(address, hereAt(platform.origin, href));
        setMoved({ address, place });
        if (place !== null) {
          platform.leave(place);
        }
      },
    ),
  );
  const [router] = useState(() => {
    takeArrival(history, platform.kept);
    return makeRouter(history);
  });
  // A failure is an answer here, so nothing is left for the library to retry.
  const [queries] = useState(() => {
    const queries = new QueryClient({
      defaultOptions: { queries: { retry: false, staleTime: 15_000 } },
    });
    void readStartEarly({ api, queries, history, platform });
    return queries;
  });
  return (
    <StrictMode>
      <QueryClientProvider client={queries}>
        <ApiProvider value={api}>
          <PlatformProvider value={platform}>
            <LanguageProvider value={language}>
              <MovedTo.Provider value={moved}>
                {/* Empty until the texts are there. */}
                <Suspense fallback={null}>
                  <RouterProvider router={router} />
                </Suspense>
              </MovedTo.Provider>
            </LanguageProvider>
          </PlatformProvider>
        </ApiProvider>
      </QueryClientProvider>
    </StrictMode>
  );
}
