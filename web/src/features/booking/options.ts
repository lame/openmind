import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { useLanguage } from '../../i18n/context.ts';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';

export type Option = Schemas['AppointmentOptionInfo'];

/** What is booked, with the kind of private session, such as "Massage, 60 minutes". */
export function useOptionNames(): (about: {
  readonly service_id?: string;
  readonly appointment_option_id?: string | null;
}) => string {
  const language = useLanguage();
  const own = useOwnLanguage();
  const { nameOf } = useOffer();
  const { outcome } = useRead('/api/v1/appointments/options');
  const options = outcome?.type === 'ok' ? outcome.value.items : [];
  return ({ service_id, appointment_option_id }) => {
    const option = options.find((one) => one.appointment_option_id === appointment_option_id);
    const service = service_id ?? option?.service_id;
    const kind = option && inLanguage(option.copy, language, own)?.name;
    return [service === undefined ? '…' : nameOf(service), kind]
      .filter((name) => name !== undefined)
      .join(', ');
  };
}
