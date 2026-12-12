//! The HTTP port and its reqwest implementation.

use std::fmt;
use std::io::{self, Read};
use std::sync::Arc;
use std::time::Duration;

use url::Url;

/// Largest response body the adapter reads.
// spec: docs/specs/plex-source.spec.md#transport
pub(crate) const MAX_BODY_BYTES: u64 = 4 * 1024 * 1024;

/// Limit for one metadata request.
// spec: docs/specs/plex-source.spec.md#transport
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Connect budget for a first pass over competing LAN addresses.
/// spec: docs/specs/plex-source.spec.md#server-choice
const LAN_CONNECT: Duration = Duration::from_millis(750);

/// HTTP method the adapter uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST` with an empty body.
    Post,
}

/// One HTTPS request built by the adapter.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// HTTP method.
    pub method: Method,
    /// Absolute HTTPS URL. Never carries a token.
    pub url: Url,
    /// Header names and values, tokens included.
    pub headers: Vec<(&'static str, String)>,
    /// Limit for the whole exchange.
    pub timeout: Duration,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| *name).collect();
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("host", &self.url.host_str())
            .field("headers", &names)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// A received response: status and bounded body.
#[derive(Clone, PartialEq, Eq)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Body bytes, at most 4 MiB.
    pub body: Vec<u8>,
}

impl fmt::Debug for Response {
    // The body can hold tokens, so only its length is shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Why an exchange produced no response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportFailure {
    /// The limit elapsed.
    Timeout,
    /// No connection or TLS session could be made.
    Connect,
    /// The body exceeded 4 MiB.
    BodyTooLarge,
    /// The server answered with a redirect, which the adapter never follows.
    Redirect,
    /// Any other failure.
    Other,
}

/// A failed exchange, without URL, headers or body.
#[derive(Debug, thiserror::Error)]
#[error("plex transport failed: {kind:?}")]
pub struct TransportError {
    /// What failed.
    pub kind: TransportFailure,
    /// The underlying cause, URL removed.
    #[source]
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl TransportError {
    /// A failure of `kind` without an underlying cause, for fakes.
    #[must_use]
    pub fn new(kind: TransportFailure) -> Self {
        Self { kind, source: None }
    }
}

impl From<reqwest::Error> for TransportError {
    fn from(error: reqwest::Error) -> Self {
        let kind = if error.is_timeout() {
            TransportFailure::Timeout
        } else if error.is_connect() {
            TransportFailure::Connect
        } else if error.is_redirect() {
            TransportFailure::Redirect
        } else {
            TransportFailure::Other
        };
        Self {
            kind,
            source: Some(Box::new(error.without_url())),
        }
    }
}

/// Sends one request and returns the status and bounded body.
///
/// The adapter's only route to the network. A fake implements it in tests.
pub trait Transport {
    /// Share a client only when the transport permits concurrent identity probes.
    fn shared(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
        None
    }

    /// Optional short-connect client for competing local addresses only.
    /// A failed batch still gets its ordinary identity probes before a remote attempt.
    fn local_race(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
        None
    }

    /// Performs `request` once, without redirects.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError`] when no complete response arrives within the request's limit or the body exceeds 4 MiB.
    fn send(&self, request: &Request) -> Result<Response, TransportError>;
}

impl<T: Transport + ?Sized> Transport for &T {
    fn shared(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
        (**self).shared()
    }

    fn local_race(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
        (**self).local_race()
    }

    fn send(&self, request: &Request) -> Result<Response, TransportError> {
        (**self).send(request)
    }
}

/// The blocking reqwest transport with verified device roots.
// spec: docs/specs/plex-source.spec.md#transport
#[derive(Debug, Clone)]
pub struct HttpTransport {
    /// Shared client: HTTPS only, verified TLS, no redirects.
    client: reqwest::blocking::Client,
}

impl HttpTransport {
    /// Builds the client. Call on a worker thread, outside any async runtime.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError`] when the TLS backend cannot initialise.
    pub fn new() -> Result<Self, TransportError> {
        Self::with_connect_limit(REQUEST_TIMEOUT)
    }

    /// Use exactly the same trust and redirect policy for both pools.
    fn with_connect_limit(limit: Duration) -> Result<Self, TransportError> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(limit)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self { client })
    }
}

impl Transport for HttpTransport {
    fn shared(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
        Some(Arc::new(self.clone()))
    }

    fn local_race(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
        Some(Arc::new(Self::with_connect_limit(LAN_CONNECT).ok()?))
    }

    fn send(&self, request: &Request) -> Result<Response, TransportError> {
        let builder = match request.method {
            Method::Get => self.client.get(request.url.clone()),
            Method::Post => self.client.post(request.url.clone()),
        };
        let builder = request
            .headers
            .iter()
            .fold(builder, |builder, (name, value)| {
                builder.header(*name, value)
            })
            .timeout(request.timeout);
        let response = builder.send()?;
        read_response(response.status(), response)
    }
}

/// Never let a truncated error body turn an HTTP refusal into a retryable read.
/// spec: docs/specs/plex-source.spec.md#transport
fn read_response(
    status: reqwest::StatusCode,
    response: impl Read,
) -> Result<Response, TransportError> {
    if status.is_redirection() {
        return Err(TransportError::new(TransportFailure::Redirect));
    }
    let mut body = Vec::new();
    if status.is_success() {
        let read = response
            .take(MAX_BODY_BYTES.saturating_add(1))
            .read_to_end(&mut body)
            .map_err(body_error)?;
        if u64::try_from(read).map_or(true, |read| read > MAX_BODY_BYTES) {
            return Err(TransportError::new(TransportFailure::BodyTooLarge));
        }
    }
    Ok(Response {
        status: status.as_u16(),
        body,
    })
}

/// Blocking reqwest wraps a body deadline in an I/O error of kind Other.
fn body_error(error: io::Error) -> TransportError {
    let error = match error.downcast::<reqwest::Error>() {
        Ok(source) => return source.into(),
        Err(error) => error,
    };
    let kind = if error.kind() == io::ErrorKind::TimedOut {
        TransportFailure::Timeout
    } else {
        TransportFailure::Other
    };
    TransportError {
        kind,
        source: Some(Box::new(error)),
    }
}

/// spec: docs/specs/plex-source.spec.md#transport
#[test]
fn status_precedes_body_failure_and_a_stall_stays_a_timeout() {
    use reqwest::StatusCode;
    struct Stall;
    impl Read for Stall {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::TimedOut.into())
        }
    }
    for status in [StatusCode::UNAUTHORIZED, StatusCode::SERVICE_UNAVAILABLE] {
        let response = read_response(status, Stall).expect("status already known");
        assert_eq!(response.status, status.as_u16());
        assert_eq!(response.body.len(), 0);
    }
    assert_eq!(
        read_response(StatusCode::OK, Stall).unwrap_err().kind,
        TransportFailure::Timeout
    );
}

#[cfg(test)]
pub(crate) mod fake {
    //! A scripted transport that records every request.

    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    use super::{Request, Response, Transport, TransportError, TransportFailure};

    /// Replies with queued outcomes in order and records requests.
    #[derive(Debug, Default)]
    pub(crate) struct FakeTransport {
        /// Outcomes still to return.
        replies: RefCell<VecDeque<Result<Response, TransportError>>>,
        /// Requests received so far.
        pub(crate) sent: RefCell<Vec<Request>>,
        /// Requests that found no scripted reply.
        unexpected: Cell<usize>,
    }

    impl FakeTransport {
        /// Queues a response with `status` and `body`.
        pub(crate) fn reply(self, status: u16, body: &str) -> Self {
            self.replies.borrow_mut().push_back(Ok(Response {
                status,
                body: body.as_bytes().to_vec(),
            }));
            self
        }

        /// Queues a transport failure.
        pub(crate) fn fail(self, error: TransportError) -> Self {
            self.replies.borrow_mut().push_back(Err(error));
            self
        }

        /// The request at `index`, failing the test loudly when absent.
        pub(crate) fn request(&self, index: usize) -> Request {
            let sent = self.sent.borrow();
            let Some(request) = sent.get(index) else {
                panic!("request {index} was not sent; {} sent", sent.len());
            };
            request.clone()
        }

        /// The value of header `name` on request `index`.
        pub(crate) fn header(&self, index: usize, name: &str) -> Option<String> {
            self.request(index)
                .headers
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.clone())
        }
    }

    impl Transport for FakeTransport {
        fn send(&self, request: &Request) -> Result<Response, TransportError> {
            self.sent.borrow_mut().push(request.clone());
            self.replies.borrow_mut().pop_front().unwrap_or_else(|| {
                self.unexpected.set(self.unexpected.get().saturating_add(1));
                Err(TransportError::new(TransportFailure::Other))
            })
        }
    }

    impl Drop for FakeTransport {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                assert!(
                    self.replies.borrow().is_empty(),
                    "scripted replies were not consumed"
                );
            }
        }
    }
}
