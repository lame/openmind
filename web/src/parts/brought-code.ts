import type { Kept } from '../platform/platform.ts';

/** The name in an address and in this tab. */
export const DISCOUNT = 'discount';

/** The discount code that a link brought along. It stays until something is bought with it. */
export function broughtCode(kept: Kept): string {
  const code = kept.take(DISCOUNT) ?? '';
  keepCode(kept, code);
  return code;
}

export function keepCode(kept: Kept, code: string): void {
  if (code === '') {
    kept.take(DISCOUNT);
    return;
  }
  kept.put(DISCOUNT, code);
}
