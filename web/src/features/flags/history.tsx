import { useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Opens } from '../../ui/look.tsx';
import { Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { SettingWords } from './setting.tsx';
import { type Place, StepsForm } from './steps-form.tsx';
import { useWords } from './words.ts';

const PAGE = 50;

/** Every setting the flag had here, and the way back to each. */
export function History({ place }: { place: Place }) {
  const texts = useMessages().flagsPage;
  return (
    <Section title={texts.history}>
      <Opens title={texts.showHistory}>
        {() => <Changes key={place.environment} place={place} />}
      </Opens>
    </Section>
  );
}

function Changes({ place }: { place: Place }) {
  const { flag, environment } = place;
  const { texts, moment } = useWords(flag);
  const mayChange = can(useMe(), 'marketing.edit');
  const [before, setBefore] = useState<number>();
  const reading = useRead('/api/v1/flags/history', {
    key: flag.key,
    environment,
    ...(before !== undefined && { before }),
  });
  return (
    <Shown reading={reading}>
      {({ items }) => (
        <>
          {items.length === 0 && <p>{texts.neverSet}</p>}
          <List>
            {items.map(({ version, setting, note, changed_by_name, changed_at }) => (
              <Item
                key={version}
                actions={
                  mayChange &&
                  version !== flag[environment].version && (
                    <OpenForm
                      label={texts.setAgain}
                      said={`${texts.setAgain}: ${moment(changed_at)}`}
                    >
                      {(close, cancel) => (
                        <StepsForm
                          place={place}
                          steps={() => [{ type: 'replace', setting }]}
                          submit={texts.setAgain}
                          isWhole
                          close={close}
                          cancel={cancel}
                        >
                          <SettingWords flag={flag} setting={setting} says="steps" />
                          <Note>{texts.beginsAnew}</Note>
                        </StepsForm>
                      )}
                    </OpenForm>
                  )
                }
              >
                <strong>{moment(changed_at)}</strong>
                <Note>{[changed_by_name ?? texts.byItself, note].filter(Boolean).join(' · ')}</Note>
                <Opens title={texts.whatItWas}>
                  {() => <SettingWords flag={flag} setting={setting} says="steps" />}
                </Opens>
              </Item>
            ))}
          </List>
          <Row>
            {before !== undefined && (
              <Button
                quiet
                onPress={() => {
                  setBefore(undefined);
                }}
              >
                {texts.newest}
              </Button>
            )}
            {items.length === PAGE && (
              <Button
                quiet
                onPress={() => {
                  setBefore(items.at(-1)?.version);
                }}
              >
                {texts.older}
              </Button>
            )}
          </Row>
        </>
      )}
    </Shown>
  );
}
