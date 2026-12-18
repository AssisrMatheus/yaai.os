# T-143 YouTube startup

- Goal G1. Main owns the TV app, YouTube source, specs, checks and Shield.
- Base a7e1eb78. Attempt 2/3. No dependencies or children.

## Objective

Recover temporary startup failures behind loading and avoid unnecessary failed lookups.

## Done when

- [ ] Transient lookups and refused recording addresses share a bounded retry budget. Back and replacement suppress stale retries. Permanent failures terminate.
- [ ] Investigate first attempts against SmartTube and the provider. Preserve account isolation and the original queue and history operation.
- [ ] Offline resolver and Android tests pass. Verify an in-place Shield update and playback. Push main.

## Attempt log

Anonymous watch and player calls returned LOGIN_REQUIRED for three of four example recordings. The fourth yielded working 206 ranges. Private evidence in work/t143.

On Shield the original title failed on 0.1.10 (/tmp/t143d.png). The TV player delivered 100 direct formats but four unprocessed media requests returned 403. With the native TV field preparation the original and second recording reached playback (/tmp/t143u.png and /tmp/t143y.png), no ExoPlayer errors. Active stereo PCM reported by AudioFlinger. HDMI capture silent. Final checks and deployment by main after code validation.

Independent review 1 found serialized account reads, mixed failures could select the wrong final route and encoded duplicate fields passed. Attempt 2 merges playback and history reads, counts signed refusals, rejects encoded n names and adds regression tests. No changes to grant scope or storage.
