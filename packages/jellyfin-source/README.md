# Jellyfin source

Use `Jellyfin::login` or `Jellyfin::restore` on a synchronous worker. Request
libraries, their children, search results, recent items and resume points.
Pass each page's `next` cursor to the same operation until it returns `None`.

For direct playback, pair the returned stream URL with the session's
`Authorization` header on a trusted worker. Disable redirects. Keep the token
and header out of UI state, URLs and logs.

Run `cargo test --locked -p yaai-jellyfin-source` for the offline fixtures.
