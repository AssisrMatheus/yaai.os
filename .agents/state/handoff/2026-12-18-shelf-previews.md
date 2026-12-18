# T-144 shelf edge previews

No owner action needed. The household build on Shield sif shows clipped neighbouring cards at both screen edges again and fills each short carousel near focus with one extra page. Profiles and 0.1.10 versioning are preserved. A patch changeset is ready. No public release requested.

The content root clipped the rows that extend into the screen margins. Its browse wrappers already disabled clipping, so the root needed the same setting. YouTube sends four cards per shelf, which left nothing to clip at four columns until focus neared the end.

Evidence in work/t144. Independent validation and a device run of BrowseCheck are pending. Full local lint still fails only on the untracked design skills behind the Claude symlink. No running jobs.
