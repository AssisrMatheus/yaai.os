---
description: Pair a TV service by scanning its QR code or entering a code on another device.
tags: [screens, tv, pairing, old]
superseded_by: '[[screens/service-pairing.screen#Data]]'
commit: bc67cc2c
---

# Service pairing: Data

For private TV updates the QR opens a temporary HTTP page on the TV, only on trusted home Wi-Fi or Ethernet. Send an ephemeral AES-256 key only in the QR fragment, remove it from history before requests and show the same short identifier on both devices. On the phone, link to GitHub’s fine-grained token form with read-only Contents and the repository owner prefilled. Ask for only yaai.os and a masked token. Use bundled htmx to POST only AES-GCM ciphertext with a fresh random nonce. Never enter a token on TV. HTTP cannot protect the served page from active tampering. Close after one accepted submission, five failed attempts, five minutes, cancellation or leaving the foreground. Discard late responses.
