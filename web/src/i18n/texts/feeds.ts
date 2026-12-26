import { both } from '../both.ts';

/** Posts on the studio's own website, in the marketing hub. */
export const feedsPage = both(
  {
    title: 'Website feed',
    mean: 'Shows what you posted at Instagram or another network on your own website. Visitors are not tracked, and it follows by itself when you post again.',
    fromHere:
      'It shows posts that went out through this page and have a picture. Reading older ones from the network comes once it is connected.',
    none: 'There is no feed yet.',
    needsChannel: 'Add a channel first, under Channels.',
    make: 'Make a feed',
    channel: 'Posts of',
    name: 'Name',
    nameHint: 'Only you see it. Such as Home page.',
    hashtag: 'Only with this hashtag',
    hashtagHint: 'Leave it empty for all posts.',
    most: 'How many posts at most',
    mostHint: 'From 1 to 24.',
    layout: 'How it looks',
    layouts: { grid: 'In rows and columns', row: 'One row to swipe through' },
    atMost: (most: number) => (most === 1 ? 'The newest post' : `The newest ${String(most)} posts`),
    follows: 'Websites that have this feed follow within a few minutes.',
    remove: 'Remove the feed',
    removes: 'It disappears from every website that has it. Your posts stay where they are.',
    putIt: 'Put it on your website',
    putItMeans:
      'Paste this where the feed should be. What stands between the tags is shown until the posts are there.',
    placeholder: 'See our posts',
    copy: 'Copy the code',
    choose: 'Choose the posts',
    noPosts: 'Nothing to show yet. Posts appear here once they are out and have a picture.',
    shown: 'On the website',
    hidden: 'Hidden',
    waits: 'There is no room for it',
    hide: 'Hide',
    showAgain: 'Show again',
    noWords: 'A post without words',
  },
  {
    title: 'Galería web',
    mean: 'Muestra en tu propio sitio web lo que publicaste en Instagram u otra red. No se rastrea a los visitantes, y se actualiza sola cuando vuelves a publicar.',
    fromHere:
      'Muestra las publicaciones que salieron desde esta página y tienen una foto. Las anteriores se podrán leer de la red cuando esté conectada.',
    none: 'Todavía no hay ninguna galería.',
    needsChannel: 'Primero agrega un canal, en Canales.',
    make: 'Crear una galería',
    channel: 'Publicaciones de',
    name: 'Nombre',
    nameHint: 'Solo tú lo ves. Por ejemplo, Página de inicio.',
    hashtag: 'Solo con este hashtag',
    hashtagHint: 'Déjalo vacío para mostrar todas.',
    most: 'Cuántas publicaciones como máximo',
    mostHint: 'De 1 a 24.',
    layout: 'Cómo se ve',
    layouts: { grid: 'En filas y columnas', row: 'Una fila para deslizar' },
    atMost: (most: number) =>
      most === 1
        ? 'La publicación más reciente'
        : `Las ${String(most)} publicaciones más recientes`,
    follows: 'Los sitios web que tienen esta galería se actualizan en unos minutos.',
    remove: 'Quitar la galería',
    removes:
      'Desaparece de todos los sitios web que la tienen. Tus publicaciones se quedan donde están.',
    putIt: 'Ponla en tu sitio web',
    putItMeans:
      'Pega esto donde quieras la galería. Lo que está entre las etiquetas se muestra hasta que lleguen las publicaciones.',
    placeholder: 'Mira nuestras publicaciones',
    copy: 'Copiar el código',
    choose: 'Elegir las publicaciones',
    noPosts:
      'Todavía no hay nada que mostrar. Las publicaciones aparecen aquí cuando ya salieron y tienen una foto.',
    shown: 'En el sitio web',
    hidden: 'Oculta',
    waits: 'No cabe',
    hide: 'Ocultar',
    showAgain: 'Volver a mostrar',
    noWords: 'Una publicación sin texto',
  },
);
