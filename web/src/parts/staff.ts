import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { inLanguage } from '../domain/copy.ts';
import { fullName } from '../domain/names.ts';
import { useLanguage } from '../i18n/context.ts';
import { useOffer, useOwnLanguage } from './company.ts';

export type OfficeOption = Schemas['OfficeOption'];

/** Who teaches in a studio, by the names that colleagues use. */
export function useStaff(studio_id: string) {
  const reading = useRead('/api/v1/instructors/staff', { studio_id });
  const { outcome } = reading;
  const staff = outcome?.type === 'ok' ? outcome.value.items : [];
  const nameOf = (id: string | null | undefined): string | undefined => {
    const one = staff.find(({ person_id }) => person_id === id);
    return one && fullName(one);
  };
  return { staff, nameOf, reading };
}

/** Every kind of private session, also those that only staff book. */
export function useOfficeOptions() {
  const language = useLanguage();
  const own = useOwnLanguage();
  const { nameOf: nameOfService } = useOffer();
  const reading = useRead('/api/v1/appointments/options/office');
  const { outcome } = reading;
  const options = outcome?.type === 'ok' ? outcome.value.items : [];
  const nameOf = (id: string | null | undefined): string | undefined => {
    const one = options.find(({ appointment_option_id }) => appointment_option_id === id);
    const kind = one && inLanguage(one.option.copy, language, own)?.name;
    return one && `${nameOfService(one.option.service_id)}, ${kind ?? '…'}`;
  };
  return { options, nameOf, reading };
}
