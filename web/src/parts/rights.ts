import type { Permission } from './me.ts';

/** Any of these shows the sales of a studio. */
export const SEES_SALES = [
  'sales.create',
  'money.view',
  'money.refund',
] as const satisfies readonly Permission[];
