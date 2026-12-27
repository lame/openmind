/** What the payment box and the page around it say to each other. docs/design/19-site-interface.md */

/** From the box to the page. Sent only to the origin in the ticket. */
export type FromBox =
  | { v: 1; type: 'ready' }
  | { v: 1; type: 'height'; px: number }
  /** Do not close it now. */
  | { v: 1; type: 'busy'; busy: boolean }
  | { v: 1; type: 'declined'; tryAgain: boolean }
  /** Something happened. The page asks `/api/v1/checkout/check` what. */
  | { v: 1; type: 'look_now' }
  /** The form does not work in a frame here, so the page offers this address in its place. */
  | { v: 1; type: 'continue_outside'; url: string }
  | { v: 1; type: 'over' };

/** Values, never CSS. */
export interface BoxLook {
  readonly text: string;
  readonly background: string;
  readonly accent: string;
  /** In pixels. */
  readonly fontSize: number;
  readonly corner: number;
  readonly font: 'sans' | 'serif' | 'system';
  readonly labels: 'above' | 'inside';
}

/** From the page to the box. Everything else is ignored. */
export type ToBox =
  /** First. The box shows nothing before it. */
  | { v: 1; type: 'hello' }
  | { v: 1; type: 'look'; look: BoxLook }
  | { v: 1; type: 'language'; language: string };
