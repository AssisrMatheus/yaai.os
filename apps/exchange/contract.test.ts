import { describe, expect, test } from 'bun:test';

import { parseConfig } from './config.ts';
import { exchangeReply, parseTokenRequest, tokenForm } from './contract.ts';
import { createLogger } from './log.ts';

const CLIENT = 'public-client.apps.example';
/** Fixed clock for rendering tests. */
const epoch = () => new Date(0);

describe('parseTokenRequest', () => {
  test('accepts exactly client_id and one grant', () => {
    expect(parseTokenRequest(JSON.stringify({ client_id: CLIENT, refresh_token: 'r-1' }), CLIENT)).toEqual({
      ok: true,
      grant: { kind: 'refresh', credential: 'r-1' }
    });
    expect(parseTokenRequest(JSON.stringify({ device_code: 'd-1', client_id: CLIENT }), CLIENT)).toEqual({
      ok: true,
      grant: { kind: 'device', credential: 'd-1' }
    });
  });

  test.each([
    ['duplicate client', '{"client_id":"bad","client_id":"public-client.apps.example","refresh_token":"r"}'],
    ['escaped grant', '{"client_id":"public-client.apps.example","refresh_token":"r","refresh_\\u0074oken":"s"}'],
    ['not json', '{'],
    ['array', '[]'],
    ['null', 'null'],
    ['missing grant', JSON.stringify({ client_id: CLIENT })],
    ['both grants', JSON.stringify({ client_id: CLIENT, refresh_token: 'r', device_code: 'd' })],
    ['extra field', JSON.stringify({ client_id: CLIENT, refresh_token: 'r', grant_type: 'password' })],
    ['other client', JSON.stringify({ client_id: 'other', refresh_token: 'r' })],
    ['empty value', JSON.stringify({ client_id: CLIENT, refresh_token: '' })],
    ['padded value', JSON.stringify({ client_id: CLIENT, refresh_token: ' r' })],
    ['control value', JSON.stringify({ client_id: CLIENT, refresh_token: 'r\nx' })],
    ['number value', JSON.stringify({ client_id: CLIENT, refresh_token: 7 })],
    ['prototype key', `{"client_id":"${CLIENT}","__proto__":{"refresh_token":"r"}}`]
  ])('rejects %s', (_name, body) => {
    const result = parseTokenRequest(body, CLIENT);
    expect('ok' in result).toBe(false);
  });
});

describe('tokenForm', () => {
  test('sends the fixed grant type and the configured secret', () => {
    const client = { clientId: CLIENT, clientSecret: 'shh' };
    expect(tokenForm({ kind: 'refresh', credential: 'r&x=1' }, client)).toBe(
      `client_id=${CLIENT}&client_secret=shh&refresh_token=r%26x%3D1&grant_type=refresh_token`
    );
    expect(tokenForm({ kind: 'device', credential: 'd' }, client)).toBe(
      `client_id=${CLIENT}&client_secret=shh&device_code=d&grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code`
    );
  });
});

describe('exchangeReply', () => {
  test('returns only the documented token fields', () => {
    const body = JSON.stringify({
      access_token: 'a',
      expires_in: 3599,
      refresh_token: 'r2',
      scope: 'https://www.googleapis.com/auth/youtube',
      token_type: 'Bearer',
      id_token: 'drop-me',
      refresh_token_expires_in: 1
    });
    expect(exchangeReply('refresh', { status: 200, body })).toEqual({
      status: 200,
      outcome: 'issued',
      body: {
        access_token: 'a',
        expires_in: 3599,
        refresh_token: 'r2',
        scope: 'https://www.googleapis.com/auth/youtube',
        token_type: 'Bearer'
      }
    });
  });

  test('counts only the outer fields of valid replies', () => {
    const body = JSON.stringify({ access_token: 'a":b', expires_in: 90, metadata: [{ nested: ':}' }] });
    expect(exchangeReply('refresh', { status: 200, body }).status).toBe(200);
  });

  test('forwards allowed provider codes at their status', () => {
    expect(exchangeReply('device', { status: 428, body: '{"error":"authorization_pending"}' })).toEqual({
      status: 428,
      outcome: 'provider_error',
      body: { error: 'authorization_pending' }
    });
    expect(
      exchangeReply('refresh', { status: 400, body: '{"error":"invalid_grant","error_description":"x"}' })
    ).toEqual({ status: 400, outcome: 'provider_error', body: { error: 'invalid_grant' } });
  });

  test.each([
    ['ambiguous revocation', 'refresh', 400, '{"error":"invalid_client","error":"invalid_grant"}'],
    ['escaped revocation', 'refresh', 400, '{"error":"invalid_client","err\\u006fr":"invalid_grant"}'],
    ['duplicate access', 'refresh', 200, '{"access_token":"a","access_token":"b","expires_in":90}'],
    ['device code on refresh', 'refresh', 428, '{"error":"authorization_pending"}'],
    ['client misconfiguration', 'refresh', 401, '{"error":"invalid_client"}'],
    ['server error', 'device', 500, '{"error":"internal_failure"}'],
    ['redirect', 'refresh', 302, '{}'],
    ['html', 'refresh', 200, '<html>'],
    ['missing lifetime', 'refresh', 200, '{"access_token":"a"}'],
    ['zero lifetime', 'refresh', 200, '{"access_token":"a","expires_in":0}'],
    ['control token', 'refresh', 200, '{"access_token":"a\\r\\nb","expires_in":60}'],
    ['bad optional', 'refresh', 200, '{"access_token":"a","expires_in":60,"scope":5}']
  ] as const)('returns the generic failure for %s', (_name, kind, status, body) => {
    expect(exchangeReply(kind, { status, body })).toEqual({
      status: 502,
      outcome: 'exchange_unavailable',
      body: { error: 'exchange_unavailable' }
    });
  });
});

describe('parseConfig', () => {
  const valid = {
    host: '192.0.2.10',
    port: 8443,
    cert: '-----BEGIN CERTIFICATE-----',
    key: '-----BEGIN PRIVATE KEY-----',
    ca: '-----BEGIN CERTIFICATE-----',
    clientId: CLIENT,
    clientSecret: 'shh'
  };

  test('accepts exactly the documented fields', () => {
    expect(parseConfig(JSON.stringify(valid))).toEqual({ ok: true, config: valid });
  });

  test.each([
    ['extra field', { ...valid, redirect: 'x' }],
    ['port out of range', { ...valid, port: 70_000 }],
    ['port as text', { ...valid, port: '8443' }],
    ['key without PEM', { ...valid, key: 'raw' }],
    ['padded secret', { ...valid, clientSecret: 'shh ' }]
  ])('rejects %s', (_name, value) => {
    const result = parseConfig(JSON.stringify(value));
    expect('ok' in result).toBe(false);
  });

  test('a parse failure carries no configuration text', () => {
    const result = parseConfig('{"clientSecret": "shh-secret", oops}');
    if ('ok' in result) throw new Error('expected a rejection');
    expect(result.cause).toBeUndefined();
    expect(result.message).not.toContain('shh');
  });
});

describe('createLogger', () => {
  test('renders one redacted, escaped line with sorted fields', () => {
    const lines: string[] = [];
    const log = createLogger({
      filter: 'info',
      write: (line) => lines.push(line),
      now: () => new Date(Date.UTC(2026, 11, 12, 0, 0, 0, 5))
    });
    log.event('debug', 'exchange.request', 'hidden');
    log.event('info', 'exchange.request', 'done\nnext', { status: 200, refresh_token: 'r', id: 'a b' });
    expect(lines).toEqual([
      '2026-12-12T00:00:00.005Z [info] [exchange.request] done\\u000anext id="a b" refresh_token=[redacted] status=200\n'
    ]);
  });

  test('defaults to the error floor and honours scope floors', () => {
    const lines: string[] = [];
    createLogger({ filter: undefined, write: (line) => lines.push(line), now: epoch }).event('warn', 'a', 'x');
    createLogger({ filter: 'error,exchange:debug', write: (line) => lines.push(line), now: epoch }).event(
      'debug',
      'exchange.tls',
      'y'
    );
    expect(lines).toEqual(['1970-01-01T00:00:00.000Z [debug] [exchange.tls] y\n']);
  });
});
