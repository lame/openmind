import type { ReactNode } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { fullName } from '../../domain/names.ts';
import { Item, List, Note, Row } from '../../ui/page.tsx';
import { type Staff, StaffOfAll } from './who-gives.tsx';

const WARN = 'rules.warn_hours';
const APPROVAL = 'rules.needs_approval';

/** What happens in one studio when someone cannot give their class. */
export function SubstituteRules({ studioId, name }: { studioId: string; name: string }) {
  const messages = useMessages();
  const texts = messages.substitutesPage;
  return (
    <Shown reading={useRead('/api/v1/studios/substitute-rules', { studio_id: studioId })}>
      {({ rules, version }) => {
        const approval = rules.needs_approval ? 'yes' : 'no';
        return (
          <>
            <h3>{texts.rules}</h3>
            <List>
              <Item>
                {texts.approvals[approval]}
                <Note>{texts.approval}</Note>
              </Item>
              <Item>
                {rules.warn_hours}
                <Note>{texts.warn}</Note>
              </Item>
            </List>
            <Row>
              <OpenForm
                label={messages.settingsPage.change}
                said={`${messages.settingsPage.change}: ${texts.rules}, ${name}`}
                title={`${texts.rules} · ${name}`}
              >
                {(close, cancel) => (
                  <ActForm
                    path="/api/v1/studios/substitute-rules/set"
                    version={version}
                    wholes={[WARN]}
                    read={(typed, opened) => ({
                      studio_id: studioId,
                      version: opened,
                      rules: {
                        needs_approval: typed.text(APPROVAL) === 'yes',
                        warn_hours: typed.number(WARN),
                      },
                    })}
                    onDone={close}
                    more={cancel}
                  >
                    <SelectField
                      name={APPROVAL}
                      label={texts.approval}
                      value={approval}
                      choices={(['no', 'yes'] as const).map((one) => [one, texts.approvals[one]])}
                    />
                    <TextField
                      name={WARN}
                      type="number"
                      label={texts.warn}
                      value={rules.warn_hours}
                    />
                  </ActForm>
                )}
              </OpenForm>
            </Row>
          </>
        );
      }}
    </Shown>
  );
}

/** Who can give a class, a course or a workshop. */
export function WhoCanGive({ serviceId, name }: { serviceId: string; name: string }) {
  const messages = useMessages();
  const texts = messages.substitutesPage;
  return (
    <OpenForm label={texts.whoCan} said={texts.whoCanFor(name)} title={texts.whoCanFor(name)}>
      {(close, cancel) => (
        <Teachers>
          {(staff, listed) => (
            <ActForm
              path="/api/v1/services/teachers/set"
              read={(typed) => ({ service_id: serviceId, person_ids: typed.all('person_ids') })}
              onDone={close}
              more={cancel}
            >
              <Note>{texts.whoCanWhy}</Note>
              <ChoicesField
                kind="any"
                name="person_ids"
                label={texts.whoCan}
                chosen={listed.find(({ service_id }) => service_id === serviceId)?.person_ids ?? []}
                choices={staff.map((one) => [one.person_id, fullName(one)] as const)}
              />
            </ActForm>
          )}
        </Teachers>
      )}
    </OpenForm>
  );
}

type Listed = readonly { readonly service_id: string; readonly person_ids: readonly string[] }[];

function Teachers({ children }: { children: (staff: Staff, listed: Listed) => ReactNode }) {
  const places = useRead('/api/v1/places');
  const teachers = useRead('/api/v1/services/teachers');
  return (
    <Shown reading={places}>
      {({ items }) => {
        const open = items.filter(({ state }) => state !== 'closed');
        return (
          <StaffOfAll studios={open.map(({ studio }) => studio.studio_id)}>
            {(staff) => (
              <Shown reading={teachers}>{({ items: listed }) => children(staff, listed)}</Shown>
            )}
          </StaffOfAll>
        );
      }}
    </Shown>
  );
}
