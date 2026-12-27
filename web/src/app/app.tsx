import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { type RouterHistory, RouterProvider } from '@tanstack/react-router';
import { StrictMode, Suspense, useState } from 'react';
import { connect } from '../api/client.ts';
import { ApiProvider } from '../api/context.ts';
import { LanguageProvider } from '../i18n/context.ts';
import type { AppLanguage } from '../i18n/messages.ts';
import { type Platform, PlatformProvider } from '../platform/platform.ts';
import { takeArrival } from './arrival.ts';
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
  const [api] = useState(() => connect(send));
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
              {/* Empty until the texts are there. */}
              <Suspense fallback={null}>
                <RouterProvider router={router} />
              </Suspense>
            </LanguageProvider>
          </PlatformProvider>
        </ApiProvider>
      </QueryClientProvider>
    </StrictMode>
  );
}
