import { createRoot } from 'react-dom/client';
import { loadTexts, pickLanguage } from '../i18n/messages.ts';
import { boxStripe } from '../platform/box-form.ts';
import '../ui/tokens.css';
import { BoxApp } from './app.tsx';
import { openEar } from './page-around.ts';

/** Only the public key of a try-out studio begins like this. */
const TRY_OUT = 'pk_test_try_out_';
const send = window.fetch.bind(window);
const stripe = async (publicKey: string) =>
  publicKey.startsWith(TRY_OUT)
    ? import('./try-out.tsx').then(
        ({ madeUpStripe }) => madeUpStripe(send, document),
        () => null,
      )
    : boxStripe(publicKey);

const hear = openEar(window);
const place = document.getElementById('box');
if (place === null) {
  throw new Error('pay-box.html has no #box');
}
// The script of Stripe comes later, and could read the address.
const ticket = window.location.hash.slice(1);
window.history.replaceState(null, '', window.location.pathname);
const language = pickLanguage(navigator.languages);
// The box shows nothing before them. If they do not come, it says so itself.
loadTexts(language).catch(() => undefined);
createRoot(place).render(
  <BoxApp
    window={window}
    hear={hear}
    send={send}
    ticket={ticket}
    language={language}
    stripe={stripe}
    // eslint-disable-next-line no-restricted-syntax -- the one place of the box where the time comes in
    now={() => new Date()}
  />,
);
