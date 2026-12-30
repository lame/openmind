import type { Schemas } from '../../api/client.ts';
import { both } from '../both.ts';

type App = Schemas['LinkedApp'];
type Provider = Schemas['AppProvider'];
type Trouble = Schemas['LinkTrouble'];

interface Texts {
  title: string;
  why: string;
  /** What each app gives, in one sentence. */
  gives: Readonly<Partial<Record<App, string>>>;
  connect: string;
  connectTo: (app: string) => string;
  again: string;
  againTo: (app: string) => string;
  disconnect: string;
  disconnectFrom: (app: string) => string;
  /** What happens to the right that the person gave there. */
  disconnectWhy: Readonly<Record<Provider, string>>;
  key: string;
  keyFor: (app: string) => string;
  /** Only for those that have keys. */
  keySteps: Readonly<Partial<Record<Provider, string>>>;
  keyField: string;
  notConnected: string;
  account: (name: string) => string;
  begins: string;
  lastWorked: (when: string) => string;
  newer: string;
  trouble: Readonly<Record<Trouble, string>>;
  /** What a person can do about something that an app did not take. */
  refusedHelp: Readonly<Partial<Record<App, string>>>;
  /** In a deployment for tests. */
  isTest: string;
  needsApp: (provider: string) => string;
  how: string;
  howFor: (provider: string) => string;
  steps: Readonly<Record<Provider, readonly string[]>>;
  returnAddress: string;
  enterIt: string;
  elsewhere: string;
  stripe: string;
  twilio: string;
  networks: string;
  returning: string;
  saidNo: string;
  over: string;
  /** Another account of the same app is connected. */
  other: string;
  back: string;
  backToWeek: string;
}

/** The apps of others that the studio connects. */
export const connections = both<Texts>(
  {
    title: 'Connected apps',
    why: 'Press Connect, say yes at the app, and it works. You can disconnect at any time.',
    gives: {
      google_calendar:
        'Your open classes in a Google calendar of their own, kept up to date by itself. Private sessions and names of clients never go there. It fills once your studio is live.',
      google_drive:
        'A folder in your Google Drive with the money report of each month that is over, as a table for Google Sheets or Excel. If several companies sell at your studios, the reports of all of them are there. Only sums go there, never a client. Everyone who can open the folder sees them.',
      mailchimp:
        'Clients who agreed to news, in the first audience of your account, with their name and language. Who unsubscribes there gets no more news from here either, and the other way round. It begins once your studio is live.',
    },
    connect: 'Connect',
    connectTo: (app) => `Connect ${app}`,
    again: 'Connect again',
    againTo: (app) => `Connect again: ${app}`,
    disconnect: 'Disconnect',
    disconnectFrom: (app) => `Disconnect ${app}`,
    disconnectWhy: {
      google:
        'We stop sending, give back what you allowed us, and then forget the keys. What is there already stays in your account.',
      mailchimp:
        'We read once more who unsubscribed, then forget the key. If Mailchimp asks you to connect again, do that first, or the last ones who unsubscribed there are not known here. What is there already stays in your account. To end the right at Mailchimp too, open your account there and look under "Connected sites" or "API keys".',
    },
    key: 'Use a key',
    keyFor: (app) => `Connect ${app} with a key`,
    keySteps: {
      mailchimp:
        'In Mailchimp, open your profile, then Extras, then API keys. Make a key there and paste it here.',
    },
    keyField: 'API key',
    notConnected: 'Not connected',
    account: (name) => `Connected to ${name}`,
    begins: 'The first work starts within a minute.',
    lastWorked: (when) => `It last worked on ${when}.`,
    newer: 'This app can do more now. Connect it again to get it.',
    trouble: {
      not_reached: 'The app does not answer at the moment. We keep trying.',
      signed_out: 'The app no longer lets us in. Connect it again.',
      place_gone:
        'What we wrote in was deleted there, so we stopped. Connect it again to start a new one.',
      turned_off_there:
        'The registered app may not use this part of the provider yet. Turn it on there. We keep trying.',
      not_registered:
        'The app registered with the provider is missing in the settings of this installation. Enter it there again.',
      refused: 'The app did not take some of what we sent. We keep trying.',
      our_fault: 'Something went wrong on our side. Your other apps are not affected.',
    },
    refusedHelp: {
      mailchimp:
        'Someone who once unsubscribed at Mailchimp and agreed again here can only come back through the sign-up form of your audience there.',
    },
    isTest:
      'This is a deployment for tests, but what you connect is real: it writes in that account and takes people out of it. Connect only accounts for tests.',
    needsApp: (provider) =>
      `Before anyone can connect, an app has to be registered with ${provider} once.`,
    how: 'How to register it',
    howFor: (provider) => `Register an app with ${provider}`,
    steps: {
      google: [
        'Open console.cloud.google.com, make a project, and turn on the Google Calendar API and the Google Drive API in it.',
        'Set up the Google Auth Platform there. With Google Workspace choose "Internal". Otherwise choose "External" and publish the app, because Google ends the connections of an app in testing after 7 days.',
        'Make a client of the kind "Web application", and enter the address below as its redirect URI.',
        'Enter the client ID and the client secret here, under Variables and secrets.',
      ],
      mailchimp: [
        'In Mailchimp, open your profile, then Extras, then Registered apps, and register an app.',
        'Enter the address below as its redirect URI.',
        'Enter the client ID and the client secret here, under Variables and secrets.',
      ],
    },
    returnAddress: 'Redirect URI',
    enterIt: 'Enter the ID and the secret',
    elsewhere: 'Connected on other pages',
    stripe: 'Stripe, to take cards',
    twilio: 'Twilio, to send text messages',
    networks: 'Instagram and other networks',
    returning: 'Connecting…',
    saidNo: 'Nothing was connected, because you did not say yes there.',
    other:
      'Another account of this app is connected. Disconnect it first, then connect the new one.',
    over: 'This visit is over, or was begun in another browser. Start again from the page with the apps.',
    back: 'To the connected apps',
    backToWeek: 'To your week',
  },
  {
    title: 'Apps conectadas',
    why: 'Pulsa Conectar, di que sí en la app y ya funciona. Puedes desconectarla cuando quieras.',
    gives: {
      google_calendar:
        'Tus clases abiertas en un calendario de Google propio, que se mantiene al día solo. Las sesiones privadas y los nombres de clientes nunca van ahí. Se llena cuando tu estudio está en marcha.',
      google_drive:
        'Una carpeta en tu Google Drive con el informe de dinero de cada mes terminado, como tabla para Google Sheets o Excel. Si varias empresas venden en tus estudios, están los informes de todas. Solo van sumas, nunca un cliente. Quien puede abrir la carpeta las ve.',
      mailchimp:
        'Clientes que aceptaron recibir noticias, en la primera audiencia de tu cuenta, con su nombre e idioma. Quien se da de baja allí tampoco recibe más noticias desde aquí, y al revés. Empieza cuando tu estudio está en marcha.',
    },
    connect: 'Conectar',
    connectTo: (app) => `Conectar ${app}`,
    again: 'Conectar de nuevo',
    againTo: (app) => `Conectar de nuevo: ${app}`,
    disconnect: 'Desconectar',
    disconnectFrom: (app) => `Desconectar ${app}`,
    disconnectWhy: {
      google:
        'Dejamos de enviar, devolvemos el permiso que nos diste y luego olvidamos las claves. Lo que ya está allí se queda en tu cuenta.',
      mailchimp:
        'Leemos una vez más quién se dio de baja y luego olvidamos la clave. Si Mailchimp te pide conectar de nuevo, hazlo antes, o aquí no se sabrá de los últimos que se dieron de baja allí. Lo que ya está allí se queda en tu cuenta. Para quitar el permiso también en Mailchimp, abre tu cuenta allí y busca "Connected sites" o "API keys".',
    },
    key: 'Usar una clave',
    keyFor: (app) => `Conectar ${app} con una clave`,
    keySteps: {
      mailchimp:
        'En Mailchimp, abre tu perfil, luego Extras y luego API keys. Crea una clave allí y pégala aquí.',
    },
    keyField: 'Clave de API',
    notConnected: 'Sin conectar',
    account: (name) => `Conectada a ${name}`,
    begins: 'El primer trabajo empieza en menos de un minuto.',
    lastWorked: (when) => `Funcionó por última vez el ${when}.`,
    newer: 'Esta app ahora puede hacer más. Conéctala de nuevo para tenerlo.',
    trouble: {
      not_reached: 'La app no responde en este momento. Seguimos intentando.',
      signed_out: 'La app ya no nos deja entrar. Conéctala de nuevo.',
      place_gone:
        'Allí borraron el lugar donde escribíamos, así que paramos. Conéctala de nuevo para empezar otro.',
      turned_off_there:
        'La app registrada todavía no puede usar esta parte del proveedor. Actívala allí. Seguimos intentando.',
      not_registered:
        'La app registrada con el proveedor falta en los ajustes de esta instalación. Ponla allí de nuevo.',
      refused: 'La app no aceptó una parte de lo que enviamos. Seguimos intentando.',
      our_fault: 'Algo salió mal de nuestro lado. Tus otras apps siguen igual.',
    },
    refusedHelp: {
      mailchimp:
        'Quien se dio de baja en Mailchimp y volvió a aceptar aquí solo puede volver por el formulario de suscripción de tu audiencia allí.',
    },
    isTest:
      'Este es un despliegue de prueba, pero lo que conectas es real: escribe en esa cuenta y saca a personas de ella. Conecta solo cuentas de prueba.',
    needsApp: (provider) =>
      `Antes de que alguien pueda conectar, hay que registrar una app con ${provider} una vez.`,
    how: 'Cómo registrarla',
    howFor: (provider) => `Registrar una app con ${provider}`,
    steps: {
      google: [
        'Abre console.cloud.google.com, crea un proyecto y activa en él la Google Calendar API y la Google Drive API.',
        'Configura allí la Google Auth Platform. Con Google Workspace elige "Interno". Si no, elige "Externo" y publica la app, porque Google termina a los 7 días las conexiones de una app en prueba.',
        'Crea un cliente del tipo "Aplicación web" y pon la dirección de abajo como URI de redirección.',
        'Pon aquí el ID y el secreto del cliente, en Variables y secretos.',
      ],
      mailchimp: [
        'En Mailchimp, abre tu perfil, luego Extras y luego Registered apps, y registra una app.',
        'Pon la dirección de abajo como URI de redirección.',
        'Pon aquí el ID y el secreto del cliente, en Variables y secretos.',
      ],
    },
    returnAddress: 'URI de redirección',
    enterIt: 'Poner el ID y el secreto',
    elsewhere: 'Conectadas en otras páginas',
    stripe: 'Stripe, para cobrar con tarjeta',
    twilio: 'Twilio, para enviar mensajes de texto',
    networks: 'Instagram y otras redes',
    returning: 'Conectando…',
    saidNo: 'No se conectó nada, porque allí no dijiste que sí.',
    other: 'Hay otra cuenta de esta app conectada. Desconéctala primero y luego conecta la nueva.',
    over: 'Esta visita terminó o empezó en otro navegador. Empieza de nuevo desde la página de las apps.',
    back: 'A las apps conectadas',
    backToWeek: 'A tu semana',
  },
);
