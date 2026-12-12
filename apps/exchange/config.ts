// docs/specs/television-oauth.spec.md#Endpoint: one private JSON configuration file.
import { readFile, stat } from 'node:fs/promises';

/** Exactly the fields the configuration file must contain, in a fixed order. */
const STRING_FIELDS = ['host', 'cert', 'key', 'ca', 'clientId', 'clientSecret'] as const;
/** PEM fields; each must contain at least one armoured block. */
const PEM_FIELDS = ['cert', 'key', 'ca'] as const;
/** Largest configuration file read, in bytes; certificates and a key fit well within it. */
const MAX_CONFIG_BYTES = 256 * 1024;
/** Permission bits for group and other; any set bit means the file is not owner-only. */
const NON_OWNER_BITS = 0o077;
/** Highest TCP port number. */
const MAX_PORT = 65_535;

/** Validated listener and provider configuration. */
export type ExchangeConfig = {
  readonly host: string;
  readonly port: number;
  readonly cert: string;
  readonly key: string;
  readonly ca: string;
  readonly clientId: string;
  readonly clientSecret: string;
};

/** The configuration file is missing, unreadable, shared with other users or malformed. */
export class ConfigError extends Error {
  override readonly name = 'ConfigError';
  /** Stable reason for the operator; never includes file contents. */
  readonly code: 'unreadable' | 'permissions' | 'too_large' | 'malformed';

  /** Build the error for a stable reason, keeping the underlying cause. */
  constructor(code: ConfigError['code'], options?: ErrorOptions) {
    super(`exchange configuration ${code}`, options);
    this.code = code;
  }
}

/** A value with no surrounding whitespace and no control characters. */
const isCleanText = (value: unknown): value is string =>
  typeof value === 'string' &&
  value !== '' &&
  value.trim() === value &&
  // oxlint-disable-next-line no-control-regex -- control characters are what is rejected.
  !/[\u0000-\u001f\u007f-\u009f]/.test(value);

/** Narrow parsed JSON into a configuration, rejecting unknown or missing fields. */
export const parseConfig = (text: string) => {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    // V8 quotes part of the input in parse errors, which here holds secrets, so the cause is dropped.
    return new ConfigError('malformed');
  }
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return new ConfigError('malformed');
  }
  const record: Readonly<Record<string, unknown>> = Object.fromEntries(Object.entries(value));
  const expected = [...STRING_FIELDS, 'port'];
  const keys = Object.keys(record);
  if (keys.length !== expected.length || !expected.every((key) => Object.hasOwn(record, key))) {
    return new ConfigError('malformed');
  }
  const { host, cert, key, ca, clientId, clientSecret, port } = record;
  if (
    !isCleanText(host) ||
    !isCleanText(clientId) ||
    !isCleanText(clientSecret) ||
    typeof cert !== 'string' ||
    typeof key !== 'string' ||
    typeof ca !== 'string' ||
    !PEM_FIELDS.every((field) => String(record[field]).includes('-----BEGIN ')) ||
    typeof port !== 'number' ||
    !Number.isInteger(port) ||
    port < 1 ||
    port > MAX_PORT
  ) {
    return new ConfigError('malformed');
  }
  return { ok: true as const, config: { host, port, cert, key, ca, clientId, clientSecret } satisfies ExchangeConfig };
};

/** Read the configuration file named by the operator, refusing one readable by other users. */
export const loadConfig = async (path: string, platform: NodeJS.Platform) => {
  let text: string;
  try {
    const info = await stat(path);
    // POSIX permission bits do not describe access on Windows, where the installer owns the ACL.
    if (platform !== 'win32' && (info.mode & NON_OWNER_BITS) !== 0) return new ConfigError('permissions');
    if (info.size > MAX_CONFIG_BYTES) return new ConfigError('too_large');
    text = await readFile(path, 'utf8');
  } catch (error: unknown) {
    return new ConfigError('unreadable', { cause: error });
  }
  return parseConfig(text);
};
