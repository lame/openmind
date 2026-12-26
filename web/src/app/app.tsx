import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { StrictMode, useState } from 'react';
import { connect } from '../api/client.ts';
import { ApiProvider } from '../api/context.ts';
import { InstancePage } from '../features/instance/instance-page.tsx';
import { LanguageProvider } from '../i18n/context.ts';
import type { AppLanguage } from '../i18n/messages.ts';

/** Everything the screens need, and the first screen. */
export function App({ send, language }: { send: typeof fetch; language: AppLanguage }) {
  const [api] = useState(() => connect(send));
  // A failure is an answer here, so nothing is left for the library to retry.
  const [queries] = useState(
    () => new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: 15_000 } } }),
  );
  return (
    <StrictMode>
      <QueryClientProvider client={queries}>
        <ApiProvider value={api}>
          <LanguageProvider value={language}>
            <InstancePage />
          </LanguageProvider>
        </ApiProvider>
      </QueryClientProvider>
    </StrictMode>
  );
}
