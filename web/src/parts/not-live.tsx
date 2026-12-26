import { Link } from '@tanstack/react-router';
import { useReadIf } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Note } from '../ui/page.tsx';
import { canFor, useMe } from './me.ts';

/** Says why no client can book yet, to whoever can change that. */
export function NotLiveYet() {
  const texts = useMessages().settingsPage;
  const canStart = canFor(useMe(), 'company.edit', null);
  const { outcome } = useReadIf(canStart, '/api/v1/company');
  const merchants = outcome?.type === 'ok' ? outcome.value.merchants : [];
  return merchants.some(({ state }) => state === 'setup') ? (
    <Note>
      {texts.notLive} <Link to="/settings/company">{texts.goLive}</Link>
    </Note>
  ) : null;
}
