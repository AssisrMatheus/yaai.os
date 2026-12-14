// screen: docs/screens/service-pairing.screen.md#data
import { gcm } from '@noble/ciphers/aes.js';
import { bytesToHex, hexToBytes } from '@noble/ciphers/utils.js';
import htmx from 'htmx.org';

htmx.config.historyEnabled = false;

const fragment = location.hash.slice(1);
history.replaceState(null, '', '/');
const form = document.querySelector('form');
const token = document.querySelector<HTMLInputElement>('#token');
const box = document.querySelector<HTMLInputElement>('[name=box]');
const notice = document.querySelector('#notice');
const code = document.querySelector('output');
const message = (id: string) => document.querySelector<HTMLTemplateElement>(id)?.content.textContent ?? '';

if (form && token && box && notice && code && /^[a-f0-9]{64}$/u.test(fragment)) {
  const key = hexToBytes(fragment);
  const expired = notice.textContent;
  code.value = fragment.slice(0, 6).toUpperCase();
  notice.textContent = message('#instructions');
  form.hidden = false;
  // The password has no name. Only the sealed field participates in htmx serialization.
  form.addEventListener(
    'submit',
    (event) => {
      event.preventDefault();
      box.value = '';
      const nonce = crypto.getRandomValues(new Uint8Array(12));
      const plaintext = new TextEncoder().encode(token.value);
      box.value = bytesToHex(nonce) + bytesToHex(gcm(key, nonce).encrypt(plaintext));
      plaintext.fill(0);
    },
    true
  );
  form.addEventListener('htmx:afterRequest', (event) => {
    const sent = event instanceof CustomEvent && event.detail.successful === true;
    key.fill(0);
    token.value = '';
    box.value = '';
    form.hidden = true;
    notice.textContent = sent ? message('#sent') : expired;
  });
}
