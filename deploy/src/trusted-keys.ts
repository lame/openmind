import type { TrustedKey } from './signature.ts';

// No real key exists yet. Until one does, the installer accepts no package unless a person names
// the key that signed it.
export const TRUSTED_KEYS: readonly TrustedKey[] = [];
