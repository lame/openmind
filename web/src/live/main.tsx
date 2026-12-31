import { createRoot } from 'react-dom/client';
import { connect } from '../api/client.ts';
import { placeAt } from '../domain/place-at.ts';
import { pickLanguage } from '../i18n/language.ts';
import { browser } from '../platform/browser.ts';
import { NotLoaded } from '../ui/not-loaded.tsx';
import '../ui/tokens.css';
import { LiveApp } from './app.tsx';
import { loadBackdrop, loadKit } from './kit-files.ts';
import { linkIn } from './link.ts';
import { loadSpoken } from './words.ts';

const place = document.getElementById('live');
if (place === null) {
  throw new Error('live.html has no #live');
}
const language = pickLanguage(navigator.languages);
document.documentElement.lang = language;
const kit = { loadKit, loadBackdrop };
const root = createRoot(place);
const reload = () => {
  window.location.reload();
};
// The link stays in the address, so that a reload or another browser opens the same room.
const page = linkIn(window.location.hash);
const forgetStop = () => {
  window.history.replaceState(null, '', `${window.location.pathname}#${page?.link ?? ''}`);
};
// A second link in the same tab changes only what follows the `#`.
window.addEventListener('hashchange', reload);
let hasMoved = false;
const follow = (address: string) => {
  if (hasMoved) {
    return;
  }
  hasMoved = true;
  const to = placeAt(address, window.location.href);
  if (to !== null) {
    browser.leave(to);
  }
};
loadSpoken(language).then(
  (spoken) => {
    root.render(
      <LiveApp
        api={connect(window.fetch.bind(window), follow)}
        page={page}
        platform={browser}
        spoken={spoken}
        kit={kit}
        forgetStop={forgetStop}
      />,
    );
  },
  () => {
    root.render(<NotLoaded onAgain={reload} />);
  },
);
