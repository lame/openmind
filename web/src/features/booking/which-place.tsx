import { type ReactNode, useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Select } from '../../ui/field.tsx';
import { Row } from '../../ui/page.tsx';

/** Asks where the instructor is to come. */
export function WhichPlace({
  person,
  children,
}: {
  person: string;
  children: (place: string) => ReactNode;
}) {
  const texts = useMessages().bookingPage;
  const [chosen, setChosen] = useState<string>();
  return (
    <Shown reading={useRead('/api/v1/me/places', { person_id: person })}>
      {({ items }) => {
        const place =
          items.find(({ client_place_id }) => client_place_id === chosen) ?? items.at(-1);
        return (
          <>
            {place === undefined ? (
              <p>{texts.needsPlace}</p>
            ) : (
              <Select
                key={place.client_place_id}
                name="client_place_id"
                label={texts.place}
                value={place.client_place_id}
                choices={items.map((one) => [one.client_place_id, `${one.label}: ${one.address}`])}
                onPick={setChosen}
              />
            )}
            <Row>
              <AddPlace person={person} onAdded={setChosen} />
            </Row>
            {place !== undefined && children(place.client_place_id)}
          </>
        );
      }}
    </Shown>
  );
}

function AddPlace({ person, onAdded }: { person: string; onAdded: (place: string) => void }) {
  const texts = useMessages().bookingPage;
  return (
    <OpenForm label={texts.addPlace}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/me/places/add"
          read={(typed) => ({
            person_id: person,
            label: typed.text('label'),
            address: typed.text('address'),
          })}
          onDone={({ client_place_id }) => {
            onAdded(client_place_id);
            close();
          }}
          more={cancel}
        >
          <TextField name="label" required label={texts.placeLabel} hint={texts.placeLabelHint} />
          <LongTextField name="address" label={texts.address} hint={texts.addressHint} />
        </ActForm>
      )}
    </OpenForm>
  );
}
