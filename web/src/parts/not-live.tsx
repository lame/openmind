import { Link } from '@tanstack/react-router';
import { useReadIf } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Note } from '../ui/page.tsx';
import { canFor, useMe } from './me.ts';

/**
 * Says why no client can book yet, and how much of the set-up is done, to whoever can go on with it.
 * Nothing once clients can book.
 */
export function NotLiveYet() {
  const { settingsPage, startPage } = useMessages();
  const canStart = canFor(useMe(), 'company.edit', null);
  const { outcome } = useReadIf(canStart, '/api/v1/company');
  const merchants = outcome?.type === 'ok' ? outcome.value.merchants : [];
  const isNew = merchants.some(({ state }) => state === 'setup');
  const steps = useReadIf(canStart && isNew, '/api/v1/first-steps').outcome;
  const asked =
    steps?.type === 'ok' ? steps.value.items.filter(({ standing }) => standing !== 'left_out') : [];
  const done = asked.filter(({ standing }) => standing === 'done').length;
  return isNew ? (
    <Note>
      {settingsPage.notLive} {asked.length > 0 && startPage.done(done, asked.length)}{' '}
      <Link to="/settings/start">{startPage.goOn}</Link>
    </Note>
  ) : null;
}
