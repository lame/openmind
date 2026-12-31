import { both } from '../both.ts';

export const videosOffice = both(
  {
    title: 'Manage the videos',
    all: 'All videos',
    toClients: 'What clients see',
    manage: 'Manage the videos',
    notSetUp:
      'No account at Cloudflare that keeps videos is set up here yet. It needs the ID of the account and a key for Stream.',
    toVariables: 'Set it up',
    add: 'Add a video',
    file: 'File',
    fileHint: 'At most 30 GB and 10 hours. Keep this page open until all of it is there.',
    goesOn: 'This one was on its way already. It goes on where it stopped.',
    send: 'Send',
    sending: 'Sending the video',
    sent: (percent: number) => `${percent}% sent`,
    arrived: 'All of it is there. It is being made ready.',
    stopped:
      'The connection was lost. Press Send again, or choose the same file later, and it goes on where it stopped.',
    name: 'Title',
    description: 'Description',
    none: 'There is no video yet.',
    states: {
      uploading: 'Not all of it has arrived',
      processing: 'Being made ready',
      ready: 'Ready',
      failed: 'Did not work',
      archived: 'Removed',
    },
    percent: (percent: number) => `${percent}%`,
    failedWhy: 'The file never came or could not be read. Remove it and send it again.',
    who: 'Who may watch',
    access: {
      everyone: 'Everyone, also without signing in',
      chosen: 'Only those chosen here',
    },
    nobody: 'Nobody yet',
    products: 'Whoever has one of these',
    noProducts: 'Nothing that is for sale opens a video yet.',
    people: 'These clients too',
    addPerson: 'Find a client by name, email or phone',
    withPeople: (count: number) => (count === 1 ? '1 client' : `${count} clients`),
    usual: 'New videos',
    usualWhy: 'Who may watch a video that is added from now on. It can be changed for each one.',
    changeUsual: 'Change for new videos',
    change: 'Change',
    look: 'Watch',
    removeWhy: 'It is deleted for good, here and at Cloudflare.',
    bringIn: 'Take over videos at Cloudflare',
    bringInWhy:
      'For videos that were in the account before. Nobody can watch one until you say who may, and pages that show it with a plain address show it no longer.',
    broughtIn: (count: number) =>
      count === 0
        ? 'There was none to take over.'
        : count === 1
          ? '1 video taken over.'
          : `${count} videos taken over.`,
  },
  {
    title: 'Administrar los videos',
    all: 'Todos los videos',
    toClients: 'Lo que ven los clientes',
    manage: 'Administrar los videos',
    notSetUp:
      'Aquí todavía no está configurada una cuenta de Cloudflare que guarde videos. Hace falta el ID de la cuenta y una clave para Stream.',
    toVariables: 'Configurarla',
    add: 'Agregar un video',
    file: 'Archivo',
    fileHint: 'Máximo 30 GB y 10 horas. Deja esta página abierta hasta que haya llegado todo.',
    goesOn: 'Este ya estaba en camino. Sigue donde se quedó.',
    send: 'Enviar',
    sending: 'Enviando el video',
    sent: (percent: number) => `${percent}% enviado`,
    arrived: 'Ya llegó todo. Se está preparando.',
    stopped:
      'Se perdió la conexión. Presiona Enviar otra vez, o elige el mismo archivo más tarde, y sigue donde se quedó.',
    name: 'Título',
    description: 'Descripción',
    none: 'Todavía no hay ningún video.',
    states: {
      uploading: 'Todavía no ha llegado todo',
      processing: 'Se está preparando',
      ready: 'Listo',
      failed: 'No funcionó',
      archived: 'Quitado',
    },
    percent: (percent: number) => `${percent}%`,
    failedWhy: 'El archivo nunca llegó o no se pudo leer. Quítalo y envíalo otra vez.',
    who: 'Quién puede verlo',
    access: {
      everyone: 'Todos, también sin entrar',
      chosen: 'Solo quienes se eligen aquí',
    },
    nobody: 'Todavía nadie',
    products: 'Quien tenga uno de estos',
    noProducts: 'Todavía no hay nada a la venta que abra un video.',
    people: 'También estos clientes',
    addPerson: 'Busca un cliente por nombre, correo o teléfono',
    withPeople: (count: number) => (count === 1 ? '1 cliente' : `${count} clientes`),
    usual: 'Videos nuevos',
    usualWhy: 'Quién puede ver un video que se agregue desde ahora. Se puede cambiar en cada uno.',
    changeUsual: 'Cambiar para los nuevos',
    change: 'Cambiar',
    look: 'Ver',
    removeWhy: 'Se borra para siempre, aquí y en Cloudflare.',
    bringIn: 'Tomar los videos de Cloudflare',
    bringInWhy:
      'Para los videos que ya estaban en la cuenta. Nadie puede ver uno hasta que digas quién, y las páginas que lo muestran con una dirección simple dejan de mostrarlo.',
    broughtIn: (count: number) =>
      count === 0
        ? 'No había ninguno.'
        : count === 1
          ? '1 video tomado.'
          : `${count} videos tomados.`,
  },
);
