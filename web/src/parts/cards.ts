import type { Schemas } from '../api/client.ts';

type Card = Schemas['SavedCard'];

/** Such as "Visa •••• 4242". */
export const cardText = ({ brand, last4 }: Pick<Card, 'brand' | 'last4'>): string =>
  `${brand.slice(0, 1).toUpperCase()}${brand.slice(1)} •••• ${last4}`;
