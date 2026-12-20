//! Single-use read-ahead for one signed-in account. A prefetch fills the buffer with
//! the same signed-in reads a route makes; the route takes a matching response once.
//! Keys are a digest of endpoint, client identity and body, never a credential.
//! spec: docs/specs/tv-prefetch.spec.md#youtube-worker

use std::{
    cell::RefCell,
    fmt,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

use super::{Body, Request, Response, SourceError, VideoId};

/// Injected monotonic clock, so expiry is decided without sleeping in tests.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// Most responses one account keeps at a time.
const CAPACITY: usize = 16;
/// A prefetched response is used within this time of its arrival or not at all.
const LIFETIME: Duration = Duration::from_secs(60);
/// A prepared recording is reused only within this time of its arrival.
const PREPARED_LIFETIME: Duration = Duration::from_secs(300);

/// Digest of one request's varying, non-secret dimensions.
type Key = [u8; 32];

/// One buffered response and when it arrived.
struct Entry {
    /// Request digest.
    key: Key,
    /// Arrival time on the injected clock.
    arrival: Instant,
    /// Successful provider response.
    response: Response,
}

/// Shared state behind every clone of one account's buffer.
struct Shared {
    /// Time source for arrival and expiry.
    clock: Clock,
    /// Oldest first, at most [`CAPACITY`].
    entries: Mutex<Vec<Entry>>,
}

/// Bounded, expiring buffer owned by one account. Clones share the same entries.
/// Owner: one signed-in account on its worker. Lifetime: 60 s, taken at most once.
/// Trigger: the account clears it before any write by the viewer. Budget: 16 entries,
/// each already capped by its request's response limit.
#[derive(Clone)]
pub struct ReadAhead(Arc<Shared>);

impl fmt::Debug for ReadAhead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadAhead").finish_non_exhaustive()
    }
}

impl ReadAhead {
    /// An empty buffer reading time from `clock`.
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        Self(Arc::new(Shared {
            clock,
            entries: Mutex::new(Vec::new()),
        }))
    }

    /// Discard every buffered response, after a write by the viewer.
    pub fn clear(&self) {
        if let Ok(mut entries) = self.0.entries.lock() {
            entries.clear();
        }
    }

    /// Number of fresh entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.with_fresh(|entries| entries.len()).unwrap_or_default()
    }

    /// Whether no fresh entry is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Run `use_entries` on the entries after dropping expired ones.
    fn with_fresh<T>(&self, use_entries: impl FnOnce(&mut Vec<Entry>) -> T) -> Option<T> {
        let now = (self.0.clock)();
        let mut entries = self.0.entries.lock().ok()?;
        entries.retain(|entry| now.saturating_duration_since(entry.arrival) < LIFETIME);
        Some(use_entries(&mut entries))
    }

    /// Remove and return a fresh response.
    fn take(&self, key: &Key) -> Option<Response> {
        self.with_fresh(|entries| {
            let position = entries.iter().position(|entry| &entry.key == key)?;
            Some(entries.remove(position).response)
        })
        .flatten()
    }

    /// Return a copy of a fresh response and keep it for the route.
    fn peek(&self, key: &Key) -> Option<Response> {
        self.with_fresh(|entries| {
            entries
                .iter()
                .find(|entry| &entry.key == key)
                .map(|entry| entry.response.clone())
        })
        .flatten()
    }

    /// Keep a response, replacing the same key and evicting the oldest beyond the bound.
    fn store(&self, key: Key, response: Response) {
        let arrival = (self.0.clock)();
        let _stored = self.with_fresh(|entries| {
            entries.retain(|entry| entry.key != key);
            if entries.len() >= CAPACITY {
                let _evicted = entries.remove(0);
            }
            entries.push(Entry {
                key,
                arrival,
                response,
            });
        });
    }
}

/// How signed-in reads inside a [`read_ahead`] scope use the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Prefetch: reuse a fresh entry, otherwise read and keep a successful response.
    Fill,
    /// Route read: take a fresh entry once, otherwise read without keeping.
    Take,
}

thread_local! {
    /// Scoped to one synchronous account action on the calling worker thread.
    static SCOPE: RefCell<Option<(ReadAhead, Mode)>> = const { RefCell::new(None) };
}

/// Restores the enclosing scope when a [`read_ahead`] call ends, even on unwind.
struct Restore(Option<(ReadAhead, Mode)>);

impl Drop for Restore {
    fn drop(&mut self) {
        SCOPE.set(self.0.take());
    }
}

/// Run one account action with its signed-in reads routed through `buffer`.
/// Outside such a scope every request goes to the network unchanged.
/// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
pub fn read_ahead<T>(buffer: &ReadAhead, mode: Mode, read: impl FnOnce() -> T) -> T {
    let _restore = Restore(SCOPE.replace(Some((buffer.clone(), mode))));
    read()
}

/// Digest endpoint, client identity and body. The bearer is deliberately excluded.
fn key(request: &Request<'_>) -> Key {
    let mut hash = Sha256::new();
    hash.update(request.endpoint.as_bytes());
    hash.update([0]);
    hash.update(request.page.unwrap_or_default().as_bytes());
    hash.update([0]);
    hash.update(request.user_agent.unwrap_or_default().as_bytes());
    hash.update([0]);
    match request.body {
        Some(Body::Form(data)) => {
            hash.update(b"f");
            hash.update(data);
        }
        Some(Body::Json(data)) => {
            hash.update(b"j");
            hash.update(data);
        }
        None => hash.update(b"-"),
    }
    hash.finalize().into()
}

/// Consult the active scope for a signed-in request; `fetch` performs the network read.
/// spec: docs/specs/tv-prefetch.spec.md#handover
pub(super) fn through(
    request: &Request<'_>,
    fetch: impl FnOnce() -> Result<Response, SourceError>,
) -> Result<Response, SourceError> {
    let scope = if request.bearer.is_some() {
        SCOPE.with_borrow(Clone::clone)
    } else {
        None
    };
    let Some((buffer, mode)) = scope else {
        return fetch();
    };
    let key = key(request);
    match mode {
        Mode::Take => buffer.take(&key).map_or_else(fetch, Ok),
        Mode::Fill => {
            if let Some(response) = buffer.peek(&key) {
                return Ok(response);
            }
            let response = fetch()?;
            if response.status == 200 {
                buffer.store(key, response.clone());
            }
            Ok(response)
        }
    }
}

/// One prepared value for one video, reused at most once within five minutes.
/// Owner: one signed-in account. Trigger: the next preparation replaces it and a write by the
/// viewer clears it. Budget: one entry.
/// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
pub struct Prepared<T> {
    /// Time source for arrival and expiry.
    clock: Clock,
    /// Video, arrival and the prepared value.
    kept: Option<(VideoId, Instant, T)>,
}

impl<T> fmt::Debug for Prepared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Prepared").finish_non_exhaustive()
    }
}

impl<T> Prepared<T> {
    /// Nothing prepared yet.
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        Self { clock, kept: None }
    }

    /// Replace any earlier preparation with this one.
    pub fn keep(&mut self, video: VideoId, value: T) {
        self.kept = Some((video, (self.clock)(), value));
    }

    /// Forget the preparation, after a write by the viewer.
    pub fn clear(&mut self) {
        self.kept = None;
    }

    /// Hand over a fresh preparation for exactly `video` and forget it. An expired one is dropped.
    pub fn take(&mut self, video: &VideoId) -> Option<T> {
        let now = (self.clock)();
        let (kept, arrival, _) = self.kept.as_ref()?;
        if now.saturating_duration_since(*arrival) >= PREPARED_LIFETIME {
            self.kept = None;
            return None;
        }
        if kept != video {
            return None;
        }
        self.kept.take().map(|(_, _, value)| value)
    }
}

#[cfg(test)]
mod tests {
    //! Buffer behaviour with an injected clock and a counting fake network.
    use super::*;
    use std::{cell::Cell, sync::atomic::AtomicU64, sync::atomic::Ordering};

    /// Start time plus a settable offset in seconds.
    fn clock() -> (Clock, Arc<AtomicU64>) {
        #[expect(
            clippy::disallowed_methods,
            reason = "BP-RUST-075: one fixed origin for the injected test clock"
        )]
        let origin = Instant::now();
        let offset = Arc::new(AtomicU64::new(0));
        let shared = Arc::clone(&offset);
        let clock: Clock = Arc::new(move || {
            origin
                .checked_add(Duration::from_secs(shared.load(Ordering::SeqCst)))
                .unwrap()
        });
        (clock, offset)
    }

    /// A signed-in JSON read for `body`.
    fn request(body: &[u8]) -> Request<'_> {
        Request {
            endpoint: "https://www.youtube.com/youtubei/v1/browse",
            body: Some(Body::Json(body)),
            bearer: Some("fixture"),
            page: None,
            user_agent: Some("TV client"),
            timeout: crate::REQUEST_TIMEOUT,
            limit: crate::RESPONSE_LIMIT,
        }
    }

    /// A response whose body names its origin.
    fn response(status: u16, body: &[u8]) -> Response {
        Response {
            status,
            content_type: None,
            body: body.to_vec(),
        }
    }

    /// Counts network reads and answers with `status`.
    fn network(
        calls: &Cell<u32>,
        status: u16,
    ) -> impl FnOnce() -> Result<Response, SourceError> + '_ {
        move || {
            calls.set(calls.get().saturating_add(1));
            Ok(response(status, b"network"))
        }
    }

    /// spec: docs/specs/tv-prefetch.spec.md#handover
    #[test]
    fn fill_keeps_and_take_uses_once() {
        let (clock, _) = clock();
        let buffer = ReadAhead::new(clock);
        let calls = Cell::new(0);
        let first = read_ahead(&buffer, Mode::Fill, || {
            through(&request(b"a"), network(&calls, 200))
        });
        assert_eq!(first.unwrap().body, b"network");
        let again = read_ahead(&buffer, Mode::Fill, || {
            through(&request(b"a"), network(&calls, 200))
        });
        assert!(again.is_ok());
        assert_eq!(
            calls.get(),
            1,
            "a fresh entry is reused by a second prefetch"
        );
        let taken = read_ahead(&buffer, Mode::Take, || {
            through(&request(b"a"), network(&calls, 200))
        });
        assert!(taken.is_ok());
        assert_eq!(calls.get(), 1, "the route takes the prefetched response");
        assert!(buffer.is_empty());
        let after = read_ahead(&buffer, Mode::Take, || {
            through(&request(b"a"), network(&calls, 200))
        });
        assert!(after.is_ok());
        assert_eq!(calls.get(), 2, "a taken response is gone");
        assert!(buffer.is_empty(), "take never keeps a network response");
    }

    /// spec: docs/specs/tv-prefetch.spec.md#handover
    #[test]
    fn only_success_is_kept_and_other_requests_miss() {
        let (clock, _) = clock();
        let buffer = ReadAhead::new(clock);
        let calls = Cell::new(0);
        let refused = read_ahead(&buffer, Mode::Fill, || {
            through(&request(b"a"), network(&calls, 401))
        });
        assert_eq!(refused.unwrap().status, 401);
        assert!(buffer.is_empty());
        let _kept = read_ahead(&buffer, Mode::Fill, || {
            through(&request(b"a"), network(&calls, 200))
        });
        let _other = read_ahead(&buffer, Mode::Take, || {
            through(&request(b"b"), network(&calls, 200))
        });
        assert_eq!(calls.get(), 3);
        let anonymous = Request {
            bearer: None,
            ..request(b"a")
        };
        let _plain = read_ahead(&buffer, Mode::Take, || {
            through(&anonymous, network(&calls, 200))
        });
        assert_eq!(
            calls.get(),
            4,
            "requests without a bearer never use the buffer"
        );
        let _outside = through(&request(b"a"), network(&calls, 200));
        assert_eq!(calls.get(), 5, "outside a scope nothing changes");
        assert_eq!(buffer.len(), 1);
    }

    /// spec: docs/specs/tv-prefetch.spec.md#handover
    #[test]
    fn entries_expire_after_sixty_seconds() {
        let (clock, offset) = clock();
        let buffer = ReadAhead::new(clock);
        let calls = Cell::new(0);
        let _kept = read_ahead(&buffer, Mode::Fill, || {
            through(&request(b"a"), network(&calls, 200))
        });
        offset.store(59, Ordering::SeqCst);
        assert_eq!(buffer.len(), 1);
        offset.store(60, Ordering::SeqCst);
        let _late = read_ahead(&buffer, Mode::Take, || {
            through(&request(b"a"), network(&calls, 200))
        });
        assert_eq!(calls.get(), 2, "an expired entry is never served");
        assert!(buffer.is_empty());
    }

    /// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
    #[test]
    fn holds_at_most_sixteen_and_evicts_the_oldest() {
        let (clock, _) = clock();
        let buffer = ReadAhead::new(clock);
        let calls = Cell::new(0);
        for index in 0..=16_u8 {
            let body = [index];
            let _kept = read_ahead(&buffer, Mode::Fill, || {
                through(&request(&body), network(&calls, 200))
            });
        }
        assert_eq!(buffer.len(), 16);
        let _oldest = read_ahead(&buffer, Mode::Take, || {
            through(&request(&[0]), network(&calls, 200))
        });
        assert_eq!(calls.get(), 18, "the oldest entry was evicted");
        let _newest = read_ahead(&buffer, Mode::Take, || {
            through(&request(&[16]), network(&calls, 200))
        });
        assert_eq!(calls.get(), 18);
    }

    /// spec: docs/specs/tv-prefetch.spec.md#handover
    #[test]
    fn clear_discards_everything_and_scopes_nest() {
        let (clock, _) = clock();
        let buffer = ReadAhead::new(clock);
        let calls = Cell::new(0);
        read_ahead(&buffer, Mode::Fill, || {
            let _kept = through(&request(b"a"), network(&calls, 200));
            read_ahead(&buffer, Mode::Take, || {
                let _taken = through(&request(b"a"), network(&calls, 200));
            });
            let _kept = through(&request(b"b"), network(&calls, 200));
        });
        assert_eq!(calls.get(), 2);
        assert_eq!(buffer.len(), 1, "the outer fill scope is restored");
        buffer.clear();
        assert!(buffer.is_empty());
        assert!(SCOPE.with_borrow(Option::is_none));
    }

    /// The credential never reaches the key.
    #[test]
    fn key_ignores_the_bearer() {
        let other = Request {
            bearer: Some("another account token"),
            ..request(b"a")
        };
        assert_eq!(key(&request(b"a")), key(&other));
        assert_ne!(
            key(&other),
            key(&Request {
                page: Some("123"),
                ..other
            })
        );
        let form = Request {
            body: Some(Body::Form(b"a")),
            ..request(b"a")
        };
        assert_ne!(key(&request(b"a")), key(&form));
    }

    /// Kind 28 reuses the start kept by kind 51 for the same video within 300 s, once.
    /// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
    #[test]
    fn prepared_recording_is_reused_once_within_five_minutes() {
        let (clock, offset) = clock();
        let video = VideoId::try_from("dQw4w9WgXcQ").unwrap();
        let other = VideoId::try_from("aaaaaaaaaaa").unwrap();
        let mut prepared = Prepared::new(clock);
        prepared.keep(video.clone(), 7);
        assert_eq!(prepared.take(&other), None, "another video reads normally");
        offset.store(299, Ordering::SeqCst);
        assert_eq!(prepared.take(&video), Some(7));
        assert_eq!(prepared.take(&video), None, "used at most once");
        prepared.keep(video.clone(), 8);
        offset.store(599, Ordering::SeqCst);
        assert_eq!(prepared.take(&video), None, "expired after 300 s");
        offset.store(0, Ordering::SeqCst);
        assert_eq!(
            prepared.take(&video),
            None,
            "an expired preparation is dropped"
        );
    }
}
