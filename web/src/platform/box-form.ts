import type { Appearance, Stripe, StripeElements } from '@stripe/stripe-js';
import { loadStripe } from '@stripe/stripe-js/pure';
import { type Cents, plainOf } from '../domain/cents.ts';

/** The part of Stripe that our payment box needs. It never gets a secret that could take money. */
export interface BoxStripe {
  /** Puts the form in the page. `null` if it cannot be shown. */
  readonly form: (asked: BoxFormAsk) => Promise<BoxForm | null>;
  /**
   * The bank asks the person something. Answers whether that could be shown. Once `gone` says that
   * nobody waits for it any more, a question of our own is taken away.
   */
  readonly bankCheck: (secret: string, gone: AbortSignal) => Promise<boolean>;
}

export interface BoxFormAsk {
  readonly place: HTMLElement;
  readonly amount: Cents;
  readonly currency: string;
  readonly keepsCard: boolean;
  readonly language: string;
  readonly look: BoxFormLook | undefined;
}

export interface BoxFormLook {
  readonly labels: 'above' | 'floating';
  readonly variables: Readonly<Record<string, string>>;
}

/** Stripe's name for what was typed, or why there is none, in words for the person. */
export type Typed = { readonly token: string } | { readonly wrong: string };

export interface BoxForm {
  readonly read: () => Promise<Typed>;
  readonly draw: (look: BoxFormLook) => void;
  readonly close: () => void;
}

const appearanceOf = ({ labels, variables }: BoxFormLook): Appearance => ({ labels, variables });

function formOf(stripe: Stripe, elements: StripeElements, close: () => void): BoxForm {
  return {
    read: async () => {
      const checked = await elements.submit();
      if (checked.error !== undefined) {
        return { wrong: checked.error.message ?? '' };
      }
      const { error, confirmationToken } = await stripe.createConfirmationToken({ elements });
      return error === undefined ? { token: confirmationToken.id } : { wrong: error.message ?? '' };
    },
    draw: (look) => {
      void elements.update({ appearance: appearanceOf(look) });
    },
    close,
  };
}

async function put(stripe: Stripe, asked: BoxFormAsk): Promise<BoxForm | null> {
  const elements = stripe.elements({
    mode: 'payment',
    amount: plainOf(asked.amount),
    currency: asked.currency.toLowerCase(),
    allowedPaymentMethodTypes: ['card'],
    setupFutureUsage: asked.keepsCard ? 'off_session' : null,
    locale: asked.language === 'es' ? 'es' : 'en',
    ...(asked.look !== undefined && { appearance: appearanceOf(asked.look) }),
  });
  const card = elements.create('payment');
  const isUp = await new Promise<boolean>((resolve) => {
    card.on('ready', () => {
      resolve(true);
    });
    card.on('loaderror', () => {
      resolve(false);
    });
    card.mount(asked.place);
  });
  const close = () => {
    card.destroy();
  };
  if (!isUp) {
    close();
    return null;
  }
  return formOf(stripe, elements, close);
}

/** `null` if the script of Stripe does not come. */
export async function boxStripe(publicKey: string): Promise<BoxStripe | null> {
  try {
    const stripe = await loadStripe(publicKey);
    return stripe === null
      ? null
      : {
          form: (asked) => put(stripe, asked).catch(() => null),
          bankCheck: async (clientSecret) => {
            // An error may only say that the bank said no. Our server finds out which.
            const { error } = await stripe.handleNextAction({ clientSecret });
            return error?.type !== 'invalid_request_error';
          },
        };
  } catch {
    return null;
  }
}
