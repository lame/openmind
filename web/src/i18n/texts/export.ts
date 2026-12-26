import { both } from '../both.ts';

export const exports = both(
  {
    title: 'Take everything along',
    why: 'All that your studio keeps here is yours, at any time and for free. The files hold names and addresses of your clients, so keep them somewhere safe. Every owner sees who took them.',
    start: 'Begin',
    listsWhy:
      'One file for each list, which a spreadsheet opens and another Openmind takes in under “Move here”. They can be saved for one day.',
    save: 'Save',
    saveIt: (list: string) => `Save ${list}`,
    read: (rows: number) => `${rows} rows read. Keep this page open.`,
    saved: (files: number) => (files === 1 ? 'Saved.' : `Saved as ${files} files.`),
    everything: 'Everything else',
    everythingWhy:
      'One file with every table: settings, rules, forms, messages, the books and all else. It is for a developer or an assistant to read. Passwords, keys and whatever else only opens doors stay here.',
    allTables: 'All tables',
    withSensitive: 'All tables, with answers to forms and sensitive notes',
    media: 'Pictures and videos',
    noMedia: 'There are none.',
    before: 'Who took everything along',
    never: 'Nobody yet.',
    by: (name: string, moment: string) => `${name}, ${moment}`,
  },
  {
    title: 'Llevarte todo',
    why: 'Todo lo que tu estudio guarda aquí es tuyo, en cualquier momento y gratis. Los archivos tienen nombres y direcciones de tus clientes, así que guárdalos en un lugar seguro. Todos los dueños ven quién se los llevó.',
    start: 'Empezar',
    listsWhy:
      'Un archivo por cada lista, que una hoja de cálculo abre y que otro Openmind recibe en “Mudarte aquí”. Se pueden guardar durante un día.',
    save: 'Guardar',
    saveIt: (list: string) => `Guardar ${list}`,
    read: (rows: number) => `${rows} filas leídas. Deja esta página abierta.`,
    saved: (files: number) => (files === 1 ? 'Guardado.' : `Guardado en ${files} archivos.`),
    everything: 'Todo lo demás',
    everythingWhy:
      'Un archivo con todas las tablas: ajustes, reglas, formularios, mensajes, la contabilidad y todo lo demás. Es para que lo lea un desarrollador o un asistente. Las contraseñas, las llaves y lo que solo abre puertas se quedan aquí.',
    allTables: 'Todas las tablas',
    withSensitive: 'Todas las tablas, con respuestas a formularios y notas delicadas',
    media: 'Fotos y videos',
    noMedia: 'No hay ninguno.',
    before: 'Quién se llevó todo',
    never: 'Nadie todavía.',
    by: (name: string, moment: string) => `${name}, ${moment}`,
  },
);
