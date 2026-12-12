import { afterAll, beforeAll, describe, expect, test } from 'bun:test';
import { type ServerResponse } from 'node:http';
import { type AddressInfo } from 'node:net';
import { type Server, type ServerOptions, createServer, request } from 'node:https';

import { type ExchangeConfig } from './config.ts';
import { createLogger } from './log.ts';
import { MAX_ACTIVE_EXCHANGES, createExchangeServer } from './server.ts';
import { type TestPki, createTestPki, hasOpenssl } from './test-pki.ts';
import { type Exchange, UpstreamUnavailableError, createUpstream } from './upstream.ts';

const CLIENT = 'public-client.apps.example';
const SECRET = 'test-secret-value';
const LOOPBACK = '127.0.0.1';
const missingOpenssl = !hasOpenssl();

/** Provider stub that is never reachable. */
const unavailable: Exchange = () => Promise.resolve(new UpstreamUnavailableError('transport'));
/** Fake provider reply used until a test sets its own. */
const emptyObject = (response: ServerResponse) => {
  response.end('{}');
};

/** Reply seen by a test client, or the transport error code. */
type Seen = { readonly status: number; readonly headers: Record<string, unknown>; readonly body: string } | string;

/** Identity a test client presents. */
type Identity = { readonly cert?: string; readonly key?: string; readonly ca: string };

/** Send one request over mutual TLS and collect the reply. */
const send = (
  port: number,
  identity: Identity,
  options: { readonly method?: string; readonly path?: string; readonly type?: string; readonly body?: string }
) =>
  new Promise<Seen>((resolve) => {
    const outgoing = request(
      {
        host: LOOPBACK,
        port,
        method: options.method ?? 'POST',
        path: options.path ?? '/token',
        headers: { 'content-type': options.type ?? 'application/json' },
        ca: identity.ca,
        rejectUnauthorized: true,
        agent: false,
        ...(identity.cert === undefined ? {} : { cert: identity.cert }),
        ...(identity.key === undefined ? {} : { key: identity.key })
      },
      (incoming) => {
        const chunks: Buffer[] = [];
        incoming.on('data', (chunk: Buffer) => chunks.push(chunk));
        incoming.on('end', () =>
          resolve({
            status: incoming.statusCode ?? 0,
            headers: incoming.headers,
            body: Buffer.concat(chunks).toString()
          })
        );
        incoming.on('error', (error) => resolve(error.name));
      }
    );
    outgoing.on('error', (error: NodeJS.ErrnoException) => resolve(error.code ?? error.name));
    outgoing.end(options.body);
  });

/** Start a server on an ephemeral loopback port. */
const listen = async (server: Server) => {
  await new Promise<void>((resolve) => server.listen(0, LOOPBACK, resolve));
  const address = server.address();
  if (address === null || typeof address === 'string') throw new Error('no port');
  return (address satisfies AddressInfo).port;
};

/** Stop a server and its open connections. */
const close = (server: Server) => {
  server.closeAllConnections();
  return new Promise<void>((resolve) => server.close(() => resolve()));
};

describe.skipIf(missingOpenssl)('exchange listener', () => {
  let pki: TestPki;
  let stranger: TestPki;
  let server: Server;
  let port: number;
  const forms: string[] = [];
  const lines: string[] = [];
  let upstream: Exchange = unavailable;
  const paired = () => ({ cert: pki.clientCert, key: pki.clientKey, ca: pki.ca });

  beforeAll(async () => {
    pki = createTestPki();
    stranger = createTestPki();
    const config = {
      host: LOOPBACK,
      port: 0,
      cert: pki.serverCert,
      key: pki.serverKey,
      ca: pki.ca,
      clientId: CLIENT,
      clientSecret: SECRET
    } satisfies ExchangeConfig;
    server = createExchangeServer(config, {
      exchange: (form, signal) => {
        forms.push(form);
        return upstream(form, signal);
      },
      log: createLogger({ filter: '*', write: (line) => lines.push(line), now: () => new Date(0) }),
      clock: () => 0,
      requestId: () => 'req-1'
    });
    port = await listen(server);
  });

  afterAll(() => close(server));

  test('refuses a peer without a certificate before reading a request', async () => {
    const before = forms.length;
    const seen = await send(port, { ca: pki.ca }, { body: '{}' });
    expect(typeof seen).toBe('string');
    expect(forms.length).toBe(before);
  });

  test('refuses a certificate from another authority', async () => {
    const seen = await send(port, { cert: stranger.clientCert, key: stranger.clientKey, ca: pki.ca }, { body: '{}' });
    expect(typeof seen).toBe('string');
  });

  test('exchanges a refresh grant and returns only token fields with no-store', async () => {
    upstream = () =>
      Promise.resolve({
        ok: true,
        status: 200,
        body: JSON.stringify({ access_token: 'a', expires_in: 3599, token_type: 'Bearer', id_token: 'x' })
      });
    const seen = await send(port, paired(), { body: JSON.stringify({ client_id: CLIENT, refresh_token: 'r-1' }) });
    expect(seen).toMatchObject({
      status: 200,
      headers: { 'cache-control': 'no-store', 'content-type': 'application/json; charset=utf-8' }
    });
    expect(typeof seen === 'string' ? seen : JSON.parse(seen.body)).toEqual({
      access_token: 'a',
      expires_in: 3599,
      token_type: 'Bearer'
    });
    expect(forms.at(-1)).toBe(`client_id=${CLIENT}&client_secret=${SECRET}&refresh_token=r-1&grant_type=refresh_token`);
  });

  test('forwards a device poll error at its status', async () => {
    upstream = () => Promise.resolve({ ok: true, status: 428, body: '{"error":"authorization_pending"}' });
    const seen = await send(port, paired(), { body: JSON.stringify({ client_id: CLIENT, device_code: 'd-1' }) });
    expect(seen).toMatchObject({ status: 428, body: '{"error":"authorization_pending"}' });
  });

  test('returns the generic failure when the provider is unavailable', async () => {
    upstream = () => Promise.resolve(new UpstreamUnavailableError('timeout'));
    const seen = await send(port, paired(), { body: JSON.stringify({ client_id: CLIENT, refresh_token: 'r' }) });
    expect(seen).toMatchObject({ status: 502, body: '{"error":"exchange_unavailable"}' });
  });

  test.each([
    ['unknown path', { path: '/token?redirect=x' }, 404, 'not_found'],
    ['other path', { path: '/' }, 404, 'not_found'],
    ['wrong method', { method: 'PUT' }, 405, 'method_not_allowed'],
    ['form body', { type: 'application/x-www-form-urlencoded' }, 415, 'unsupported_media_type'],
    ['other charset', { type: 'application/json; charset=latin1' }, 415, 'unsupported_media_type'],
    ['oversized body', { body: 'x'.repeat(16 * 1024 + 1) }, 413, 'request_too_large'],
    [
      'caller grant type',
      { body: JSON.stringify({ client_id: CLIENT, refresh_token: 'r', grant_type: 'x' }) },
      400,
      'invalid_request'
    ],
    ['wrong client', { body: JSON.stringify({ client_id: 'other', refresh_token: 'r' }) }, 400, 'invalid_request'],
    ['invalid UTF-8', { body: 'ÿ' }, 400, 'invalid_request']
  ] as const)('rejects %s', async (_name, options, status, code) => {
    const before = forms.length;
    const seen = await send(port, paired(), { body: '{}', ...options });
    expect(seen).toMatchObject({
      status,
      body: JSON.stringify({ error: code }),
      headers: { 'cache-control': 'no-store' }
    });
    expect(forms.length).toBe(before);
  });

  test('refuses work beyond the concurrency bound', async () => {
    const release: (() => void)[] = [];
    const { promise: saturated, resolve: markSaturated } = Promise.withResolvers<void>();
    upstream = () =>
      new Promise((resolve) => {
        release.push(() => resolve({ ok: true, status: 400, body: '{"error":"invalid_grant"}' }));
        if (release.length === MAX_ACTIVE_EXCHANGES) markSaturated();
      });
    const body = JSON.stringify({ client_id: CLIENT, refresh_token: 'r' });
    const held = Array.from({ length: MAX_ACTIVE_EXCHANGES }, () => send(port, paired(), { body }));
    await saturated;
    const refused = await send(port, paired(), { body });
    expect(refused).toMatchObject({ status: 503, body: '{"error":"exchange_busy"}' });
    for (const done of release) done();
    for (const seen of await Promise.all(held)) expect(seen).toMatchObject({ status: 400 });
  });

  test('never logs credentials, bodies or the configured secret', async () => {
    upstream = () =>
      Promise.resolve({ ok: true, status: 200, body: JSON.stringify({ access_token: 'a-9', expires_in: 60 }) });
    lines.length = 0;
    await send(port, paired(), { body: JSON.stringify({ client_id: CLIENT, refresh_token: 'r-9' }) });
    upstream = unavailable;
    await send(port, paired(), { body: JSON.stringify({ client_id: CLIENT, device_code: 'd-9' }) });
    const text = lines.join('');
    expect(text).toContain('request completed');
    for (const secret of [SECRET, 'r-9', 'd-9', 'a-9', 'access_token', LOOPBACK]) expect(text).not.toContain(secret);
  });
});

describe.skipIf(missingOpenssl)('token endpoint adapter', () => {
  let pki: TestPki;
  let fake: Server;
  let url: URL;
  let reply: (response: ServerResponse) => void = emptyObject;

  beforeAll(async () => {
    pki = createTestPki();
    fake = createServer({ cert: pki.serverCert, key: pki.serverKey } satisfies ServerOptions, (incoming, response) => {
      incoming.resume();
      reply(response);
    });
    url = new URL(`https://${LOOPBACK}:${await listen(fake)}/token`);
  });

  afterAll(() => close(fake));

  const adapter = (timeoutMs = 2_000, ca: string | undefined = pki.ca) => createUpstream({ url, ca, timeoutMs });

  test('returns the raw reply within bounds', async () => {
    reply = (response) => response.writeHead(400).end('{"error":"invalid_grant"}');
    expect(await adapter()('a=b', new AbortController().signal)).toEqual({
      ok: true,
      status: 400,
      body: '{"error":"invalid_grant"}'
    });
  });

  test('does not follow redirects', async () => {
    reply = (response) => response.writeHead(302, { location: 'https://example.invalid/' }).end('{}');
    expect(await adapter()('a=b', new AbortController().signal)).toMatchObject({ ok: true, status: 302 });
  });

  test('refuses an oversized reply', async () => {
    reply = (response) => response.end('x'.repeat(64 * 1024 + 1));
    expect(await adapter()('a=b', new AbortController().signal)).toMatchObject({ code: 'too_large' });
  });

  test('times out a stalled reply', async () => {
    reply = () => undefined;
    expect(await adapter(100)('a=b', new AbortController().signal)).toMatchObject({ code: 'timeout' });
  });

  test('refuses a server certificate from the wrong authority', async () => {
    reply = (response) => response.end('{}');
    const other = createTestPki();
    expect(await adapter(2_000, other.ca)('a=b', new AbortController().signal)).toMatchObject({ code: 'transport' });
  });
});
