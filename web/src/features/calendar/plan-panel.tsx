import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { useOfficeOptions } from '../../parts/staff.ts';
import { Onward } from '../../ui/page.tsx';
import { type Leaving, SidePanel } from '../../ui/side-panel.tsx';
import type { Session, StaffLine } from './columns.ts';
import { PlanBody } from './plan-body.tsx';
import type { Moving } from './use-moving.ts';
import type { PlanOpen, Planning } from './use-planning.ts';

interface PlanPanelProps {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
  readonly open: PlanOpen;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly planning: Planning;
  readonly moving: Moving;
  readonly leaving: Leaving;
}

function readyFor(input: {
  readonly offerRead: boolean;
  readonly mayBook: boolean;
  readonly optionsRead: boolean;
  readonly canEdit: boolean;
  readonly seriesRead: boolean;
}): boolean {
  if (!input.offerRead) {
    return false;
  }
  if (input.mayBook && !input.optionsRead) {
    return false;
  }
  return !input.canEdit || input.seriesRead;
}

const classServicesOf = (services: ReturnType<typeof useOffer>['services'], canEdit: boolean) =>
  canEdit ? services.filter(({ kind }) => kind !== 'appointment' && kind !== 'rental') : [];

/** The panel in which a class or a private session is planned. */
export function PlanPanel(props: PlanPanelProps) {
  const { studio, staff, sessions, open, canEdit, mayBook, planning, moving, leaving } = props;
  const messages = useMessages();
  const texts = messages.schedulePage;
  const offer = useOffer();
  const office = useOfficeOptions();
  const { outcome } = useRead('/api/v1/series', { studio_id: studio.studio_id });
  const series = outcome?.type === 'ok' ? outcome.value.items : [];
  const isReady = readyFor({
    offerRead: offer.isRead,
    mayBook,
    optionsRead: office.reading.outcome !== undefined,
    canEdit,
    seriesRead: outcome !== undefined,
  });
  if (!isReady) {
    return null;
  }
  const classes = classServicesOf(offer.services, canEdit);
  const options = mayBook ? office.options : [];
  const title = canEdit ? texts.plan : messages.deskPage.bookPrivate;
  return (
    <SidePanel title={title} closing={messages.close} onClose={planning.close} leaving={leaving}>
      {classes.length === 0 && options.length === 0 ? (
        <>
          <p>{texts.noServices}</p>
          <Onward>
            <Link to="/settings/offer">{texts.toOffer}</Link>
          </Onward>
        </>
      ) : (
        <PlanBody
          key={open.id}
          studio={studio}
          staff={staff}
          sessions={sessions}
          classes={classes}
          options={options}
          series={series}
          nameOf={offer.nameOf}
          nameOfOption={office.nameOf}
          open={open}
          canEdit={canEdit}
          mayBook={mayBook}
          planning={planning}
          moving={moving}
          leaving={leaving}
          onClose={planning.close}
        />
      )}
    </SidePanel>
  );
}
