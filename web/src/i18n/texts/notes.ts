import { both } from '../both.ts';

export const notes = both(
  {
    title: 'Notes',
    write: 'Write a note',
    none: 'Nothing is written down yet.',
    hidden: 'There are more notes that are not for your role.',
    text: 'What to remember',
    textHint: 'The client does not see it here, but may ask for all that is kept about them.',
    audience: 'Who may read it',
    audiences: {
      all_staff: 'Everyone who works with them',
      instructors: 'Their instructors and managers',
      managers: 'Managers only',
    },
    sensitive: 'It is about their health',
    sensitiveHint:
      'Then only managers and their instructors read it. The desk and programs never do.',
    isSensitive: 'About health',
    pin: 'Show it at check-in',
    isPinned: 'Shown at check-in',
    change: 'Change',
    changeOf: (text: string) => `Change the note: ${text}`,
    remove: 'Remove',
    removeOf: (text: string) => `Remove the note: ${text}`,
    about: (name: string) => `Notes about ${name}`,
  },
  {
    title: 'Notas',
    write: 'Escribir una nota',
    none: 'Todavía no hay nada anotado.',
    hidden: 'Hay más notas que no son para tu función.',
    text: 'Qué recordar',
    textHint: 'El cliente no la ve aquí, pero puede pedir todo lo que se guarda sobre él.',
    audience: 'Quién puede leerla',
    audiences: {
      all_staff: 'Todos los que trabajan con esta persona',
      instructors: 'Sus instructores y los gerentes',
      managers: 'Solo los gerentes',
    },
    sensitive: 'Es sobre su salud',
    sensitiveHint:
      'Entonces solo la leen los gerentes y sus instructores. La recepción y los programas, nunca.',
    isSensitive: 'Sobre su salud',
    pin: 'Mostrarla al registrar la llegada',
    isPinned: 'Se muestra al registrar la llegada',
    change: 'Cambiar',
    changeOf: (text) => `Cambiar la nota: ${text}`,
    remove: 'Quitar',
    removeOf: (text) => `Quitar la nota: ${text}`,
    about: (name) => `Notas sobre ${name}`,
  },
);
