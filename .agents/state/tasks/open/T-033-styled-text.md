# T-033: Choose the Android styled subtitle path

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: reproducible local evidence and concrete implementation options for Shield ARMv7, including API, license and verification
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Assess how to deliver advanced ASS/SSA without image subtitles or video conversion. Use local checkout, vendor references and Gradle/NDK cache only.

## Done when

- [ ] Explain sample access, seek, timing, rotation, fonts and memory. Recommend an approach with explicit tradeoffs.
- [ ] Give concrete hook locations for this project and evidence for dependency availability.

## Notes / evidence

Read-only. No changes to checkout or logs, no device, credentials, browser, network or commits. Return evidence for parent to record.

### Attempt 1

Claude Opus 5.5 inspected cached 1.11.1 extractor bytecode and Moonfin reference. Stock SSA decoder omits font and strips most inline emphasis. Raw samples available via a SubtitleParser.Factory. Declined libass recommendation because bitmap composition conflicts with INV-PLAYBACK-001. Use native text spans, Media3 timing and portable Rust runs. Attachment fonts and unsupported animation effects remain separate investigations.
