import { useRead } from '../api/hooks.ts';
import { inLanguage } from '../domain/copy.ts';
import { useLanguage } from '../i18n/context.ts';
import { useOwnLanguage } from './company.ts';

/** The names of those whom the company shows. */
export function useInstructors(): (id: string | null | undefined) => string | undefined {
  const language = useLanguage();
  const own = useOwnLanguage();
  const { outcome } = useRead('/api/v1/instructors');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  return (id) => {
    const one = items.find(({ person_id }) => person_id === id);
    return one && inLanguage(one.copy, language, own)?.name;
  };
}
