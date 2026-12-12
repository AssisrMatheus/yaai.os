// Test-only throwaway certificate authorities for loopback mutual TLS; nothing here is a real credential.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** PEM material for one authority and the identities it signs. */
export type TestPki = {
  readonly ca: string;
  readonly serverCert: string;
  readonly serverKey: string;
  readonly clientCert: string;
  readonly clientKey: string;
};

/** Whether the openssl CLI can generate fixtures on this host. */
export const hasOpenssl = () => Bun.spawnSync(['openssl', 'version']).exitCode === 0;

/** Run openssl with an argument array in a working directory, failing the test on error. */
const openssl = (cwd: string, args: readonly string[]) => {
  const result = Bun.spawnSync(['openssl', ...args], { cwd, stderr: 'pipe', stdout: 'pipe' });
  if (result.exitCode !== 0) throw new Error(`openssl ${args[0] ?? ''} failed: ${result.stderr.toString()}`);
};

/** Issue a leaf certificate for `name` signed by the authority in `cwd`. */
const issue = (cwd: string, name: string, extension: string) => {
  openssl(cwd, ['ecparam', '-name', 'prime256v1', '-genkey', '-noout', '-out', `${name}.key`]);
  openssl(cwd, ['req', '-new', '-key', `${name}.key`, '-subj', `/CN=${name}`, '-out', `${name}.csr`]);
  writeFileSync(join(cwd, `${name}.ext`), `${extension}\n`);
  openssl(cwd, [
    'x509',
    '-req',
    '-in',
    `${name}.csr`,
    '-CA',
    'ca.pem',
    '-CAkey',
    'ca.key',
    '-CAcreateserial',
    '-days',
    '2',
    '-extfile',
    `${name}.ext`,
    '-out',
    `${name}.pem`
  ]);
};

/** Generate a fresh authority with a 127.0.0.1 server identity and a client identity. */
export const createTestPki = () => {
  const cwd = mkdtempSync(join(tmpdir(), 'exchange-pki-'));
  try {
    openssl(cwd, ['ecparam', '-name', 'prime256v1', '-genkey', '-noout', '-out', 'ca.key']);
    openssl(cwd, ['req', '-x509', '-new', '-key', 'ca.key', '-subj', '/CN=test-ca', '-days', '2', '-out', 'ca.pem']);
    issue(cwd, 'server', 'subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth');
    issue(cwd, 'client', 'extendedKeyUsage=clientAuth');
    const read = (file: string) => readFileSync(join(cwd, file), 'utf8');
    return {
      ca: read('ca.pem'),
      serverCert: read('server.pem'),
      serverKey: read('server.key'),
      clientCert: read('client.pem'),
      clientKey: read('client.key')
    } satisfies TestPki;
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
};
