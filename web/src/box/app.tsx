import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { type ReactNode, Suspense, useEffect, useState } from 'react';
import { connect } from '../api/client.ts';
import { ApiProvider } from '../api/context.ts';
import { LanguageProvider, useMessages } from '../i18n/context.ts';
import { type AppLanguage, loadTexts, pickLanguage } from '../i18n/messages.ts';
import { Guard, NotLoaded } from '../ui/not-loaded.tsx';
import { WordsProvider } from '../ui/words.ts';
import type { OpenRobotCheck } from '../platform/robot-check.ts';
import { type OpenStripe, PayBox } from './box.tsx';
import style from './box.module.css';
import { type Drawn, draw } from './look.ts';
import { type Ear, listen, type PageAround } from './page-around.ts';

export interface Surroundings {
  readonly window: Window;
  readonly hear: Ear;
  readonly send: typeof fetch;
  /** What the website was given for this one order. */
  readonly ticket: string;
  readonly language: AppLanguage;
  readonly stripe: OpenStripe;
  readonly robots: OpenRobotCheck;
  readonly now: () => Date;
}

const OURS = '/api/v1/checkout/box/';

/** Only the calls of the box carry the ticket, and what an emailed code gave. */
const withTicket =
  (send: typeof fetch, ticket: string, card: { readonly secret?: string }): typeof fetch =>
  (path, request) => {
    if (typeof path !== 'string' || !path.startsWith(OURS)) {
      return send(path, request);
    }
    const headers = new Headers(request?.headers);
    headers.set('Authorization', `Ticket ${ticket}`);
    if (card.secret !== undefined) {
      headers.set('Openmind-Card-Secret', card.secret);
    }
    return send(path, { ...request, headers });
  };

function Worded({ children }: { children: ReactNode }) {
  return <WordsProvider value={useMessages().words}>{children}</WordsProvider>;
}

/** The payment box, once the page around it said hello. */
export function BoxApp({
  window,
  hear,
  send,
  ticket,
  language,
  stripe,
  robots,
  now,
}: Surroundings) {
  // Only here, never in the storage of the browser: it is good for one order.
  const [{ api, keepSecret }] = useState(() => {
    const card: { secret?: string } = {};
    return {
      api: connect(withTicket(send, ticket, card)),
      keepSecret: (secret: string) => {
        card.secret = secret;
      },
    };
  });
  const [queries] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: { retry: false, refetchOnWindowFocus: false },
        },
      }),
  );
  const [page, setPage] = useState<PageAround>();
  const [look, setLook] = useState<Drawn>();
  const [spoken, setSpoken] = useState(language);
  useEffect(() => {
    listen(
      { window, hear },
      {
        onHello: setPage,
        onSaid: (said) => {
          if (said.type === 'language') {
            setSpoken(pickLanguage([said.language]));
          } else {
            setLook(draw(said.look));
          }
        },
      },
    );
  }, [window, hear]);
  useEffect(() => {
    const root = document.documentElement;
    root.lang = spoken;
    for (const [name, value] of Object.entries(look?.css ?? {})) {
      root.style.setProperty(name, value);
    }
  }, [spoken, look]);
  return page === undefined ? null : (
    <QueryClientProvider client={queries}>
      <ApiProvider value={api}>
        <LanguageProvider value={spoken}>
          <Guard
            key={spoken}
            instead={(again) => (
              <NotLoaded
                onAgain={() => {
                  void loadTexts(spoken).then(again, again);
                }}
              />
            )}
          >
            <Suspense fallback={null}>
              <Worded>
                <main className={style['box']}>
                  <PayBox
                    page={page}
                    look={look}
                    stripe={stripe}
                    robots={robots}
                    time={now}
                    keepSecret={keepSecret}
                    outside={`${window.location.origin}/pay/box#${ticket}`}
                  />
                </main>
              </Worded>
            </Suspense>
          </Guard>
        </LanguageProvider>
      </ApiProvider>
    </QueryClientProvider>
  );
}
