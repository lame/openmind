import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Badge, Button, Note, Row, Section } from '../../ui/page.tsx';
import { codeOf, QrCode } from '../../ui/qr-code.tsx';
import style from './own-check-in.module.css';

type Studio = Schemas['StudioInfo'];

/** Whether clients check themselves in, and what the studio puts on its desk for it. */
export function OwnCheckIn() {
  const texts = useMessages().ownCheckInPage;
  const [studio, setStudio] = useState<string>();
  return (
    <Section title={texts.title}>
      <p>{texts.why}</p>
      <Note>{texts.when}</Note>
      <OpenStudio chosen={studio} may={['offer.edit']} onPick={setStudio}>
        {(one) => <OfStudio key={one.studio_id} studio={one} />}
      </OpenStudio>
    </Section>
  );
}

function OfStudio({ studio }: { studio: Studio }) {
  const texts = useMessages().ownCheckInPage;
  const { studio_id } = studio;
  return (
    <Shown reading={useRead('/api/v1/studios/booking-rules', { studio_id })}>
      {({ rules, version }) => {
        const isOn = rules.own_check_in === 'on';
        return (
          <>
            <Row>
              <span role="status">
                {isOn ? <Badge look="good">{texts.isOn}</Badge> : <Badge>{texts.isOff}</Badge>}
              </span>
              <ActButton
                path="/api/v1/studios/booking-rules/set"
                input={{
                  studio_id,
                  version,
                  rules: { ...rules, own_check_in: isOn ? 'off' : 'on' },
                }}
              >
                {isOn ? texts.turnOff : texts.turnOn}
              </ActButton>
            </Row>
            {isOn && <Sheet studio={studio} />}
          </>
        );
      }}
    </Shown>
  );
}

function Sheet({ studio: { studio_id, name, slug } }: { studio: Studio }) {
  const texts = useMessages().ownCheckInPage;
  const { origin, saveCode, print } = usePlatform();
  const [worked, setWorked] = useState(true);
  const address = `${origin}/here?studio=${studio_id}`;
  return (
    <>
      <Note>{texts.trust}</Note>
      <Section title={texts.sheet}>
        <div className={style['sheet']}>
          <h3>{texts.scan}</h3>
          <QrCode text={address} label={texts.codeOf(name)} />
          <p>{texts.how}</p>
          <p>{name}</p>
        </div>
        {!worked && <Alert>{texts.notSaved}</Alert>}
        <Note>{texts.address}</Note>
        <Note>{address}</Note>
        <Row>
          <Button onPress={print}>{texts.print}</Button>
          <Button
            quiet
            onPress={() => void saveCode(codeOf(address), `check-in-${slug}.png`).then(setWorked)}
          >
            {texts.save}
          </Button>
        </Row>
        <CopyButton text={address} label={texts.copy} />
      </Section>
      <Section title={texts.tag}>
        <ol>
          {texts.steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      </Section>
    </>
  );
}
