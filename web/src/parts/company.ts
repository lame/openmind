import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { inLanguage } from '../domain/copy.ts';
import { useLanguage } from '../i18n/context.ts';

/** The languages that the company uses, its own first. */
export function useCompanyLanguages(): readonly [string, ...string[]] {
  const { outcome } = useRead('/api/instance');
  const [own = 'en', ...others] = outcome?.type === 'ok' ? outcome.value.languages : [];
  return [own, ...others];
}

/** The language of texts that were written in no other. */
export const useOwnLanguage = (): string => useCompanyLanguages()[0];

export type Service = Schemas['ServiceInfo'];

export interface Offer {
  /** None as long as they are not read. */
  readonly services: readonly Service[];
  readonly isRead: boolean;
  readonly nameOf: (serviceId: string) => string;
}

/** What the company offers, by its names in the reader's language. */
export function useOffer(): Offer {
  const language = useLanguage();
  const own = useOwnLanguage();
  const { outcome } = useRead('/api/v1/services');
  const services = outcome?.type === 'ok' ? outcome.value.items : [];
  const nameOf = (id: string): string => {
    const service = services.find((one) => one.service_id === id);
    return service === undefined ? '…' : (inLanguage(service.copy, language, own)?.name ?? '…');
  };
  return { services, isRead: outcome !== undefined, nameOf };
}
