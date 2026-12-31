import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Note } from '../../ui/page.tsx';

type Site = Schemas['SiteInfo'];

const SET = '/api/v1/sites/build/set';

/** How the last start of the build went. Nothing for a website that has none. */
export function BuildNote({ build }: { build: Site['build'] | undefined }) {
  const texts = useMessages().websitesPage;
  const language = useLanguage();
  if (!build) {
    return null;
  }
  const time = new Intl.DateTimeFormat(language, { dateStyle: 'medium', timeStyle: 'short' });
  const at = typeof build.at === 'string' ? time.format(new Date(build.at)) : '';
  return <Note>{texts.buildIs[build.state](build.host, at)}</Note>;
}

/** For pages that are built ahead: where their build is started. */
export function Build({
  site: { site_id, name, build },
  onDone,
  more,
}: {
  site: Site;
  onDone: () => void;
  more: ReactNode;
}) {
  const texts = useMessages().websitesPage;
  return (
    <>
      <Note>{texts.buildWhy}</Note>
      <BuildNote build={build} />
      <ActForm
        path={SET}
        read={(typed) => ({ site_id, address: typed.text('address') })}
        onDone={onDone}
        more={more}
      >
        <TextField name="address" label={texts.buildAt} hint={texts.buildAtHint} />
      </ActForm>
      {build && (
        <ActButton
          path={SET}
          input={{ site_id, address: null }}
          said={texts.stopBuildOf(name)}
          onDone={onDone}
        >
          {texts.stopBuild}
        </ActButton>
      )}
    </>
  );
}
