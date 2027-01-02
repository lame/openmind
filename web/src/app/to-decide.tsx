import { Link } from '@tanstack/react-router';
import { useAside } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { isDeskOnly, useMe } from '../parts/me.ts';

/** Leads to what someone proposed, while it waits for an answer. */
export function ToDecide() {
  const messages = useMessages();
  // With a PIN alone, at the desk, what is their own stays closed.
  const { outcome } = useAside(!isDeskOnly(useMe()), '/api/v1/change-sets');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  const open = items.filter(({ state }) => state === 'open').length;
  return open === 0 ? null : <Link to="/proposals">{messages.proposalsPage.link(open)}</Link>;
}
