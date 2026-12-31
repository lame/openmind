// A stand-in for the dispatch namespace, which cannot run on this machine.
//
// In production a dispatch namespace binding has `get(name)`, which returns a Fetcher at once.
// A service binding to this Worker has `get(name)` as an RPC method, and that method returns an
// RpcTarget whose own `fetch(request)` method is reached over RPC. Workers RPC carries Request and
// Response both ways, so the production code calls `get(name).fetch(request)` either way, through
// the same raw binding lookup in openmind-platform/src/dispatch.rs.

import { RpcTarget, WorkerEntrypoint } from 'cloudflare:workers';

export default class StandIn extends WorkerEntrypoint {
  get(name) {
    return new Instance(this.env, name);
  }
}

class Instance extends RpcTarget {
  constructor(env, name) {
    super();
    this.env = env;
    this.name = name;
  }

  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === '/api/upkeep/state') {
      return this.state(request);
    }
    if (url.pathname === '/api/upkeep/backup' && request.method === 'POST') {
      return Response.json({ asked_at: '2026-12-30T00:00:00Z' }, { status: 202 });
    }
    const body = request.method === 'GET' ? '' : await request.text();
    return Response.json({
      script: this.name,
      method: request.method,
      path: url.pathname,
      query: url.search,
      body,
      header: request.headers.get('X-Made-Up'),
      exchange: request.cf?.tlsClientKeyExchangeGroup,
    });
  }

  async state(request) {
    const auth = request.headers.get('Authorization') ?? '';
    const key = auth.startsWith('Bearer ') ? auth.slice(7) : '';
    const hash = await tokenHash(key);
    const answer = await fetch(`${this.env.STATE_URL}/${encodeURIComponent(this.name)}`);
    if (!answer.ok) {
      return Response.json({ error: 'no such instance' }, { status: 404 });
    }
    const facts = await answer.json();
    if (!facts.doors.includes(hash)) {
      return Response.json({ error: 'the door is not open' }, { status: 401 });
    }
    return Response.json({
      release: facts.release,
      database: 'ready',
      is_set_up: facts.is_set_up,
      has_root_key: facts.has_root_key,
      root_key: facts.root_key,
      has_set_up_code: facts.has_set_up_code,
      backup: { newest_good_at: null, is_running: false },
    });
  }
}

async function tokenHash(key) {
  const bytes = new TextEncoder().encode(key);
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  const binary = String.fromCharCode(...new Uint8Array(digest));
  return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/u, '');
}
