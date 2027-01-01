import { both } from '../both.ts';

export const discounts = both(
  {
    title: 'Discount codes',
    why: 'Clients type a code when they buy, and staff can use it at the desk. Of a membership only the first payment is cheaper.',
    none: 'There are no codes.',
    add: 'Make a code',
    change: (code: string) => `Change ${code}`,
    end: 'End it',
    endThis: (code: string) => `End it: ${code}`,
    code: 'Code',
    codeHint: '3 to 20 letters, digits and dashes, such as SUMMER-10.',
    off: (currency: string) => `How much is off, in ${currency} or percent`,
    offHint: (amount: string) =>
      `Such as ${amount} or 10%. With 100%, clients get any one thing for nothing, even the dearest, but no membership.`,
    offText: (amount: string) => `${amount} off`,
    fromHint: 'Leave it empty to begin now.',
    mostUses: 'For how many sales',
    mostEach: 'For how many sales of each client',
    mostHint: 'Leave it empty for no limit.',
    used: (used: number, most: number | null) =>
      most === null
        ? `used ${used === 1 ? 'once' : `${used} times`}`
        : `used ${used} of ${most} times`,
    each: (count: number) => (count === 1 ? 'once for each client' : `${count} times each client`),
    over: 'over',
    haveOne: 'Do you have a code?',
    haveOneHint:
      'Type it before you press Buy. You see the total before you pay. If nothing is left to pay, you get it at once.',
    needsClient: 'Say who buys. This code has a limit for each client.',
  },
  {
    title: 'Códigos de descuento',
    why: 'Los clientes escriben un código al comprar, y el personal puede usarlo en recepción. En una membresía solo el primer pago es más barato.',
    none: 'No hay códigos.',
    add: 'Crear un código',
    change: (code) => `Cambiar ${code}`,
    end: 'Terminarlo',
    endThis: (code) => `Terminarlo: ${code}`,
    code: 'Código',
    codeHint: 'De 3 a 20 letras, números y guiones, como VERANO-10.',
    off: (currency) => `Cuánto se descuenta, en ${currency} o por ciento`,
    offHint: (amount) =>
      `Por ejemplo ${amount} o 10%. Con 100%, los clientes reciben gratis una sola cosa, hasta la más cara, pero ninguna membresía.`,
    offText: (amount) => `${amount} de descuento`,
    fromHint: 'Déjalo vacío para empezar ahora.',
    mostUses: 'Para cuántas ventas',
    mostEach: 'Para cuántas ventas de cada cliente',
    mostHint: 'Déjalo vacío si no hay límite.',
    used: (used, most) =>
      most === null
        ? `usado ${used === 1 ? 'una vez' : `${used} veces`}`
        : `usado ${used} de ${most} veces`,
    each: (count) => (count === 1 ? 'una vez por cliente' : `${count} veces por cliente`),
    over: 'terminado',
    haveOne: '¿Tienes un código?',
    haveOneHint:
      'Escríbelo antes de tocar Comprar. Verás el total antes de pagar. Si no queda nada que pagar, lo recibes al momento.',
    needsClient: 'Di quién compra. Este código tiene un límite por cliente.',
  },
);
