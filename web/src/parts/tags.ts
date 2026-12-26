import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';

/** The tags that staff put on people. None until they are read. */
export function useTags(): readonly Schemas['TagInfo'][] {
  const { outcome } = useRead('/api/v1/tags');
  return outcome?.type === 'ok' ? outcome.value.items : [];
}
