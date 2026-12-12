// docs/best-practices/logging.rules.md (INV-LOGGING-001): one-line, scoped, redacted records on stderr.

/** Record severity, most severe first. */
type Level = 'error' | 'warn' | 'info' | 'debug' | 'trace';

/** Named facts on a record; only scalar values so nothing nested can carry a payload. */
type Fields = Readonly<Record<string, string | number | boolean>>;

/** Scoped diagnostic sink shared by the listener and its adapters. */
export type Logger = {
  readonly event: (level: Level, scope: string, title: string, fields?: Fields) => void;
};

/** Numeric rank of each level; a record passes when its rank is at most the floor. */
const RANK = { error: 0, warn: 1, info: 2, debug: 3, trace: 4 } as const satisfies Record<Level, number>;

/** Longest rendered field value before truncation (BP-LOG-029). */
const MAX_VALUE_CHARS = 256;
/** Floor applied when no filter is configured (BP-LOG-024). */
const DEFAULT_FLOOR = RANK.error;
/** Key fragments whose values are always replaced (BP-LOG-031). */
const SENSITIVE_KEY = /password|secret|token|api_?key|authorization|cookie|credential|private_?key|code/i;

/** Narrow a filter token to a level rank. */
const parseLevel = (value: string) => {
  const entry = Object.entries(RANK).find(([name]) => name === value);
  return entry?.[1];
};

/** Parse the BP-LOG-024 grammar into a global floor and per-scope floors. */
const parseFilter = (filter: string) => {
  let floor: number | undefined;
  const scopes: (readonly [string, number])[] = [];
  for (const raw of filter.split(',')) {
    const token = raw.trim().toLowerCase();
    if (token === '') continue;
    if (token === '*') {
      floor = Math.max(floor ?? DEFAULT_FLOOR, RANK.trace);
      continue;
    }
    const level = parseLevel(token);
    if (level !== undefined) {
      floor = Math.max(floor ?? DEFAULT_FLOOR, level);
      continue;
    }
    const [scope = '', named] = token.split(':');
    const scopeLevel = named === undefined ? RANK.trace : parseLevel(named);
    if (scope !== '' && scopeLevel !== undefined) scopes.push([scope, scopeLevel]);
  }
  return { floor: floor ?? DEFAULT_FLOOR, scopes };
};

/** Escape control characters so one record stays on one line (BP-LOG-028). */
const escape = (value: string) =>
  // oxlint-disable-next-line no-control-regex -- matching control characters is the point.
  value.replace(/[\u0000-\u001f\u007f-\u009f]/g, (char) => `\\u${char.charCodeAt(0).toString(16).padStart(4, '0')}`);

/** Render one value, bounded and redacted. */
const renderValue = (key: string, value: string | number | boolean) => {
  if (SENSITIVE_KEY.test(key)) return '[redacted]';
  if (typeof value === 'number')
    return Number.isFinite(value) ? String(Object.is(value, -0) ? 0 : value) : `"${value}"`;
  if (typeof value === 'boolean') return String(value);
  const bounded = value.length > MAX_VALUE_CHARS ? `${value.slice(0, MAX_VALUE_CHARS)}…` : value;
  return /[\s"=]/.test(bounded) || bounded === '' ? JSON.stringify(escape(bounded)) : escape(bounded);
};

/** Render a record in the shared one-line format. */
const render = (time: Date, level: Level, scope: string, title: string, fields: Fields) => {
  const head = `${time.toISOString()} [${level}] [${scope.replace(/[^a-z0-9_.-]/g, '_')}] ${escape(title)}`;
  const tail = Object.keys(fields)
    .toSorted()
    .map((key) => `${escape(key)}=${renderValue(key, fields[key] ?? '')}`);
  return tail.length === 0 ? head : `${head} ${tail.join(' ')}`;
};

/** Create a logger with a filter, a line sink and a clock supplied by the executable (BP-LOG-002). */
export const createLogger = (options: {
  readonly filter: string | undefined;
  readonly write: (line: string) => void;
  readonly now: () => Date;
}) => {
  const { floor, scopes } = parseFilter(options.filter ?? '');
  const enabled = (level: Level, scope: string) => {
    const scoped = scopes.filter(([name]) => scope === name || scope.startsWith(`${name}.`)).map(([, rank]) => rank);
    return RANK[level] <= Math.max(floor, ...scoped);
  };
  return {
    event: (level, scope, title, fields = {}) => {
      if (!enabled(level, scope)) return;
      options.write(`${render(options.now(), level, scope, title, fields)}\n`);
    }
  } satisfies Logger;
};
