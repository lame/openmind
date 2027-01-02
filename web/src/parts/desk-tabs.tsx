import { useMessages } from '../i18n/context.ts';
import { TitleTabs } from '../ui/page.tsx';
import { type Destination, menuFor } from './destinations.ts';
import { useHas } from './has.ts';
import { can, useMe } from './me.ts';
import { ToDestination } from './to-destination.tsx';

/** What someone at the desk goes back and forth between. */
export function useDeskPages(): readonly Destination[] {
  const pages = menuFor(useMe(), useHas()).find(({ group }) => group === 'desk')?.pages ?? [];
  return pages.length < 2 ? [] : pages;
}

/** From one page of the desk to another with one press, in the line of the title. */
export function DeskTabs() {
  const { groups, myDay } = useMessages().staffMenu;
  const me = useMe();
  const pages = useDeskPages();
  return pages.length === 0 ? null : (
    <TitleTabs label={can(me, 'bookings.edit') ? groups.desk : myDay}>
      {pages.map((one) => (
        <ToDestination key={one.key} one={one} />
      ))}
    </TitleTabs>
  );
}

/** For the page that they stand on in place of its title, and nothing where there is only one. */
export function useDeskHead() {
  return useDeskPages().length === 0 ? undefined : <DeskTabs />;
}
