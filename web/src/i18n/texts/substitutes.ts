import type { Schemas } from '../../api/client.ts';
import { both } from '../both.ts';

type States = Readonly<Record<Schemas['SubstituteState'], string>>;

const states: States = {
  open: 'Nobody has said yes yet',
  waiting: 'Waits for a manager',
  found: 'Someone has it',
  over: 'Over',
};
const estados: States = {
  open: 'Nadie ha dicho que sí todavía',
  waiting: 'Falta que lo acepte alguien de gestión',
  found: 'Ya hay quien la dé',
  over: 'Terminada',
};

export const substitutes = both(
  {
    title: 'Substitutes',
    what: 'Classes that need someone else to give them. The first yes counts.',
    nothing: 'No class needs a substitute.',
    states,
    insteadOf: (name: string) => `Instead of ${name}`,
    saidYes: (name: string) => `${name} said yes`,
    note: (note: string) => `Note: ${note}`,
    free: (names: string) => `Can still say yes: ${names}`,
    nobodyFree: 'Nobody else who can give it is free then.',
    saidNo: (names: string) => `Not possible: ${names}`,
    yes: 'I can give it',
    no: 'I cannot',
    takeBack: 'Take back my yes',
    accept: (name: string) => `Give it to ${name}`,
    refuse: 'Look for someone else',
    stop: 'Stop looking',
    sayYes: (thing: string) => `I can give it: ${thing}`,
    sayNo: (thing: string) => `I cannot: ${thing}`,
    sayTakeBack: (thing: string) => `Take back my yes: ${thing}`,
    sayAccept: (name: string, thing: string) => `Give it to ${name}: ${thing}`,
    sayRefuse: (thing: string) => `Look for someone else: ${thing}`,
    sayStop: (thing: string) => `Stop looking: ${thing}`,
    nowYours: 'This class is yours now. Thank you!',
    nowWaits: 'Thank you! A manager has yet to agree. Then it is in your schedule.',
    nowNo: 'Thank you for the answer.',
    nowGiven: 'They give the class now, and the schedule shows it.',
    nowOn: 'The search goes on without them.',
    nowStopped: 'Nobody is asked any more. The class stays with whoever had it.',
    find: 'Find a substitute',
    ask: 'Ask everyone who can',
    askWhy:
      'Everyone who can give this class and is free then is asked. Until someone says yes, the class stays as it is.',
    noteField: 'Note',
    noteHint:
      'Everyone who is asked can read it, and so can the desk and managers. Leave out anything about health.',
    asked: (count: number) =>
      count === 0
        ? 'Nobody who can give it is free then. The managers are told.'
        : count === 1
          ? '1 person can give it and is asked.'
          : `${count} people can give it and are asked.`,
    looking: 'A substitute is being looked for.',
    toList: 'See who can',
    rules: 'Substitutes',
    approval: 'When someone says yes',
    approvals: { no: 'The class is theirs at once', yes: 'A manager has to agree first' },
    warn: 'Tell managers when nobody has said yes, hours before the class',
    whoCan: 'Who can give it',
    whoCanFor: (name: string) => `Who can give it: ${name}`,
    whoCanWhy:
      'They are asked when a class needs a substitute. With nobody ticked, all instructors are.',
  },
  {
    title: 'Sustituciones',
    what: 'Clases que necesitan que otra persona las dé. Cuenta el primer sí.',
    nothing: 'Ninguna clase necesita sustitución.',
    states: estados,
    insteadOf: (name) => `En lugar de ${name}`,
    saidYes: (name) => `${name} dijo que sí`,
    note: (note) => `Nota: ${note}`,
    free: (names) => `Todavía pueden decir que sí: ${names}`,
    nobodyFree: 'Nadie más que pueda darla está libre a esa hora.',
    saidNo: (names) => `No pueden: ${names}`,
    yes: 'Puedo darla',
    no: 'No puedo',
    takeBack: 'Retirar mi sí',
    accept: (name) => `Dársela a ${name}`,
    refuse: 'Buscar a otra persona',
    stop: 'Dejar de buscar',
    sayYes: (thing) => `Puedo darla: ${thing}`,
    sayNo: (thing) => `No puedo: ${thing}`,
    sayTakeBack: (thing) => `Retirar mi sí: ${thing}`,
    sayAccept: (name, thing) => `Dársela a ${name}: ${thing}`,
    sayRefuse: (thing) => `Buscar a otra persona: ${thing}`,
    sayStop: (thing) => `Dejar de buscar: ${thing}`,
    nowYours: 'Esta clase ahora es tuya. ¡Gracias!',
    nowWaits: '¡Gracias! Falta que lo acepte alguien de gestión. Después aparecerá en tu horario.',
    nowNo: 'Gracias por responder.',
    nowGiven: 'Ahora da la clase esa persona, y ya aparece en el horario.',
    nowOn: 'Seguimos buscando sin esa persona.',
    nowStopped: 'Ya no preguntamos a nadie. La clase sigue con quien la tenía.',
    find: 'Buscar sustitución',
    ask: 'Preguntar a quienes puedan',
    askWhy:
      'Preguntamos a todas las personas que pueden dar esta clase y están libres. Hasta que alguien diga que sí, la clase sigue como está.',
    noteField: 'Nota',
    noteHint:
      'La leen todas las personas a quienes preguntamos, la recepción y quienes gestionan. No escribas nada sobre salud.',
    asked: (count) =>
      count === 0
        ? 'Nadie que pueda darla está libre a esa hora. Avisamos a quienes gestionan.'
        : count === 1
          ? '1 persona puede darla y le preguntamos.'
          : `${count} personas pueden darla y les preguntamos.`,
    looking: 'Buscamos a alguien que la dé.',
    toList: 'Ver quién puede',
    rules: 'Sustituciones',
    approval: 'Cuando alguien dice que sí',
    approvals: {
      no: 'La clase es suya enseguida',
      yes: 'Primero tiene que aceptarlo alguien de gestión',
    },
    warn: 'Avisar a quienes gestionan si nadie dijo que sí, horas antes de la clase',
    whoCan: 'Quién puede darla',
    whoCanFor: (name) => `Quién puede darla: ${name}`,
    whoCanWhy:
      'Les preguntamos cuando una clase necesita sustitución. Si no marcas a nadie, preguntamos a todos los que enseñan.',
  },
);
