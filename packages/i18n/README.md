# Message catalogue

Every interface string, rendered natively with ICU4X. Edit `messages/<bundle>/<locale>.json`; the build checks every
declared locale and regenerates the typed `Message` enum.

```rust
use yaai_i18n::{Formatters, Locale, Message};

let mut formatters = Formatters::new();
let label = Message::SampleTaskCount { count: 2 }.render(Locale::FrCa, &mut formatters);
```

Add a locale or bundle in `messages/catalogue.json`. Read the [message catalogue contract](../../docs/specs/message-catalogue.spec.md).
