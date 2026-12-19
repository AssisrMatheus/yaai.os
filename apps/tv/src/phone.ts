// screen: docs/screens/service-pairing.screen.md#data
import { gcm } from '@noble/ciphers/aes.js';
import { bytesToHex, hexToBytes } from '@noble/ciphers/utils.js';
import htmx from 'htmx.org';

htmx.config.historyEnabled = false;

const fragment = location.hash.slice(1);
history.replaceState(null, '', '/');
const form = document.querySelector('form');
const token = document.querySelector<HTMLInputElement>('#token');
const clientId = document.querySelector<HTMLInputElement>('#clientId');
const clientSecret = document.querySelector<HTMLInputElement>('#clientSecret');
const box = document.querySelector<HTMLInputElement>('[name=box]');
const notice = document.querySelector('#notice');
const code = document.querySelector('output');
const message = (id: string) => document.querySelector<HTMLTemplateElement>(id)?.content.textContent ?? '';
const hasInputs = Boolean(token) || Boolean(clientId && clientSecret);

if (form && hasInputs && box && notice && code && /^[a-f0-9]{64}$/u.test(fragment)) {
  const key = hexToBytes(fragment);
  const expired = notice.textContent;
  code.value = fragment.slice(0, 6).toUpperCase();
  notice.textContent = message('#instructions');
  form.hidden = false;
  // Credential inputs have no name attribute. Only the sealed box field participates in htmx serialization.
  form.addEventListener(
    'submit',
    (event) => {
      event.preventDefault();
      box.value = '';
      const payload =
        token !== null
          ? token.value
          : JSON.stringify({
              clientId: clientId?.value.trim() ?? '',
              clientSecret: clientSecret?.value.trim() ?? ''
            });
      const nonce = crypto.getRandomValues(new Uint8Array(12));
      const plaintext = new TextEncoder().encode(payload);
      box.value = bytesToHex(nonce) + bytesToHex(gcm(key, nonce).encrypt(plaintext));
      plaintext.fill(0);
    },
    true
  );
  form.addEventListener('htmx:afterRequest', (event) => {
    const sent = event instanceof CustomEvent && event.detail.successful === true;
    key.fill(0);
    if (token) token.value = '';
    if (clientId) clientId.value = '';
    if (clientSecret) clientSecret.value = '';
    box.value = '';
    form.hidden = true;
    notice.textContent = sent ? message('#sent') : expired;
  });
}
