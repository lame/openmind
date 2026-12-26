import { both } from '../both.ts';

/** Clients who bring a friend. */
export const referralsPage = both(
  {
    title: 'Bring a friend',
    promise: (off: string, reward: string) =>
      `Your friend gets ${off} the first purchase. You get ${reward} of credit once they have come.`,
    at: (seller: string, promise: string) => `${seller}: ${promise}`,
    start: 'Get my link',
    share:
      'Send this link to a friend, or tell them your code. It works for people who are new here.',
    code: (code: string) => `Your code: ${code}`,
    copyLink: 'Copy the link',
    copyCode: (code: string) => `Copy the code: ${code}`,
    waiting: (count: number) =>
      count === 1
        ? '1 friend has bought and not come yet'
        : `${count} friends have bought and not come yet`,
    came: (count: number) => (count === 1 ? '1 friend came' : `${count} friends came`),
    earned: (money: string) => `${money} of credit for you`,
    over: 'There is no new offer at the moment. What you were promised still counts.',
    tab: 'Friends',
    heading: 'Clients who bring a friend',
    mean: 'Each client finds a link of their own in their account. A friend who is new here pays less for the first purchase. The client gets credit a day after the friend first comes.',
    isOn: 'It is on',
    isOff: 'It is off. Clients see nothing of it.',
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
    rewarded: (count: number, said: string) =>
      count === 1 ? '1 of them came' : `${said} of them came`,
    income: (money: string) => `${money} came in`,
    given: (money: string) => `${money} given as a discount`,
    rewards: (money: string) => `${money} given as credit`,
  },
  {
    title: 'Trae a una amistad',
    promise: (off, reward) =>
      `Tu amistad recibe ${off} en su primera compra. Tú recibes ${reward} de crédito cuando haya venido.`,
    at: (seller, promise) => `${seller}: ${promise}`,
    start: 'Obtener mi enlace',
    share:
      'Envía este enlace a una amistad o dile tu código. Sirve para quien viene por primera vez.',
    code: (code) => `Tu código: ${code}`,
    copyLink: 'Copiar el enlace',
    copyCode: (code) => `Copiar el código: ${code}`,
    waiting: (count) =>
      count === 1
        ? '1 amistad compró y aún no ha venido'
        : `${count} amistades compraron y aún no han venido`,
    came: (count) => (count === 1 ? '1 amistad vino' : `${count} amistades vinieron`),
    earned: (money) => `${money} de crédito para ti`,
    over: 'Por ahora no hay una oferta nueva. Lo que se te prometió sigue en pie.',
    tab: 'Amistades',
    heading: 'Clientes que traen a una amistad',
    mean: 'Cada cliente encuentra un enlace propio en su cuenta. La amistad que viene por primera vez paga menos en su primera compra. El cliente recibe crédito un día después de que ella venga por primera vez.',
    isOn: 'Está activado',
    isOff: 'Está desactivado. Los clientes no ven nada de esto.',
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
    rewarded: (count, said) => (count === 1 ? '1 de ellas vino' : `${said} de ellas vinieron`),
    income: (money) => `entraron ${money}`,
    given: (money) => `${money} de descuento en total`,
    rewards: (money) => `${money} dados como crédito`,
  },
);
