import {
  connect,
  createSecureContext,
  DEFAULT_MAX_VERSION,
  type ConnectionOptions,
} from 'node:tls';

/** X25519 together with ML-KEM-768. What is recorded today stays closed to a quantum computer. */
const HYBRID = 'X25519MLKEM768';
const PATIENCE_MS = 10_000;

/** How an address agrees on the key of a connection. `unknown` if that could not be seen. */
export type KeyExchange = 'post-quantum' | 'older' | 'unknown';

/**
 * Whether this Node can do the new exchange, which needs TLS 1.3. From 22.20 and 24.5 on it does so
 * by itself with every address that can.
 */
export function knowsHybrid(group: string = HYBRID, newest: string = DEFAULT_MAX_VERSION): boolean {
  if (newest !== 'TLSv1.3') {
    return false;
  }
  try {
    createSecureContext({ ecdhCurve: group });
    return true;
  } catch {
    return false;
  }
}

/** The other side answered, and wants nothing of what we offer. */
function isRefusal(error: Error): boolean {
  const code = 'code' in error ? String(error.code) : '';
  return code.includes('HANDSHAKE_FAILURE') || code.includes('ALERT_PROTOCOL_VERSION');
}

/** Opens a connection and sends no request. */
async function reached(
  { hostname, port }: URL,
  options: ConnectionOptions,
): Promise<'open' | 'refused' | 'unknown'> {
  return await new Promise((done) => {
    const socket = connect({
      host: hostname,
      port: port === '' ? 443 : Number(port),
      servername: hostname,
      timeout: PATIENCE_MS,
      ...options,
    });
    const end = (seen: 'open' | 'refused' | 'unknown'): void => {
      socket.destroy();
      done(seen);
    };
    socket.on('secureConnect', () => {
      end('open');
    });
    socket.on('timeout', () => {
      end('unknown');
    });
    socket.on('error', (error: Error) => {
      end(isRefusal(error) ? 'refused' : 'unknown');
    });
  });
}

/**
 * Offers the new exchange and nothing else. If that is refused, a second try offers all: an address
 * that has no certificate yet refuses both, and says nothing about the exchange.
 */
export async function keyExchangeOf(
  address: string,
  more: ConnectionOptions = {},
): Promise<KeyExchange> {
  const url = URL.canParse(address) ? new URL(address) : null;
  if (url?.protocol !== 'https:') {
    return 'unknown';
  }
  const strict = await reached(url, { ...more, ecdhCurve: HYBRID, minVersion: 'TLSv1.3' });
  if (strict !== 'refused') {
    return strict === 'open' ? 'post-quantum' : 'unknown';
  }
  return (await reached(url, more)) === 'open' ? 'older' : 'unknown';
}
