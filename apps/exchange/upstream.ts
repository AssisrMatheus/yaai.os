// docs/specs/television-oauth.spec.md#Endpoint: the only outbound call, a fixed form to Google's token endpoint.
import { request } from 'node:https';

/** Google's OAuth token endpoint; never derived from a request. */
export const GOOGLE_TOKEN_URL = new URL('https://oauth2.googleapis.com/token');
/** Largest provider reply read, in bytes. */
export const MAX_UPSTREAM_BYTES = 64 * 1024;
/** Deadline for the whole provider exchange, in milliseconds. */
export const UPSTREAM_TIMEOUT_MS = 12_000;

/** Google's raw reply, still untrusted. */
type UpstreamReply = { readonly ok: true; readonly status: number; readonly body: string };

/** Forward one form and return the provider's raw reply or an unavailable error. */
export type Exchange = (form: string, signal: AbortSignal) => Promise<UpstreamReply | UpstreamUnavailableError>;

/** The provider could not be reached, timed out, or replied beyond the bounds. */
export class UpstreamUnavailableError extends Error {
  override readonly name = 'UpstreamUnavailableError';
  /** Stable reason for logs. */
  readonly code: 'transport' | 'timeout' | 'too_large' | 'encoding';

  /** Build the error for a stable reason, keeping the underlying cause. */
  constructor(code: UpstreamUnavailableError['code'], options?: ErrorOptions) {
    super(`token endpoint ${code}`, options);
    this.code = code;
  }
}

/** Endpoint, trust and deadline for the adapter; production passes the fixed defaults. */
type Target = {
  readonly url: URL;
  /** Replaces the system roots when set; only tests use it. */
  readonly ca: string | undefined;
  readonly timeoutMs: number;
};

/** Decode a complete reply as strict UTF-8. */
const decode = (chunks: readonly Buffer[]) => {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks));
  } catch {
    return undefined;
  }
};

/** Create the token endpoint adapter. Redirects are never followed and certificates are always verified. */
export const createUpstream = (
  target: Target = { url: GOOGLE_TOKEN_URL, ca: undefined, timeoutMs: UPSTREAM_TIMEOUT_MS }
) =>
  ((form, signal) => {
    const deadline = AbortSignal.timeout(target.timeoutMs);
    const abort = AbortSignal.any([signal, deadline]);
    // Adapter for the callback-based node:https client; every path below settles once.
    return new Promise<UpstreamReply | UpstreamUnavailableError>((resolve) => {
      let settled = false;
      const settle = (result: UpstreamReply | UpstreamUnavailableError) => {
        if (settled) return;
        settled = true;
        resolve(result);
      };
      let outgoing: ReturnType<typeof request> | undefined;
      const fail = (code: UpstreamUnavailableError['code'], cause?: unknown) => {
        outgoing?.destroy();
        settle(new UpstreamUnavailableError(deadline.aborted ? 'timeout' : code, { cause }));
      };
      try {
        outgoing = request(
          target.url,
          {
            method: 'POST',
            headers: {
              accept: 'application/json',
              'content-type': 'application/x-www-form-urlencoded',
              'content-length': Buffer.byteLength(form)
            },
            // Explicit options override NODE_TLS_REJECT_UNAUTHORIZED, so verification cannot be switched off.
            rejectUnauthorized: true,
            minVersion: 'TLSv1.2',
            agent: false,
            signal: abort,
            ...(target.ca === undefined ? {} : { ca: target.ca })
          },
          (incoming) => {
            const declared = Number(incoming.headers['content-length'] ?? 0);
            if (declared > MAX_UPSTREAM_BYTES) {
              fail('too_large');
              return;
            }
            const chunks: Buffer[] = [];
            let size = 0;
            incoming.on('data', (chunk: Buffer) => {
              size += chunk.length;
              if (size > MAX_UPSTREAM_BYTES) {
                fail('too_large');
                return;
              }
              chunks.push(chunk);
            });
            incoming.on('error', (error) => fail('transport', error));
            incoming.on('aborted', () => fail('transport'));
            incoming.on('end', () => {
              const body = decode(chunks);
              if (body === undefined) {
                settle(new UpstreamUnavailableError('encoding'));
                return;
              }
              settle({ ok: true, status: incoming.statusCode ?? 0, body });
            });
          }
        );
        outgoing.on('error', (error) => fail('transport', error));
        outgoing.end(form);
      } catch (error: unknown) {
        // node:https throws synchronously for invalid options; this keeps the adapter from rejecting.
        fail('transport', error);
      }
    });
  }) satisfies Exchange;
