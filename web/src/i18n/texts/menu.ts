import { both } from '../both.ts';

const groups = {
  home: 'Home',
  desk: 'Desk',
  schedule: 'Schedule',
  clients: 'Clients',
  money: 'Money',
  team: 'Team',
  marketing: 'Marketing',
  settings: 'Settings',
};
const grupos: typeof groups = {
  home: 'Inicio',
  desk: 'Recepción',
  schedule: 'Horario',
  clients: 'Clientes',
  money: 'Dinero',
  team: 'Equipo',
  marketing: 'Marketing',
  settings: 'Ajustes',
};

/** The menu of the staff, and their first page. */
export const menu = both(
  {
    groups,
    myDay: 'My day',
    more: 'More',
    /** What opens the pages of a group, for who listens. */
    pagesOf: (group: string) => `${group}: pages`,
    publicPage: 'What everyone sees',
    needsYou: 'Needs you',
    nothingNeeds: 'Nothing waits for you.',
    today: 'Today',
    wholeDay: 'The whole day',
    requests: (number: number) =>
      number === 1
        ? '1 person asks for a private session'
        : `${number} people ask for a private session`,
    substitutes: (number: number) =>
      number === 1 ? '1 class needs a substitute' : `${number} classes need a substitute`,
    weeks: (number: number) =>
      number === 1 ? '1 week of hours to approve' : `${number} weeks of hours to approve`,
    posts: (number: number) => (number === 1 ? '1 post to approve' : `${number} posts to approve`),
  },
  {
    groups: grupos,
    myDay: 'Mi día',
    more: 'Más',
    pagesOf: (group) => `${group}: páginas`,
    publicPage: 'Lo que ven todos',
    needsYou: 'Te esperan',
    nothingNeeds: 'No hay nada pendiente.',
    today: 'Hoy',
    wholeDay: 'Todo el día',
    requests: (number) =>
      number === 1
        ? '1 persona pide una sesión privada'
        : `${number} personas piden una sesión privada`,
    substitutes: (number) =>
      number === 1 ? '1 clase necesita reemplazo' : `${number} clases necesitan reemplazo`,
    weeks: (number) =>
      number === 1 ? '1 semana de horas por aprobar' : `${number} semanas de horas por aprobar`,
    posts: (number) =>
      number === 1 ? '1 publicación por aprobar' : `${number} publicaciones por aprobar`,
  },
);
