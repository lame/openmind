import { can, type Me } from '../../parts/me.ts';

const PARTS = [
  { to: '/settings/company', name: 'company', needs: 'company.edit' },
  { to: '/settings/studios', name: 'studios', needs: 'offer.edit' },
  { to: '/settings/offer', name: 'offer', needs: 'offer.edit' },
  { to: '/settings/private', name: 'private', needs: 'offer.edit' },
  { to: '/settings/rules', name: 'rules', needs: 'offer.edit' },
  { to: '/settings/forms', name: 'forms', needs: 'offer.edit' },
  {
    to: '/settings/products',
    name: 'products',
    needs: 'offer.edit',
    or: 'money.edit',
  },
  { to: '/settings/payments', name: 'payments', needs: 'connections.edit' },
  { to: '/settings/connections', name: 'connections', needs: 'connections.edit' },
  { to: '/settings/texts', name: 'texts', needs: 'connections.edit' },
  { to: '/settings/team', name: 'team', needs: 'roles.edit' },
  { to: '/settings/clients', name: 'clients', needs: 'people.edit' },
  { to: '/settings/websites', name: 'websites', needs: 'company.edit' },
  { to: '/settings/programs', name: 'programs', needs: 'company.edit' },
  { to: '/settings/import', name: 'imports', needs: 'company.edit' },
  { to: '/settings/export', name: 'exports', needs: 'company.edit' },
  { to: '/settings/moving', name: 'moving', needs: 'company.edit', isOwnerOnly: true },
  { to: '/settings/variables', name: 'variables', needs: 'connections.edit' },
  { to: '/settings/backups', name: 'backups', needs: 'upkeep.act' },
  { to: '/settings/health', name: 'health', needs: 'upkeep.act' },
  { to: '/settings/start', name: 'start', needs: 'company.edit' },
] as const;

const isOwner = (me: Me | null | undefined): boolean =>
  me?.roles.some(
    ({ role, studio_id }) => studio_id == null && role.type === 'named' && role.role === 'owner',
  ) ?? false;

/** The parts of the settings that this person may change. */
export const settingsFor = (me: Me | null | undefined) =>
  PARTS.filter((part) => {
    const mayEdit = can(me, part.needs) || ('or' in part && can(me, part.or));
    const isOwnerPart = 'isOwnerOnly' in part && part.isOwnerOnly;
    return mayEdit && (!isOwnerPart || isOwner(me));
  });
