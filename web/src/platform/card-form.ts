import type { Stripe, StripePaymentElement } from '@stripe/stripe-js';
import { loadStripe } from '@stripe/stripe-js/pure';
import type { CardForm, CardFormAsk } from './platform.ts';

/** Whether the form came. It may be that only the script did. */
const cameUp = (card: StripePaymentElement, place: HTMLElement): Promise<boolean> =>
  new Promise((resolve) => {
    card.on('ready', () => {
      resolve(true);
    });
    card.on('loaderror', () => {
      resolve(false);
    });
    card.mount(place);
  });

async function put(stripe: Stripe, asked: CardFormAsk): Promise<CardForm | null> {
  const elements = stripe.elements({
    clientSecret: asked.clientSecret,
    locale: asked.language === 'es' ? 'es' : 'en',
  });
  const card = elements.create('payment');
  if (!(await cameUp(card, asked.place))) {
    card.destroy();
    return null;
  }
  const facts = {
    elements,
    confirmParams: { return_url: asked.back },
    redirect: 'if_required',
  } as const;
  return {
    send: async () => {
      const { error } = await (asked.goal === 'pay'
        ? stripe.confirmPayment(facts)
        : stripe.confirmSetup(facts));
      return error === undefined ? null : (error.message ?? '');
    },
    close: () => {
      card.destroy();
    },
  };
}

/**
 * The form is a page of Stripe inside ours, so no card number ever comes near our code. Its script
 * has to come from Stripe too, and is loaded only where a card is filled in.
 */
export async function cardForm(asked: CardFormAsk): Promise<CardForm | null> {
  try {
    const stripe = await loadStripe(asked.publicKey);
    return stripe === null ? null : await put(stripe, asked);
  } catch {
    return null;
  }
}
