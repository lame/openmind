import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note, Page } from '../../ui/page.tsx';

/** Who this instance belongs to. A new one points to its set-up. */
export function HomePage() {
  const messages = useMessages();
  const instance = useRead('/api/instance');
  const { outcome } = instance;
  if (outcome?.type === 'problem' && outcome.problem.code === 'not_set_up') {
    return (
      <Page title={messages.setUpPage.title}>
        <Note>{messages.problems.not_set_up}</Note>
        <Link to="/set-up">{messages.setUpPage.toSetUp}</Link>
      </Page>
    );
  }
  return outcome?.type === 'ok' ? (
    <Page title={outcome.value.name}>{null}</Page>
  ) : (
    <Page>
      <Shown reading={instance}>{() => null}</Shown>
    </Page>
  );
}
