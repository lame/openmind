import { createBrowserHistory } from '@tanstack/react-router';
import { createRoot } from 'react-dom/client';
import { loadTexts, pickLanguage } from '../i18n/messages.ts';
import { browser } from '../platform/browser.ts';
import type { Platform } from '../platform/platform.ts';
import { NotLoaded } from '../ui/not-loaded.tsx';
import '../ui/tokens.css';
import { App } from './app.tsx';

const place = document.getElementById('app');
if (place === null) {
  throw new Error('index.html has no #app');
}
const language = pickLanguage(navigator.languages);
document.documentElement.lang = language;
const root = createRoot(place);
// The first screen waits for its texts. Without them it can say nothing, in no language.
loadTexts(language).catch(() => {
  root.render(
    <NotLoaded
      onAgain={() => {
        window.location.reload();
      }}
    />,
  );
});
const send = window.fetch.bind(window);
const platform: Platform = {
  ...browser,
  cardForm: async (asked) => {
    if (!asked.isTryOut) {
      return browser.cardForm(asked);
    }
    const load = import('../parts/made-up-form.tsx').then(
      ({ madeUpForm }) => madeUpForm(send, document),
      () => null,
    );
    const form = await load;
    return form === null ? null : form(asked);
  },
};
root.render(
  <App send={send} language={language} platform={platform} history={createBrowserHistory()} />,
);
