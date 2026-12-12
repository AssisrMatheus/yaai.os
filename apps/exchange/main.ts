// docs/specs/television-oauth.spec.md#Endpoint: entry point, `node exchange.mjs <config.json>`.
import { randomUUID } from 'node:crypto';

import { loadConfig } from './config.ts';
import { createLogger } from './log.ts';
import { createExchangeServer } from './server.ts';
import { createUpstream } from './upstream.ts';

/** Fixed record floor; the configuration file holds only the documented fields, so nothing else selects it. */
const LOG_FILTER = 'info';
/** Nanoseconds per millisecond for the monotonic clock. */
const NANOS_PER_MILLI = 1_000_000n;
/** Exit status for an unusable configuration or listener. */
const EXIT_FAILURE = 1;

/** Load the configuration, then listen until the process is stopped. */
const main = async () => {
  const log = createLogger({
    filter: LOG_FILTER,
    write: (line) => process.stderr.write(line),
    now: () => new Date()
  });
  const path = process.argv[2];
  if (path === undefined) {
    log.event('error', 'exchange.start', 'configuration path missing', { next: 'pass the configuration file path' });
    process.exitCode = EXIT_FAILURE;
    return;
  }
  const loaded = await loadConfig(path, process.platform);
  if (!('ok' in loaded)) {
    log.event('error', 'exchange.start', 'configuration rejected', {
      reason: loaded.code,
      next: 'provide an owner-only file with exactly the documented fields'
    });
    process.exitCode = EXIT_FAILURE;
    return;
  }
  const { config } = loaded;
  const server = createExchangeServer(config, {
    exchange: createUpstream(),
    log,
    clock: () => Number(process.hrtime.bigint() / NANOS_PER_MILLI),
    requestId: () => randomUUID()
  });
  server.on('error', (error) => {
    log.event('error', 'exchange.start', 'listener failed', { error: error.name, next: 'check host and port' });
    process.exitCode = EXIT_FAILURE;
    server.close();
  });
  const stop = () => {
    log.event('info', 'exchange.stop', 'stopping');
    server.close();
    server.closeAllConnections();
  };
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  // The address is private, so it is never logged; the port alone identifies the listener.
  server.listen(config.port, config.host, () =>
    log.event('info', 'exchange.start', 'listening', { port: config.port })
  );
};

await main();
