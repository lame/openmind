import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { PhotoOf } from '../../parts/photo.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

/** What the front desk knows someone by, and each person they look after. */
export function OwnPhotos() {
  const texts = useMessages().photos;
  return (
    <Shown reading={useRead('/api/v1/me/photos')}>
      {({ items }) => (
        <Section title={items.length > 1 ? texts.yoursAndTheirs : texts.yours}>
          <Note>{texts.whyYours}</Note>
          <List>
            {items.map((one) => (
              <Item key={one.person_id}>
                <PhotoOf personId={one.person_id} name={one} photo={one.photo} by="self">
                  {items.length > 1 && <strong>{fullName(one)}</strong>}
                </PhotoOf>
              </Item>
            ))}
          </List>
        </Section>
      )}
    </Shown>
  );
}
