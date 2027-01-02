import { both } from '../both.ts';

/** How people sign in, as staff see it. */
export const accounts = both(
  {
    title: 'Sign-in accounts',
    why: 'Everyone who has signed in, here or on your websites. Open someone to help them or to keep them out. Colleagues are here only if you give roles.',
    counts: (all: number, signedIn: number, blocked: number) =>
      `${String(all)} can sign in · ${String(signedIn)} are signed in now · ${String(blocked)} are kept out`,
    show: 'Show',
    shows: { recent: 'Who came last', blocked: 'Who is kept out' },
    nobody: 'Nobody.',
    first: (most: number) => `Only the first ${String(most)} are here. Find others under Clients.`,
    never: 'Never signed in',
    lastSeen: (at: string) => `Last here ${at}`,
    signedIn: 'Signed in now',
    blocked: 'Kept out',
    worksHere: 'Works here',
    section: 'Sign-in',
    ways: 'Signs in with',
    noWay:
      'They have not signed in with an email yet. A code to any address that stands above lets them in. Without one, they cannot sign in.',
    password: 'Password',
    secondWays: {
      authenticator: 'Authenticator app',
      passkey: 'Passkey',
      recovery_code: 'Recovery codes',
    },
    signedInAt: 'Signed in on',
    nowhere: 'Nowhere',
    staffOnly:
      'This person works here. Only someone who gives roles can see and change how they sign in, and only an owner for an owner. It also takes a second factor.',
    signOut: 'Sign out everywhere',
    signsOut:
      'They are signed out here and on your websites, and can sign in again. Programs that act for them are stopped.',
    reset: 'They lost their phone',
    resets:
      'This takes away their passkeys, their authenticator app and their recovery codes, signs them out, and stops the programs that act for them. Then a password or a code by email is enough to get in. Be sure that it is really them who asks. Every address of theirs gets an email about it.',
    resetsColleague:
      'This takes away their passkeys, their authenticator app, their recovery codes and their password, signs them out, and stops the programs that act for them. Then only a code to the email below opens their account. Be sure that it is really them who asks. Every address of theirs gets an email about it.',
    ownEmail: 'The email they sign in with',
    ownEmailHint:
      'Ask them for it, and do not copy it from this page: whoever got into their account may have changed it there.',
    resetIsStuck:
      'If it cannot be done now, keep them out first. Nobody gets in then, and a payment that is still open comes to its end. Do it again after that, and let them in again. If the email belongs to a client here, take it away from that client first.',
    resetNow: 'Take them away',
    block: 'Keep them out',
    blocks:
      'They are signed out everywhere and can no longer sign in, here or on your websites. Programs that act for them are stopped. Their bookings and passes stay as they are.',
    reason: 'Why',
    reasonHint: 'Only your team sees it.',
    allow: 'Let them in again',
    blockedBy: (who: string, at: string) => `Kept out by ${who}, ${at}.`,
    blockedAt: (at: string) => `Kept out since ${at}.`,
  },
  {
    title: 'Cuentas de acceso',
    why: 'Todas las personas que han entrado, aquí o en tus sitios web. Abre a alguien para ayudarle o para no dejarle entrar. Tus colegas aparecen solo si tú das los roles.',
    counts: (all, signedIn, blocked) =>
      `${String(all)} pueden entrar · ${String(signedIn)} tienen la sesión abierta · ${String(blocked)} no pueden entrar`,
    show: 'Mostrar',
    shows: { recent: 'Quién vino de último', blocked: 'Quién no puede entrar' },
    nobody: 'Nadie.',
    first: (most) =>
      `Aquí están solo las primeras ${String(most)} personas. Busca a las demás en Clientes.`,
    never: 'Nunca ha entrado',
    lastSeen: (at) => `Última vez aquí: ${at}`,
    signedIn: 'Sesión abierta',
    blocked: 'No puede entrar',
    worksHere: 'Trabaja aquí',
    section: 'Cómo entra',
    ways: 'Entra con',
    noWay:
      'Todavía no ha entrado con un correo. Puede entrar con un código a cualquier correo que esté arriba. Si no hay ninguno, no puede entrar.',
    password: 'Contraseña',
    secondWays: {
      authenticator: 'Aplicación de autenticación',
      passkey: 'Llave de acceso',
      recovery_code: 'Códigos de recuperación',
    },
    signedInAt: 'Sesión abierta en',
    nowhere: 'Ningún lugar',
    staffOnly:
      'Esta persona trabaja aquí. Solo alguien que da los roles puede ver y cambiar cómo entra, y para un dueño solo otro dueño. También hace falta un segundo paso.',
    signOut: 'Cerrar todas sus sesiones',
    signsOut:
      'Se cierran sus sesiones aquí y en tus sitios web, y puede entrar de nuevo. Los programas que actúan por esa persona se detienen.',
    reset: 'Perdió su teléfono',
    resets:
      'Esto quita sus llaves de acceso, su aplicación de autenticación y sus códigos de recuperación, cierra sus sesiones y detiene los programas que actúan por esa persona. Después basta una contraseña o un código por correo para entrar. Asegúrate de que de verdad es esa persona quien lo pide. Cada correo suyo recibe un aviso.',
    resetsColleague:
      'Esto quita sus llaves de acceso, su aplicación de autenticación, sus códigos de recuperación y su contraseña, cierra sus sesiones y detiene los programas que actúan por esa persona. Después solo un código al correo de abajo abre su cuenta. Asegúrate de que de verdad es esa persona quien lo pide. Cada correo suyo recibe un aviso.',
    ownEmail: 'El correo con el que entra',
    ownEmailHint:
      'Pregúntaselo y no lo copies de esta página: quien haya entrado en su cuenta puede haberlo cambiado ahí.',
    resetIsStuck:
      'Si ahora no se puede, primero no dejes entrar a esa persona. Así nadie entra, y un pago que sigue abierto llega a su fin. Después hazlo de nuevo y déjala entrar otra vez. Si el correo es de un cliente aquí, quítaselo primero a ese cliente.',
    resetNow: 'Quitarlos',
    block: 'No dejar entrar',
    blocks:
      'Se cierran todas sus sesiones y ya no puede entrar, ni aquí ni en tus sitios web. Los programas que actúan por esa persona se detienen. Sus reservas y pases se quedan como están.',
    reason: 'Por qué',
    reasonHint: 'Solo lo ve tu equipo.',
    allow: 'Dejar entrar de nuevo',
    blockedBy: (who, at) => `No puede entrar. Lo decidió ${who}, ${at}.`,
    blockedAt: (at) => `No puede entrar desde ${at}.`,
  },
);
