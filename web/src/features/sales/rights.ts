import type { Permission } from '../../parts/me.ts';

/** Any of these shows the sales of a studio. */
export const SEES_SALES: readonly Permission[] = ['sales.create', 'money.view', 'money.refund'];
