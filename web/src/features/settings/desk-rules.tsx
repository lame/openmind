import { useRead } from '../../api/hooks.ts';
import { isPercent, toBps } from '../../domain/percent.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Row } from '../../ui/page.tsx';

const MOST = 'rules.discount_most';

/** What the desk of one studio does by itself. */
export function DeskRules({ studioId, name }: { studioId: string; name: string }) {
  const messages = useMessages();
  const texts = messages.rulesPage;
  return (
    <Shown reading={useRead('/api/v1/studios/desk-rules', { studio_id: studioId })}>
      {({ rules, version }) => {
        const most = String(rules.discount_most / 100);
        return (
          <>
            <h3>{texts.desk}</h3>
            <List>
              <Item>
                {`${most}%`}
                <Note>{texts.mostOff}</Note>
              </Item>
            </List>
            <Row>
              <OpenForm
                label={messages.settingsPage.change}
                said={`${messages.settingsPage.change}: ${texts.desk}, ${name}`}
                title={`${texts.desk} · ${name}`}
              >
                {(close, cancel) => (
                  <ActForm
                    path="/api/v1/studios/desk-rules/set"
                    version={version}
                    needs={() => [MOST]}
                    misfits={(typed) => (isPercent(typed.text(MOST)) ? [] : [MOST])}
                    read={(typed, opened) => ({
                      studio_id: studioId,
                      version: opened,
                      rules: { discount_most: toBps(typed.text(MOST)) },
                    })}
                    onDone={close}
                    more={cancel}
                  >
                    <TextField
                      name={MOST}
                      label={texts.mostOff}
                      hint={texts.mostOffWhy}
                      value={most}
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
