import { loadStripe } from '@stripe/stripe-js/pure';
import type { CardForm, CardFormAsk } from './platform.ts';

/**
 * The form is a page of Stripe inside ours, so no card number ever comes near our code. Its script
 * has to come from Stripe too, and is loaded only where a card is filled in.
 */
export async function cardForm(asked: CardFormAsk): Promise<CardForm | null> {
  const stripe = await loadStripe(asked.publicKey).catch(() => null);
  if (stripe === null) {
    return null;
  }
  const locale = asked.language === 'es' ? 'es' : 'en';
  const elements = stripe.elements({
    clientSecret: asked.clientSecret,
    locale,
  });
  const card = elements.create('payment');
  card.mount(asked.place);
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
