import { both } from '../both.ts';

/** What everyone reads about the videos. Those for who looks after them are in `videos-office.ts`. */
export const videos = both(
  {
    title: 'Videos',
    none: 'There is no video to watch yet.',
    watch: 'Watch',
    minutes: (minutes: number) => (minutes === 1 ? '1 minute' : `${minutes} minutes`),
    comesWith: (names: string) => `Comes with ${names}.`,
    notYet: 'Not open to you yet. Ask the studio.',
    toPrices: 'See the prices',
    signIn: 'Sign in to see the videos that are open to you.',
    signInHere: 'Sign in',
    notSetUp: 'The videos are away for now. Please try again later.',
  },
  {
    title: 'Videos',
    none: 'Todavía no hay ningún video para ver.',
    watch: 'Ver',
    minutes: (minutes: number) => (minutes === 1 ? '1 minuto' : `${minutes} minutos`),
    comesWith: (names: string) => `Incluido con ${names}.`,
    notYet: 'Todavía no está abierto para ti. Pregúntale al estudio.',
    toPrices: 'Ver los precios',
    signIn: 'Entra para ver los videos que están abiertos para ti.',
    signInHere: 'Entrar',
    notSetUp: 'Los videos no están disponibles por ahora. Inténtalo más tarde.',
  },
);
