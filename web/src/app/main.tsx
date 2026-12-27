import { createBrowserHistory } from '@tanstack/react-router';
import { createRoot } from 'react-dom/client';
import { loadTexts, pickLanguage } from '../i18n/messages.ts';
import { browser } from '../platform/browser.ts';
import '../ui/tokens.css';
import { App } from './app.tsx';
import { NotLoaded } from './not-loaded.tsx';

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
root.render(
  <App
    send={window.fetch.bind(window)}
    language={language}
    platform={browser}
    history={createBrowserHistory()}
  />,
);
