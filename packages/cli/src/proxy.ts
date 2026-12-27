type Env = Readonly<Record<string, string | undefined>>;

const PROXIES = ['HTTPS_PROXY', 'https_proxy', 'HTTP_PROXY', 'http_proxy'];
const HERE = 'localhost,127.0.0.1,[::1]';

/** `localhost:8080` means `http://localhost:8080`, as other tools take it. */
const whole = (proxy: string) => (proxy.includes('://') ? proxy : `http://${proxy}`);
/** Node ends at once with one that it can't use, such as `socks5://`. */
const isUsable = (proxy: string) =>
  URL.canParse(proxy) && ['http:', 'https:'].includes(new URL(proxy).protocol);

/**
 * Node takes no notice of a proxy unless it is told to when it starts. Many machines of assistants
 * reach the net only through one. `null` if nothing has to change.
 */
export function withProxy(env: Env): Env | null {
  const proxies = PROXIES.flatMap((name) => {
    const proxy = env[name] ?? '';
    return proxy === '' ? [] : [{ name, proxy: whole(proxy) }];
  });
  const isSet = proxies.length > 0 && proxies.every(({ proxy }) => isUsable(proxy));
  if (!isSet || env['NODE_USE_ENV_PROXY'] !== undefined) {
    return null;
  }
  const own = [env['no_proxy'], env['NO_PROXY']].find((list) => list !== undefined && list !== '');
  // Never for this computer: a token would go to the proxy in clear text. Node reads the small
  // letters first, so both say the same.
  const direct = own === undefined ? HERE : `${own},${HERE}`;
  return {
    ...env,
    ...Object.fromEntries(proxies.map(({ name, proxy }) => [name, proxy])),
    NODE_USE_ENV_PROXY: '1',
    NO_PROXY: direct,
    no_proxy: direct,
  };
}
