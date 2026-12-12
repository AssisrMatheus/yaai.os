// docs/specs/television-oauth.spec.md#Endpoint: the private mutual-TLS listener.
import { type IncomingMessage, type ServerResponse } from 'node:http';
import { createServer } from 'node:https';

import { type ExchangeConfig } from './config.ts';
import {
  type Reply,
  MAX_REQUEST_BYTES,
  exchangeReply,
  listenerReply,
  parseTokenRequest,
  tokenForm
} from './contract.ts';
import { type Logger } from './log.ts';
import { type Exchange } from './upstream.ts';

/** The only route. */
const TOKEN_PATH = '/token';
/** Exchanges handled at once; one household needs few, so the rest are refused as busy. */
export const MAX_ACTIVE_EXCHANGES = 4;
/** Open TLS connections accepted at once. */
const MAX_CONNECTIONS = 32;
/** Deadline for the TLS handshake, in milliseconds. */
const HANDSHAKE_TIMEOUT_MS = 5_000;
/** Deadline for request headers, in milliseconds. */
const HEADERS_TIMEOUT_MS = 5_000;
/** Deadline for the whole request including its body, in milliseconds. */
const REQUEST_TIMEOUT_MS = 10_000;
/** Idle socket deadline; exceeds the provider deadline so a slow exchange can still answer. */
const SOCKET_IDLE_MS = 20_000;
/** Keep-alive idle deadline between requests, in milliseconds. */
const KEEP_ALIVE_MS = 5_000;
/** Header count and size limits. */
const MAX_HEADERS = 32;
const MAX_HEADER_BYTES = 8 * 1024;

/** Headers on every reply: never cached, never sniffed. */
const REPLY_HEADERS = {
  'cache-control': 'no-store',
  pragma: 'no-cache',
  'content-type': 'application/json; charset=utf-8',
  'x-content-type-options': 'nosniff'
} as const;

/** Effects the listener needs, supplied by the executable. */
type Dependencies = {
  readonly exchange: Exchange;
  readonly log: Logger;
  /** Monotonic milliseconds for elapsed time. */
  readonly clock: () => number;
  /** Correlation id per request (BP-LOG-007). */
  readonly requestId: () => string;
};

/** Accept only `application/json`, optionally declaring UTF-8. */
const isJson = (header: string | undefined) => {
  const [type = '', ...parameters] = (header ?? '').split(';').map((part) => part.trim().toLowerCase());
  return type === 'application/json' && parameters.every((parameter) => parameter === 'charset=utf-8');
};

/** Body read outcome: text, or the listener code to reply with. */
const readBody = async (incoming: IncomingMessage) => {
  const declared = Number(incoming.headers['content-length'] ?? 0);
  if (!Number.isFinite(declared) || declared > MAX_REQUEST_BYTES) return listenerReply('request_too_large');
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of incoming) {
    if (!Buffer.isBuffer(chunk)) return listenerReply('invalid_request');
    size += chunk.length;
    if (size > MAX_REQUEST_BYTES) return listenerReply('request_too_large');
    chunks.push(chunk);
  }
  try {
    return { ok: true as const, text: new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks)) };
  } catch {
    return listenerReply('invalid_request');
  }
};

/** Write one reply; oversized or refused requests also close the connection. */
const send = (response: ServerResponse, reply: Reply) => {
  if (response.headersSent || response.destroyed) return;
  const closing = reply.outcome === 'request_too_large' || reply.outcome === 'method_not_allowed';
  response.writeHead(reply.status, {
    ...REPLY_HEADERS,
    ...(reply.outcome === 'method_not_allowed' ? { allow: 'POST' } : {}),
    ...(closing ? { connection: 'close' } : {})
  });
  response.end(JSON.stringify(reply.body));
};

/** Create the listener. Unauthenticated peers fail the TLS handshake before any request is read. */
export const createExchangeServer = (config: ExchangeConfig, deps: Dependencies) => {
  let active = 0;

  /** Route and answer one request; the reply carries no data from earlier requests. */
  const answer = async (incoming: IncomingMessage, signal: AbortSignal) => {
    // Defence in depth: the handshake already requires a certificate from the paired authority.
    // Checked structurally: Bun's https socket reports `authorized` without being a node:tls TLSSocket.
    const { socket } = incoming;
    if (!('authorized' in socket) || socket.authorized !== true) return listenerReply('not_found');
    if (incoming.url !== TOKEN_PATH) return listenerReply('not_found');
    if (incoming.method !== 'POST') return listenerReply('method_not_allowed');
    if (!isJson(incoming.headers['content-type'])) return listenerReply('unsupported_media_type');
    const body = await readBody(incoming);
    if (!('ok' in body)) return body;
    const parsed = parseTokenRequest(body.text, config.clientId);
    if (!('ok' in parsed)) return listenerReply('invalid_request');
    const upstream = await deps.exchange(tokenForm(parsed.grant, config), signal);
    if (!('ok' in upstream)) {
      deps.log.event('warn', 'exchange.upstream', 'token endpoint unavailable', { reason: upstream.code });
      return listenerReply('exchange_unavailable');
    }
    return exchangeReply(parsed.grant.kind, upstream);
  };

  /** Bound concurrent work and answer one request. */
  const respond = async (incoming: IncomingMessage, response: ServerResponse, id: string) => {
    const owner = new AbortController();
    response.on('close', () => owner.abort());
    if (active >= MAX_ACTIVE_EXCHANGES) return listenerReply('exchange_busy');
    active += 1;
    try {
      return await answer(incoming, owner.signal);
    } catch (error: unknown) {
      // A dropped connection while reading lands here; the reply is generic and carries no detail.
      deps.log.event('warn', 'exchange.request', 'request failed', {
        id,
        error: error instanceof Error ? error.name : 'unknown'
      });
      return listenerReply('exchange_unavailable');
    } finally {
      active -= 1;
    }
  };

  /** Answer, then log the outcome without request data; never rejects. */
  const handle = async (incoming: IncomingMessage, response: ServerResponse) => {
    const id = deps.requestId();
    const started = deps.clock();
    try {
      const reply = await respond(incoming, response, id);
      send(response, reply);
      deps.log.event('info', 'exchange.request', 'request completed', {
        id,
        outcome: reply.outcome,
        status: reply.status,
        elapsed_ms: Math.round(deps.clock() - started)
      });
    } catch (error: unknown) {
      response.destroy();
      deps.log.event('error', 'exchange.request', 'request handler failed', {
        id,
        error: error instanceof Error ? error.name : 'unknown'
      });
    }
  };

  const server = createServer(
    {
      cert: config.cert,
      key: config.key,
      ca: config.ca,
      requestCert: true,
      rejectUnauthorized: true,
      minVersion: 'TLSv1.3',
      handshakeTimeout: HANDSHAKE_TIMEOUT_MS,
      headersTimeout: HEADERS_TIMEOUT_MS,
      requestTimeout: REQUEST_TIMEOUT_MS,
      keepAliveTimeout: KEEP_ALIVE_MS,
      maxHeaderSize: MAX_HEADER_BYTES
    },
    (incoming, response) => {
      void handle(incoming, response);
    }
  );
  server.maxConnections = MAX_CONNECTIONS;
  server.maxHeadersCount = MAX_HEADERS;
  server.setTimeout(SOCKET_IDLE_MS);
  server.on('tlsClientError', () => deps.log.event('debug', 'exchange.tls', 'handshake refused'));
  return server;
};
