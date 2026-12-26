import { both } from '../both.ts';

/** A/B tests, in the marketing hub. */
export const testsPage = both(
  {
    title: 'A/B tests',
    mean: 'Show some visitors other words on a part of your site, and see what works better. The site asks for that part by its name, so whoever looks after the site connects it once. Prices are never tested.',
    none: 'There are no tests yet.',
    make: 'Make a test',
    name: 'Name of the test',
    slot: 'Name of the part',
    slotHint: 'Such as home-heading. Small letters and dashes.',
    goal: 'What a visitor should do',
    goals: { clicked: 'Click the button', schedule_seen: 'Look at the schedule' },
    goalDays: 'Days in which it counts',
    goalDaysHint: 'After they saw it. From 1 to 60.',
    moves: 'Show the better version to more visitors, day by day',
    movesMean:
      'Every version keeps at least 10 percent. More visitors get what works, but the answer can take longer and is a little less exact.',
    moving: 'Once the counts say something, the shares move to the better version once a day.',
    howLong: 'How long will it take?',
    visitorsAWeek: 'Visitors to that part in a week',
    visitorsAWeekHint: 'Your site statistics know it. A guess helps too.',
    rateNow: 'How many of 100 visitors do it today',
    reckon: 'Work it out',
    takes: (weeks: number) =>
      `About ${weeks} weeks. Then a change of a fifth is found in four of five tests. A bigger change shows sooner.`,
    aboutWeeks: (weeks: number) => `About ${weeks} weeks`,
    overTwoYears: 'More than two years',
    takesTooLong: (time: string) =>
      `${time}, to find a change of a fifth. More than three months is not worth it. Test a part that more people see, or something that they do more often.`,
    movesTake: 'Because its shares move, this test can take longer.',
    neverShows: 'With a 0, no test can ever find a difference.',
    fromEarlier:
      'An earlier test of this part filled in what is here. Change it if you know better.',
    cannotTell: 'Fill in both numbers, and we tell you how long it will take.',
    nameHint: 'If the page has its own words, use the name it knows.',
    inOne: (field: string, wrong: string) => `In one of the versions, ${field}: ${wrong}`,
    words: 'See the words',
    ownWords: 'The page has its own words for it.',
    taken: 'Another test goes on in this part. End that one first, also if it is paused.',
    present: 'What is there now',
    presentMeans: 'It is shown whenever something is wrong.',
    other: (number: number) => `Version ${number}`,
    share: 'Visitors who see it, in percent',
    shareHint: 'At least 10.',
    wrongShares: 'Each version needs at least 10 percent, and all together no more than 100.',
    heading: 'Heading',
    headingHint: 'Leave the words empty if the page has its own.',
    text: 'Text',
    button: 'Button',
    link: 'Where the button leads',
    linkHint: 'It begins with https://.',
    more: 'Add a version',
    fewer: 'Take the last version away',
    states: {
      draft: 'Not started',
      running: 'Running',
      paused: 'Paused',
      decided: 'Decided',
      cancelled: 'Stopped',
    },
    start: 'Start it',
    starts:
      'Visitors see the versions from now on. They stay as they are until the test ends. While you are signed in, you see what was there before.',
    goOn: 'Go on',
    pause: 'Pause it',
    pauses: 'Everyone sees what was there before, and nobody new is counted.',
    decide: 'Pick the winner',
    decides: 'The test ends. Everyone sees this version until another test runs in that part.',
    winner: 'Winner',
    stop: 'Stop it',
    stops: 'The test ends without a winner. Everyone sees what was there before.',
    version: 'Version',
    shareShort: 'Share',
    seen: 'Saw it',
    reached: 'Did it',
    rate: 'Rate',
    tooEarly: (visitors: number, said: string, days: number) => {
      const people = visitors === 1 ? '1 more visitor' : `${said} more visitors`;
      const time = days === 1 ? '1 more day' : `${days} more days`;
      const needs = [visitors > 0 && people, days > 0 && time].filter(Boolean).join(' and ');
      return `Too early to say. It needs at least ${needs}.`;
    },
    leaning: (name: string, chance: string) =>
      `Nothing is certain yet. In front is “${name}”: the chance that it is the best is ${chance}.`,
    found: (name: string, chance: string) =>
      `“${name}” works best. The chance of that is ${chance}.`,
    noDifference:
      'No clear difference was found, and waiting longer is not worth it. Pick the one you like.',
    decided: (name: string) =>
      `“${name}” was picked. Everyone sees it until another test runs in that part.`,
    stopped: 'It ended without a winner.',
    /** How likely, when it can be said in tenths of a percent. */
    about: (chance: string) => chance,
    over: (chance: string) => `more than ${chance}`,
  },
  {
    title: 'Pruebas A/B',
    mean: 'Muestra otras palabras a algunos visitantes en una parte de tu sitio y mira qué funciona mejor. El sitio pide esa parte por su nombre, así que quien lo cuida la conecta una sola vez. Los precios nunca se prueban.',
    none: 'Todavía no hay pruebas.',
    make: 'Hacer una prueba',
    name: 'Nombre de la prueba',
    slot: 'Nombre de la parte',
    slotHint: 'Por ejemplo home-heading. Letras minúsculas y guiones.',
    goal: 'Qué debe hacer un visitante',
    goals: { clicked: 'Tocar el botón', schedule_seen: 'Ver el horario' },
    goalDays: 'Días en los que cuenta',
    goalDaysHint: 'Después de verlo. De 1 a 60.',
    moves: 'Mostrar la mejor versión a más visitantes, día a día',
    movesMean:
      'Cada versión conserva al menos el 10 por ciento. Más visitantes ven lo que funciona, pero la respuesta puede tardar más y es un poco menos exacta.',
    moving: 'En cuanto los números digan algo, las partes pasan a la mejor versión una vez al día.',
    howLong: '¿Cuánto va a tardar?',
    visitorsAWeek: 'Visitantes de esa parte en una semana',
    visitorsAWeekHint: 'Lo sabe la estadística de tu sitio. También sirve un cálculo aproximado.',
    rateNow: 'Cuántos de cada 100 visitantes lo hacen hoy',
    reckon: 'Calcularlo',
    takes: (weeks) =>
      `Unas ${weeks} semanas. Así se encuentra un cambio de una quinta parte en cuatro de cada cinco pruebas. Un cambio más grande se nota antes.`,
    aboutWeeks: (weeks) => `Unas ${weeks} semanas`,
    overTwoYears: 'Más de dos años',
    takesTooLong: (time) =>
      `${time}, para encontrar un cambio de una quinta parte. Más de tres meses no vale la pena. Prueba una parte que vea más gente, o algo que hagan más a menudo.`,
    movesTake: 'Como sus partes cambian, esta prueba puede tardar más.',
    neverShows: 'Con un 0, ninguna prueba puede encontrar una diferencia.',
    fromEarlier:
      'Una prueba anterior de esta parte llenó lo que ves aquí. Cámbialo si sabes algo mejor.',
    cannotTell: 'Llena los dos números y te decimos cuánto va a tardar.',
    nameHint: 'Si la página tiene sus propias palabras, usa el nombre que ella conoce.',
    inOne: (field, wrong) => `En una de las versiones, ${field}: ${wrong}`,
    words: 'Ver las palabras',
    ownWords: 'La página tiene sus propias palabras para ella.',
    taken: 'Hay otra prueba en esta parte. Termínala primero, también si está en pausa.',
    present: 'Lo que hay ahora',
    presentMeans: 'Se muestra siempre que algo falla.',
    other: (number) => `Versión ${number}`,
    share: 'Visitantes que la ven, en porcentaje',
    shareHint: 'Al menos 10.',
    wrongShares: 'Cada versión necesita al menos el 10 por ciento, y todas juntas no más de 100.',
    heading: 'Encabezado',
    headingHint: 'Deja las palabras vacías si la página tiene las suyas.',
    text: 'Texto',
    button: 'Botón',
    link: 'Adónde lleva el botón',
    linkHint: 'Empieza con https://.',
    more: 'Agregar una versión',
    fewer: 'Quitar la última versión',
    states: {
      draft: 'Sin iniciar',
      running: 'En marcha',
      paused: 'En pausa',
      decided: 'Decidida',
      cancelled: 'Detenida',
    },
    start: 'Iniciarla',
    starts:
      'Desde ahora los visitantes ven las versiones. No cambian hasta que termine la prueba. Mientras tengas la sesión iniciada, tú ves lo que había antes.',
    goOn: 'Seguir',
    pause: 'Pausarla',
    pauses: 'Todos ven lo que había antes y no se cuenta a nadie nuevo.',
    decide: 'Elegir la ganadora',
    decides: 'La prueba termina. Todos ven esta versión hasta que haya otra prueba en esa parte.',
    winner: 'Ganadora',
    stop: 'Detenerla',
    stops: 'La prueba termina sin ganadora. Todos ven lo que había antes.',
    version: 'Versión',
    shareShort: 'Parte',
    seen: 'La vieron',
    reached: 'Lo hicieron',
    rate: 'Tasa',
    tooEarly: (visitors, said, days) => {
      const people = visitors === 1 ? '1 visitante más' : `${said} visitantes más`;
      const time = days === 1 ? '1 día más' : `${days} días más`;
      const needs = [visitors > 0 && people, days > 0 && time].filter(Boolean).join(' y ');
      return `Es pronto para saberlo. Faltan al menos ${needs}.`;
    },
    leaning: (name, chance) =>
      `Todavía no es seguro. Va adelante «${name}»: la probabilidad de que sea la mejor es ${chance}.`,
    found: (name, chance) =>
      `«${name}» funciona mejor. La probabilidad de que así sea es ${chance}.`,
    noDifference:
      'No se encontró una diferencia clara y no vale la pena esperar más. Elige la que te guste.',
    decided: (name) => `Se eligió «${name}». Todos la ven hasta que haya otra prueba en esa parte.`,
    stopped: 'Terminó sin ganadora.',
    about: (chance) => `del ${chance}`,
    over: (chance) => `de más del ${chance}`,
  },
);
