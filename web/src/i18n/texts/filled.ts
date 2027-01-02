import { both } from '../both.ts';

export const filled = both(
  {
    open: 'Open',
    signedName: 'Name typed as signature',
    signedAt: 'When',
    byGuardian: 'Someone who looks after them signed it.',
    paper: 'It was signed on paper.',
    onPaper: 'It is on the paper.',
    noAnswer: 'No answer',
    hidden: 'You can’t see this answer.',
    pagesHidden: 'There is a scan, but you can’t see it, because a question on it is private.',
    page: (at: number, all: number) => `Page ${at} of ${all}`,
    pdf: (at: number, all: number) => `Page ${at} of ${all}: a PDF, opens in a new tab`,
  },
  {
    open: 'Abrir',
    signedName: 'Nombre escrito como firma',
    signedAt: 'Cuándo',
    byGuardian: 'Lo firmó alguien que cuida de esta persona.',
    paper: 'Se firmó en papel.',
    onPaper: 'Está en el papel.',
    noAnswer: 'Sin respuesta',
    hidden: 'No puedes ver esta respuesta.',
    pagesHidden: 'Hay un escaneo, pero no puedes verlo, porque una de sus preguntas es privada.',
    page: (at, all) => `Página ${at} de ${all}`,
    pdf: (at, all) => `Página ${at} de ${all}: un PDF, se abre en otra pestaña`,
  },
);
