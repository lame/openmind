import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ChoicesField, SelectField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useStaff } from '../../parts/staff.ts';
import { usePriceText } from './visit-prices.tsx';

type Plan = Schemas['OptionPlan'];
type Product = Schemas['ProductInfo'];

export const ownPrice = (person: string): string => `own_price.${person}`;

export type Staff = ReturnType<typeof useStaff>['staff'];

/**
 * Everyone who works in any of these, once. Each studio has a list of its own to read. Nothing is
 * shown before all are there, because who is not in the list could not stay chosen.
 */
export function StaffOfAll({
  studios: [studio, ...others],
  found = [],
  children,
}: {
  studios: readonly string[];
  found?: Staff;
  children: (staff: Staff) => ReactNode;
}) {
  return studio === undefined ? (
    children(found)
  ) : (
    <StaffToo studio={studio} others={others} found={found}>
      {children}
    </StaffToo>
  );
}

function StaffToo({
  studio,
  others,
  found,
  children,
}: {
  studio: string;
  others: readonly string[];
  found: Staff;
  children: (staff: Staff) => ReactNode;
}) {
  const { staff, reading } = useStaff(studio);
  const more = staff.filter((one) => !found.some(({ person_id }) => person_id === one.person_id));
  return (
    <Shown reading={reading}>
      {() => (
        <StaffOfAll studios={others} found={[...found, ...more]}>
          {children}
        </StaffOfAll>
      )}
    </Shown>
  );
}

export function WhoGives({
  plan,
  staff,
  products,
}: {
  plan: Plan;
  staff: Staff;
  products: readonly Product[];
}) {
  const texts = useMessages().optionsPage;
  const priceText = usePriceText();
  const before = (person: string) => plan.staff.find(({ person_id }) => person_id === person);
  const gone = plan.staff.filter(
    (one) => !staff.some(({ person_id }) => person_id === one.person_id),
  );
  // To leave someone out is for the reader to decide, also someone whose name is not told any more.
  const people = [
    ...staff.map((one) => [one.person_id, fullName(one)] as const),
    ...gone.map(({ person_id }) => [person_id, texts.leftTeam] as const),
  ];
  return (
    <>
      <ChoicesField
        kind="any"
        name="option.staff"
        label={texts.staff}
        chosen={plan.staff.map(({ person_id }) => person_id)}
        choices={people}
      />
      {products.length > 1 &&
        people.map(([person, name]) => (
          <SelectField
            key={person}
            name={ownPrice(person)}
            label={texts.ownPrice(name)}
            value={before(person)?.own_product_id ?? ''}
            choices={[
              ['', texts.samePrice],
              ...products.map((product) => [product.product_id, priceText(product)] as const),
            ]}
          />
        ))}
    </>
  );
}
