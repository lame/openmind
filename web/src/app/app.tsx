import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { type RouterHistory, RouterProvider } from '@tanstack/react-router';
import { StrictMode, useState } from 'react';
import { connect } from '../api/client.ts';
import { ApiProvider } from '../api/context.ts';
import { LanguageProvider } from '../i18n/context.ts';
import type { AppLanguage } from '../i18n/messages.ts';
import { type Platform, PlatformProvider } from '../platform/platform.ts';
import { keepArrival } from './arrival.ts';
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
    // Read first, because the router leaves out of the address what no screen asks for.
    keepArrival(history.location.search, platform.kept);
    return makeRouter(history);
  });
  // A failure is an answer here, so nothing is left for the library to retry.
  const [queries] = useState(
    () => new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: 15_000 } } }),
  );
  return (
    <StrictMode>
      <QueryClientProvider client={queries}>
        <ApiProvider value={api}>
          <PlatformProvider value={platform}>
            <LanguageProvider value={language}>
              <RouterProvider router={router} />
            </LanguageProvider>
          </PlatformProvider>
        </ApiProvider>
      </QueryClientProvider>
    </StrictMode>
  );
}
