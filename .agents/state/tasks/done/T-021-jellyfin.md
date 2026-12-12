# T-021-jellyfin: catalogue matching evidence

- Goal: G3
- Agent: jellyfin source worker
- Oracle: cargo test -p yaai-jellyfin-source and all-targets Clippy pass
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Retrieve scoped provider identity evidence for jellyfin library, resume and search item records. Parent owns TV mapping and merging.

## Done when

- [x] Offline tests for provider IDs, ambiguous or invalid evidence, version and edition handling, episode positions, real request parameters.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/jellyfin-source, docs/specs/jellyfin-source.spec.md and assigned log. No device, services, accounts or credentials.
- Governing references: docs/specs/identity.spec.md, docs/specs/jellyfin-source.spec.md
- Evidence and artifact locations: packages/jellyfin-source/src/{catalogue,lib}.rs, vendor/jellyfin/MediaBrowser.Model/{Dto/BaseItemDto,Querying/ItemFields,Entities/MetadataProvider,Entities/ProviderIdsExtensions}.cs, vendor/jellyfin/Emby.Server.Implementations/Dto/DtoService.cs, vendor/jellyfin/Jellyfin.Api/Controllers/ItemsController.cs

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 · Jellyfin source worker · Gemini 4 Neon (High)

Updated `docs/specs/jellyfin-source.spec.md` first, then extended `catalogue::Item` with `imdb`, `tmdb`, `tvdb`, `edition`, `version` (`Option<String>`) and `index_end` (`Option<u32>`). Added `ProviderIds` to `Fields=Overview,ChildCount,ProviderIds` in `Jellyfin::page` so `children`, `search`, `recent` and `resume` all request item-level provider IDs per `vendor/jellyfin` (`ItemsController`, `DtoService`, `ItemFields.ProviderIds`, `BaseItemDto.IndexNumberEnd`). Parsed `ProviderIds` ASCII case-insensitively only for `Movie`, `Series` and `Episode` without substituting parent/series keys or unrelated namespaces; preserved raw strings verbatim, mapped conflicting/non-string entries to `Some("")`, withheld all IDs on non-object `ProviderIds` or malformed non-null `IndexNumberEnd`/`ProductionYear`, and kept `edition`/`version` as `None` because `BaseItemDto` exposes no comparable edition or version metadata (local `MediaSources` identify server files).

Changed `docs/specs/jellyfin-source.spec.md`, `packages/jellyfin-source/src/catalogue.rs`, `packages/jellyfin-source/src/lib.rs` and `.agents/state/tasks/open/T-021-jellyfin.md`. Added offline interface-level tests covering real request parameters across all four paginated endpoints, case-insensitive provider ID extraction and parent/non-matching-kind exclusions, ambiguous/malformed evidence, episode end bounds (including specials, inverted, zero and malformed), and absent edition/version with local `MediaSources`.

Code review in changes mode covered `rust.rules`, `rust-errors.rules`, `module-design.rules`, `data-boundaries.rules` and `testing.rules`. One finding fixed, zero open: BP-RUST-003 (confidence 80) in `packages/jellyfin-source/src/catalogue.rs` replaced `(Option<T>, bool)` helper returns with `OptionalField<T>` (`Absent | Value(T) | Malformed`) so the impossible `(Some(_), true)` state is unrepresentable.

Final commands exited 0: `cargo fmt -p yaai-jellyfin-source -- --check`, `cargo test -p yaai-jellyfin-source --offline` (34 passed, 2 suites), `cargo clippy -p yaai-jellyfin-source --all-targets --offline -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-jellyfin-source --no-deps --document-private-items --offline`, `bin/doc-links check` (`findings=0`), `pnpm exec oxfmt --check docs/specs/jellyfin-source.spec.md`. Ready for parent `apps/tv` mapping update and independent validation.

### Validation 2026-12-12 OpenAI GPT-6.3 Astra attempt 1 FAIL

af425e3. 34 tests, scoped Clippy, fmt, rustdoc, doc-links, oxfmt passed. Raw duplicate JSON object keys in ProviderIds collapse to the last value through Vec<Value>. A conflict may become a false match. Preserve conflicting, non-string and identical repeats safely, pin raw bytes tests.

### 2026-12-12 attempt 2 · Jellyfin source worker · Gemini 4 Neon (High)

Clarified `docs/specs/jellyfin-source.spec.md` for exact duplicate JSON keys in `ProviderIds` and repeated matching-evidence fields, added raw-bytes tests first (observed failing on `Vec<Value>`: conflicting exact duplicate `Imdb` collapsed to `Some("tt7654321")` instead of `Some("")` and conflicting item-level fields collapsed to the last value), then replaced `Records.items: Vec<Value>` in `packages/jellyfin-source/src/catalogue.rs` with streaming `RawRow`/`RawItem`/`RawProviderIds` deserializers that inspect raw `MapAccess` key-value pairs before any `Value` map collapse. Tracked per-namespace `IdSlot` (`Absent | Value(String) | Invalid`) in `RawProviderIds` so exact duplicate keys (including JSON-escaped duplicates), mixed-case keys, non-string entries before or after strings, and A->B->A conflicts resolve safely to `Some("")`, while identical repeats stay verbatim and unrelated namespaces are ignored. Tracked item-level `ProviderIds` (`ProviderIdsField`) and `Id`, `Type`, `ChildCount`, `ProductionYear`, `ParentIndexNumber`, `IndexNumber`, `IndexNumberEnd` (`FieldState<T>`) so inconsistent repeated matching fields withhold all IDs (or drop conflicting `Id`), non-object array elements drain safely without failing the page or corrupting cursor counts, and safe valid sibling rows are preserved.

Changed `docs/specs/jellyfin-source.spec.md`, `packages/jellyfin-source/src/catalogue.rs`, `packages/jellyfin-source/src/lib.rs` and `.agents/state/tasks/open/T-021-jellyfin.md`. Added three raw-bytes tests in `packages/jellyfin-source/src/lib.rs` covering exact/escaped duplicate `ProviderIds` conflicts, non-string repeats, identical repeats, duplicate item-level `ProviderIds`/`ProductionYear`/`Type`/episode coordinates, conflicting `Id`, non-object rows, cursor advancement and valid sibling rows across `children` and `resume`.

Code review in changes mode covered `rust.rules`, `rust-errors.rules`, `rust-ownership.rules`, `module-design.rules`, `data-boundaries.rules` and `testing.rules`. One finding fixed, zero open: BP-MOD-018 (confidence 80) in `packages/jellyfin-source/src/catalogue.rs` removed the duplicated `parse_kind` match table and deserialized `Kind` via `serde::de::value::StrDeserializer` so `Kind`'s `#[derive(Deserialize)]` remains the single source of truth.

Final commands exited 0: `cargo fmt -p yaai-jellyfin-source -- --check`, `cargo test -p yaai-jellyfin-source --offline` (37 passed, 2 suites), `cargo clippy -p yaai-jellyfin-source --all-targets --offline -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-jellyfin-source --no-deps --document-private-items --offline`, `bin/doc-links check packages/jellyfin-source docs/specs/jellyfin-source.spec.md` (`findings=0`), `pnpm exec oxfmt --check docs/specs/jellyfin-source.spec.md`, `git diff --check -- packages/jellyfin-source/src docs/specs/jellyfin-source.spec.md`. Note: unscoped `bin/doc-links check` reports 9 pre-existing/unrelated findings in `packages/profile-store/`. Ready for independent validation.

### Validation 2026-12-12 Anthropic Claude Opus 5.5 attempt 2 PASS

6993be5. 37 tests, scoped Clippy, fmt and doc links passed. Conflicting, escaped and non-string duplicates rejected before map collapse. Identical repeats retained. Private target/debug 20,460,536 KiB, below cleanup trigger. Closed by orchestrator.
