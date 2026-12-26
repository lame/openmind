import { both } from '../both.ts';

/** Signing in on a website of the studio's own. */
export const websites = both(
  {
    asks: (host: string) => `Sign in to ${host}`,
    signIn: 'Sign in here first. Then you go back to the website.',
    as: (person: string) => `You are signed in as ${person}.`,
    listed: (name: string) => `The studio lists this website as "${name}".`,
    may: 'It sees your name, your bookings and your passes, and can book for you.',
    beware: 'Go on only if you came from that website just now.',
    allow: (host: string) => `Go on to ${host}`,
    other: 'Not you? Sign out in your account first.',
    allowed: 'Done. You are on your way back.',
    yours: 'Websites where you are signed in',
    since: (day: string) => `Since ${day}`,
    end: 'Sign out of it',
  },
  {
    asks: (host) => `Entrar en ${host}`,
    signIn: 'Entra primero aquí. Después vuelves al sitio web.',
    as: (person) => `Entraste como ${person}.`,
    listed: (name) => `El estudio tiene este sitio web en su lista como "${name}".`,
    may: 'Ve tu nombre, tus reservas y tus pases, y puede reservar por ti.',
    beware: 'Sigue solo si acabas de llegar desde ese sitio web.',
    allow: (host) => `Seguir a ${host}`,
    other: '¿No eres tú? Primero cierra la sesión en tu cuenta.',
    allowed: 'Listo. Ya vas de regreso.',
    yours: 'Sitios web donde tienes la sesión abierta',
    since: (day) => `Desde ${day}`,
    end: 'Cerrar la sesión en ese sitio',
  },
);
