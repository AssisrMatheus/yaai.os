// docs/specs/television-oauth.spec.md#Endpoint: the narrow request and reply contract, free of I/O.
import { timingSafeEqual } from 'node:crypto';

/** Largest accepted request body in bytes. */
export const MAX_REQUEST_BYTES = 16 * 1024;
/** Longest accepted credential or token field in characters. */
const MAX_FIELD_CHARS = 8 * 1024;
/** Longest accepted token lifetime in seconds; Google issues one hour. */
const MAX_EXPIRES_IN_SECONDS = 24 * 60 * 60;

/** The two grants the TV may exchange. */
type GrantKind = 'refresh' | 'device';

/** A validated grant from the TV. */
export type Grant = { readonly kind: GrantKind; readonly credential: string };

/** Request field carrying each grant's credential. */
const CREDENTIAL_FIELD = {
  refresh: 'refresh_token',
  device: 'device_code'
} as const satisfies Record<GrantKind, string>;

/** OAuth grant type sent to Google for each grant (docs/specs/youtube-source.spec.md). */
const GRANT_TYPE = {
  refresh: 'refresh_token',
  device: 'urn:ietf:params:oauth:grant-type:device_code'
} as const satisfies Record<GrantKind, string>;

/** Provider error codes forwarded to the TV per grant; anything else is a generic failure. */
const PROVIDER_ERRORS = {
  refresh: ['invalid_grant'],
  device: ['authorization_pending', 'slow_down', 'access_denied', 'expired_token', 'invalid_grant']
} as const satisfies Record<GrantKind, readonly string[]>;

/** Statuses at which a provider error code is forwarded unchanged. */
const PROVIDER_ERROR_STATUSES: ReadonlySet<number> = new Set([400, 401, 403, 428]);

/** Stable wire codes the listener itself produces. */
export type ListenerCode =
  | 'not_found'
  | 'method_not_allowed'
  | 'unsupported_media_type'
  | 'request_too_large'
  | 'invalid_request'
  | 'exchange_busy'
  | 'exchange_unavailable';

/** Status sent with each listener code. */
export const LISTENER_STATUS = {
  not_found: 404,
  method_not_allowed: 405,
  unsupported_media_type: 415,
  request_too_large: 413,
  invalid_request: 400,
  exchange_busy: 503,
  exchange_unavailable: 502
} as const satisfies Record<ListenerCode, number>;

/** A wire reply; `outcome` is a safe label for logs and never reaches the TV. */
export type Reply = {
  readonly status: number;
  readonly body: Readonly<Record<string, string | number>>;
  readonly outcome: 'issued' | 'provider_error' | ListenerCode;
};

/** The request body is not a valid two-field grant for this installation. */
export class InvalidTokenRequestError extends Error {
  override readonly name = 'InvalidTokenRequestError';
  readonly code = 'invalid_request';
  readonly statusCode = LISTENER_STATUS.invalid_request;
}

/** A listener error reply for a stable code. */
export const listenerReply = (code: ListenerCode) =>
  ({ status: LISTENER_STATUS[code], body: { error: code }, outcome: code }) satisfies Reply;

/** A non-empty value with no surrounding whitespace, no control characters and a bounded length. */
const isCleanField = (value: unknown): value is string =>
  typeof value === 'string' &&
  value !== '' &&
  value.length <= MAX_FIELD_CHARS &&
  value.trim() === value &&
  // oxlint-disable-next-line no-control-regex -- control characters are what is rejected.
  !/[\u0000-\u001f\u007f-\u009f]/.test(value);

/** Compare the presented client identifier without an early exit (BP-SEC-018). */
const sameText = (left: string, right: string) => {
  const a = Buffer.from(left, 'utf8');
  const b = Buffer.from(right, 'utf8');
  return a.length === b.length && timingSafeEqual(a, b);
};

/** For valid JSON, every top-level member has exactly one structural colon.
 * A discrepancy with the decoded key count reveals a duplicate, even through a Unicode escape.
 */
const memberCount = (text: string) => {
  let count = 0;
  let depth = 0;
  let quoted = false;
  let escaped = false;
  for (const char of text) {
    if (escaped) escaped = false;
    else if (quoted && char === '\\') escaped = true;
    else if (char === '"') quoted = !quoted;
    else if (!quoted) {
      if (char === '{' || char === '[') depth += 1;
      else if (char === '}' || char === ']') depth -= 1;
      else if (depth === 1 && char === ':') count += 1;
    }
  }
  return count;
};

/** Parse `unknown` JSON text into a plain object, or nothing. */
const parseObject = (text: string) => {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return undefined;
  }
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return undefined;
  const record: Readonly<Record<string, unknown>> = Object.fromEntries(Object.entries(value));
  return memberCount(text) === Object.keys(record).length ? record : undefined;
};

/** Validate a request body: exactly `client_id` plus one grant credential. */
export const parseTokenRequest = (text: string, clientId: string) => {
  const record = parseObject(text);
  if (record === undefined) return new InvalidTokenRequestError('body is not a JSON object');
  const keys = Object.keys(record);
  const kinds = (['refresh', 'device'] as const).filter((kind) => Object.hasOwn(record, CREDENTIAL_FIELD[kind]));
  const [kind] = kinds;
  if (keys.length !== 2 || kinds.length !== 1 || kind === undefined || !Object.hasOwn(record, 'client_id')) {
    return new InvalidTokenRequestError('body must hold client_id and one grant');
  }
  const presented = record['client_id'];
  const credential = record[CREDENTIAL_FIELD[kind]];
  if (!isCleanField(presented) || !isCleanField(credential) || !sameText(presented, clientId)) {
    return new InvalidTokenRequestError('body fields are invalid');
  }
  return { ok: true as const, grant: { kind, credential } satisfies Grant };
};

/** Build the fixed form sent to Google's token endpoint. */
export const tokenForm = (grant: Grant, client: { readonly clientId: string; readonly clientSecret: string }) =>
  new URLSearchParams([
    ['client_id', client.clientId],
    ['client_secret', client.clientSecret],
    [CREDENTIAL_FIELD[grant.kind], grant.credential],
    ['grant_type', GRANT_TYPE[grant.kind]]
  ]).toString();

/** Copy only the documented token fields from a successful provider reply. */
const tokenFields = (record: Readonly<Record<string, unknown>>) => {
  const { access_token: access, expires_in: expires, refresh_token: refresh, scope, token_type: type } = record;
  if (
    !isCleanField(access) ||
    typeof expires !== 'number' ||
    !Number.isSafeInteger(expires) ||
    expires <= 0 ||
    expires > MAX_EXPIRES_IN_SECONDS
  ) {
    return undefined;
  }
  const optional = [
    ['refresh_token', refresh],
    ['scope', scope],
    ['token_type', type]
  ] as const;
  if (optional.some(([, value]) => value !== undefined && !isCleanField(value))) return undefined;
  const body: Record<string, string | number> = { access_token: access, expires_in: expires };
  for (const [name, value] of optional) if (typeof value === 'string') body[name] = value;
  return body;
};

/** Map Google's raw reply to the TV reply for one grant kind. */
export const exchangeReply = (kind: GrantKind, upstream: { readonly status: number; readonly body: string }) => {
  const record = parseObject(upstream.body);
  if (record === undefined) return listenerReply('exchange_unavailable');
  if (upstream.status === 200) {
    const body = tokenFields(record);
    return body === undefined
      ? listenerReply('exchange_unavailable')
      : ({ status: 200, body, outcome: 'issued' } satisfies Reply);
  }
  const allowed: readonly string[] = PROVIDER_ERRORS[kind];
  const code = record['error'];
  if (PROVIDER_ERROR_STATUSES.has(upstream.status) && typeof code === 'string' && allowed.includes(code)) {
    return { status: upstream.status, body: { error: code }, outcome: 'provider_error' } satisfies Reply;
  }
  return listenerReply('exchange_unavailable');
};
