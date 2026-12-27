import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note } from '../../ui/page.tsx';

type Reader = Schemas['CardReaderInfo'];
type Studio = Schemas['StudioInfo'];

/** The readers in the Stripe account of a seller, and in which studio each stands. */
export function CardReadersOf({ merchantId, name }: { merchantId: string; name: string }) {
  const texts = useMessages().readerPage;
  return (
    <OpenForm label={texts.readers} title={`${texts.readers}: ${name}`} isShow>
      {() => <Readers merchantId={merchantId} />}
    </OpenForm>
  );
}

function Readers({ merchantId }: { merchantId: string }) {
  const texts = useMessages().readerPage;
  const { outcome } = useRead('/api/v1/places');
  const places = outcome?.type === 'ok' ? outcome.value.items : [];
  const studios = places.map(({ studio }) => studio);
  return (
    <>
      <p>{texts.readersWhy}</p>
      <Shown reading={useRead('/api/v1/card-readers', { merchant_id: merchantId })}>
        {({ items, no_answer }) => (
          <>
            {no_answer != null && <Note>{texts.noAnswer[no_answer]}</Note>}
            {no_answer == null && items.length === 0 && <Note>{texts.none}</Note>}
            <List>
              {items.map((reader) => (
                <OneReader
                  key={reader.known_as}
                  merchantId={merchantId}
                  reader={reader}
                  studios={studios}
                />
              ))}
            </List>
          </>
        )}
      </Shown>
    </>
  );
}

function OneReader({
  merchantId,
  reader: { known_as, name, is_online, place },
  studios,
}: {
  merchantId: string;
  reader: Reader;
  studios: readonly Studio[];
}) {
  const texts = useMessages().readerPage;
  const stands = studios.find(({ studio_id }) => studio_id === place?.studio_id);
  const where = place == null ? texts.nowhere : texts.standsIn(stands?.name ?? '');
  return (
    <Item
      actions={
        place != null && (
          <ActButton
            path="/api/v1/card-readers/remove"
            input={{ reader_id: place.reader_id }}
            said={texts.removeThis(name)}
          >
            {texts.remove}
          </ActButton>
        )
      }
    >
      {name}
      <Note>{`${is_online ? texts.isOn : texts.isOff} · ${where}`}</Note>
      {(place == null || studios.length > 1) && (
        <Place
          merchantId={merchantId}
          knownAs={known_as}
          studios={studios}
          now={place?.studio_id}
        />
      )}
    </Item>
  );
}

function Place({
  merchantId,
  knownAs,
  studios,
  now = studios[0]?.studio_id ?? '',
}: {
  merchantId: string;
  knownAs: string;
  studios: readonly Studio[];
  now: string | undefined;
}) {
  const texts = useMessages().readerPage;
  return (
    <ActForm
      path="/api/v1/card-readers/place"
      submit={texts.place}
      read={(typed) => ({
        merchant_id: merchantId,
        known_as: knownAs,
        studio_id: typed.text('studio_id'),
      })}
    >
      <SelectField
        name="studio_id"
        label={texts.where}
        value={now}
        choices={studios.map(({ studio_id, name }) => [studio_id, name])}
      />
    </ActForm>
  );
}
