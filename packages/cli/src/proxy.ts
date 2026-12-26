type Env = Readonly<Record<string, string | undefined>>;

const PROXIES = ['HTTPS_PROXY', 'https_proxy', 'HTTP_PROXY', 'http_proxy'];
const HERE = 'localhost,127.0.0.1,[::1]';

/**
 * Node takes no notice of a proxy unless it is told to when it starts. Many machines of assistants
 * reach the net only through one. `null` if nothing has to change.
 */
export function withProxy(env: Env): Env | null {
  const hasProxy = PROXIES.some((name) => (env[name] ?? '') !== '');
  if (!hasProxy || env['NODE_USE_ENV_PROXY'] !== undefined) {
    return null;
  }
  const direct = [env['NO_PROXY'] ?? env['no_proxy'] ?? '', HERE].filter((part) => part !== '');
  return { ...env, NODE_USE_ENV_PROXY: '1', NO_PROXY: direct.join(',') };
}
