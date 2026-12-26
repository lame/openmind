import { both } from '../both.ts';

/** Clients who bring a friend. */
export const referralsPage = both(
  {
    title: 'Bring a friend',
    promise: (off: string, reward: string) =>
      `Your friend gets ${off} the first purchase. You get ${reward} of credit a day after they first come.`,
    at: (seller: string, promise: string) => `${seller}: ${promise}`,
    start: 'Get my link',
    share:
      'Send this link to a friend, or tell them your code. It works for people who are new here.',
    code: (code: string) => `Your code: ${code}`,
    copyLink: 'Copy the link',
    copyCode: (code: string) => `Copy the code: ${code}`,
    waiting: (count: number) =>
      count === 1 ? '1 friend bought, no credit yet' : `${count} friends bought, no credit yet`,
    came: (count: number) => (count === 1 ? '1 friend came' : `${count} friends came`),
    earned: (money: string) => `${money} of credit for you`,
    over: 'There is no new offer at the moment. What you were promised still counts.',
    tab: 'Friends',
    heading: 'Clients who bring a friend',
    mean: 'Each client finds a link of their own in their account. A friend who is new here pays less for the first purchase. The client gets credit a day after the friend first comes.',
    isOn: 'It is on',
    isOff: 'It is off. Nobody can bring a friend now.',
    gives: (off: string, reward: string) =>
      `The friend gets ${off}, the client ${reward} of credit.`,
    set: 'Set what it gives',
    setOf: (seller: string) => `Set what it gives: ${seller}`,
    on: 'Clients can bring friends',
    off: (currency: string) => `Off the friend’s first purchase, in % or ${currency}`,
    offHint: (amount: string) => `Such as 10% or ${amount}.`,
    reward: (currency: string) => `Credit for the client, in ${currency}`,
    rewardHint:
      'In the books this is a cost. Whoever was brought before keeps the earlier promise.',
    whoSets: 'Someone who may change the prices sets what it gives.',
    nobody: 'Nobody has brought a friend yet.',
    friends: (count: number, said: string) =>
      count === 1 ? '1 friend bought' : `${said} friends bought`,
    income: (money: string) => `${money} came in`,
    given: (money: string) => `${money} given as a discount`,
    rewards: (money: string, count: number, said: string) =>
      count === 1
        ? `${money} given as credit, for 1 friend`
        : `${money} given as credit, for ${said} friends`,
    broughtBy: (name: string) => `Brought by ${name}`,
    states: {
      waiting: (money: string) => `${money} of credit to come, once the buyer has come`,
      rewarded: (money: string) => `${money} of credit given`,
      refused: () => 'no credit, as the money went back',
    },
  },
  {
    title: 'Trae a una amistad',
    promise: (off, reward) =>
      `Tu amistad recibe ${off} en su primera compra. Tú recibes ${reward} de crédito un día después de que venga por primera vez.`,
    at: (seller, promise) => `${seller}: ${promise}`,
    start: 'Obtener mi enlace',
    share:
      'Envía este enlace a una amistad o dile tu código. Sirve para quien viene por primera vez.',
    code: (code) => `Tu código: ${code}`,
    copyLink: 'Copiar el enlace',
    copyCode: (code) => `Copiar el código: ${code}`,
    waiting: (count) =>
      count === 1
        ? '1 amistad compró, aún sin crédito'
        : `${count} amistades compraron, aún sin crédito`,
    came: (count) => (count === 1 ? '1 amistad vino' : `${count} amistades vinieron`),
    earned: (money) => `${money} de crédito para ti`,
    over: 'Por ahora no hay una oferta nueva. Lo que se te prometió sigue en pie.',
    tab: 'Amistades',
    heading: 'Clientes que traen a una amistad',
    mean: 'Cada cliente encuentra un enlace propio en su cuenta. La amistad que viene por primera vez paga menos en su primera compra. El cliente recibe crédito un día después de que ella venga por primera vez.',
    isOn: 'Está activado',
    isOff: 'Está desactivado. Ahora nadie puede traer a una amistad.',
    gives: (off, reward) => `La amistad recibe ${off}, y el cliente ${reward} de crédito.`,
    set: 'Definir lo que da',
    setOf: (seller) => `Definir lo que da: ${seller}`,
    on: 'Los clientes pueden traer amistades',
    off: (currency) => `Descuento en la primera compra de la amistad, en % o ${currency}`,
    offHint: (amount) => `Por ejemplo, 10% o ${amount}.`,
    reward: (currency) => `Crédito para el cliente, en ${currency}`,
    rewardHint:
      'En los libros es un gasto. Quien ya trajo a alguien conserva lo que se le prometió.',
    whoSets: 'Quien puede cambiar los precios define lo que da.',
    nobody: 'Todavía nadie ha traído a una amistad.',
    friends: (count, said) => (count === 1 ? '1 amistad compró' : `${said} amistades compraron`),
    income: (money) => `entraron ${money}`,
    given: (money) => `${money} de descuento en total`,
    rewards: (money, count, said) =>
      count === 1
        ? `${money} dados como crédito, por 1 amistad`
        : `${money} dados como crédito, por ${said} amistades`,
    broughtBy: (name) => `Le trajo ${name}`,
    states: {
      waiting: (money) => `${money} de crédito por llegar, cuando venga quien compró`,
      rewarded: (money) => `${money} de crédito dados`,
      refused: () => 'sin crédito, porque se devolvió el dinero',
    },
  },
);
