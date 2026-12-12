# T-042: Jellyfin playback fallback

- Goal: G3
- Agent: research
- Oracle: compare actual vendor source and TV adapter with INV-PLAYBACK-001 and INV-PLAYBACK-002
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Identify the smallest maintainable, supported, authenticated same-origin server route for original video remux, selective audio conversion and last-resort video conversion for Jellyfin. Preserve text-only tracks, no burn-in, direct first, progress and cancellation. Determine precise constraints and safe fallback order.

## Done when

- [x] Source citations, parameters and error cases, timeline/cleanup and validation strategy delivered. Parent writes log.
- [x] Read only. No network, secrets, device, browser, edits or commits.

## Attempt 1

Codex Astra Jellyfin 9514e36f7eb6. FileStreamResponseHelpers.cs:135 progressive has no ranges. DynamicHlsController.cs:745–856,1387–1432 use Videos/{item}/main.m3u8 with DeviceId, PlaySessionId per attempt, MediaSourceId, SegmentContainer=mp4, optional AudioStreamIndex, SubtitleMethod=External, SubtitleStreamIndex=-1, AlwaysBurnInSubtitleWhenTranscoding=false. VideoCodec=copy AudioCodec=copy, then copy/aac AllowAudioStreamCopy=false MaxAudioChannels=2 AudioBitRate=192000 then h264/aac AllowVideoStreamCopy=false MaxWidth=1920 MaxHeight=1080 VideoBitRate=8000000. EncodingHelper.cs:7292–7337 permissions can force copy, verify. HlsSegmentController.cs:103 DELETE Videos/ActiveEncodings with exact device and session even before start. SubtitleController.cs:215 separate text. Distant concurrent segments may restart job.

### Research acceptance 2026-12-12, parent, PASS

Checked the upstream paths and session requirements above. Scope was read-only research. Device and server verification remains in T-003.
