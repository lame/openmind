import type { Failure, Schemas } from '../calls.ts';

/** What the visitor chose on the website. */
export type Wanted =
  | {
      readonly type: 'class';
      readonly studioId: string;
      readonly sessionId: string;
      /** Someone the visitor looks after. Without it, the visitor. */
      readonly personId?: string;
    }
  | {
      readonly type: 'products';
      readonly studioId: string;
      readonly lines: readonly Schemas['SaleLine'][];
    };

/** What goes along with an order. */
export interface Extras {
  /** A discount code. */
  readonly code?: string;
  readonly useCredit?: boolean;
  /** Up to ten short texts of the website's own. Nothing personal. */
  readonly siteData?: Readonly<Record<string, string>>;
}

/**
 * Later releases may add steps. For one that you don't know, link to the studio's own pages.
 */
export type Step =
  /** Before `begin`, and while it looks where to start. With a `failure`, offer to `begin` again. */
  | { readonly type: 'choose' }
  /** Ask for the email address. Then `email`. */
  | { readonly type: 'who' }
  /** Ask for the code that we sent. Then `code`, or `email` for another one. */
  | {
      readonly type: 'code';
      readonly email: string;
      readonly challengeId: string;
      readonly minutes: number;
    }
  /** Someone new. Then `name`. */
  | { readonly type: 'name' }
  /**
   * `options.outlook` says what is next: `book`, `wait`, or `buy` with one of `options.offers`.
   * `options.passes` are those they have.
   */
  | { readonly type: 'how'; readonly options: Schemas['BookingOptions'] }
  /** For `products`: show them with a button to buy. Then `order`. */
  | { readonly type: 'order' }
  /** Show the payment box with `mountPaymentBox`, and call `look` when it says `look_now`. */
  | {
      readonly type: 'pay';
      readonly order: Schemas['OrderInfo'];
      readonly box: Schemas['BoxTicket'];
      readonly keptUntil: string | null;
    }
  /** The bank still works on it. Call `look` again in a few seconds. */
  | { readonly type: 'asking'; readonly orderId: string }
  | {
      readonly type: 'done';
      readonly booking: string | null;
      readonly order: string | null;
      /** Forms to fill in before the class, on our own pages at `/account`. */
      readonly formsToSign: number;
    }
  /** In line for a place. With `order`, it was paid too late: they have the pass. */
  | { readonly type: 'waiting'; readonly booking: string; readonly order: string | null }
  /** Send the visitor to `url`. Only our own pages can do the next step. */
  | {
      readonly type: 'elsewhere';
      readonly url: string;
      readonly why: 'second_factor' | 'our_pages_only';
    }
  /** It can't go on. `begin` starts anew. */
  | { readonly type: 'stopped'; readonly why: Stopped };

export type Stopped =
  /** This class can't be booked now, and why. `opensAt` if it is only too early. */
  | {
      readonly type: 'not_possible';
      readonly code: Schemas['ProblemCode'] | null;
      readonly opensAt: string | null;
    }
  /** The time to pay is over, or the order was given up. Nothing is owed for it. */
  | { readonly type: 'order_over' }
  /** It was paid too late to give anything for it. The money goes back by itself. */
  | { readonly type: 'money_goes_back' };

export interface FlowState {
  readonly step: Step;
  /** One call is under way. Until it is over, every other is ignored. */
  readonly isBusy: boolean;
  /** Of the last call. The step stays, and the visitor can try again. */
  readonly failure: Failure | null;
}

export interface BookingFlow {
  readonly now: () => FlowState;
  /** Tells of every change, until the function that it gives back is called. */
  readonly subscribe: (listener: (state: FlowState) => void) => () => void;
  /**
   * Goes on where the visitor is: after a reload in the middle of paying, with the same order, and
   * after our own page, with the sign-in from there.
   */
  readonly begin: () => Promise<void>;
  readonly email: (email: string, language?: string) => Promise<void>;
  readonly code: (code: string) => Promise<void>;
  readonly name: (name: Schemas['UpdateMe']) => Promise<void>;
  /** With this pass, or with the best one. */
  readonly book: (passId?: string) => Promise<void>;
  readonly wait: () => Promise<void>;
  readonly buy: (productId: string, extras?: Extras) => Promise<void>;
  readonly look: () => Promise<void>;
  /** Buys the `products`. */
  readonly order: (extras?: Extras) => Promise<void>;
  /** Gives up the order, and goes back to the choice. The place stays kept until its time. */
  readonly leave: () => Promise<void>;
}
