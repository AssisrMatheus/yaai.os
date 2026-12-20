//! Channels authorized by the signed-in TV account.
//! spec: docs/specs/youtube-source.spec.md#channel-selection

use super::{AccessToken, SourceError, VideoPage, collection_page, innertube, tile_label};
use serde_json::{Value, json};

/// One enabled channel. Only the account worker retains the page identifier.
pub struct Identity {
    /// Provider display name.
    pub name: String,
    /// Optional public handle for disambiguating similar names.
    pub handle: Option<String>,
    /// Public avatar on an approved host.
    pub image: Option<String>,
    /// Empty for the owner.
    page: String,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity").finish_non_exhaustive()
    }
}

impl Identity {
    /// Value for the profile grant. Never pass this to the interface.
    #[must_use]
    pub fn page(&self) -> &str {
        &self.page
    }
}

/// Reject malformed or oversized page headers at both input boundaries.
pub(crate) fn valid_page(page: &str) -> bool {
    (1..=32).contains(&page.len()) && page.bytes().all(|c| c.is_ascii_digit())
}

impl AccessToken {
    /// Match the active channel without exposing its identifier to the UI.
    #[must_use]
    pub fn is_current(&self, channel: &Identity) -> bool {
        self.page.as_deref().unwrap_or_default() == channel.page()
    }
    /// Select a stored page, or the owner for the empty string.
    /// # Errors
    /// Rejects malformed identifiers without changing the current channel.
    pub fn select_page(&mut self, page: &str) -> Result<(), SourceError> {
        if !page.is_empty() && !valid_page(page) {
            return Err(SourceError::InvalidResponse);
        }
        self.page = (!page.is_empty()).then(|| page.to_owned());
        Ok(())
    }

    /// The owner lists the channels even when a brand channel is active.
    /// # Errors
    /// Returns an error for failed reads or missing or ambiguous account lists.
    pub fn identities(&self) -> Result<Vec<Identity>, SourceError> {
        let mut owner = self.clone();
        owner.page = None;
        let data = innertube(
            &owner,
            "account/accounts_list",
            json!({
                "accountReadMask":{"returnOwner":true,"returnBrandAccounts":true,"returnPersonaAccounts":false}
            }),
        )?;
        parse(&data)
    }
}

/// Accept only the owner and direct brand accounts, never nested menu actions.
fn parse(data: &Value) -> Result<Vec<Identity>, SourceError> {
    let invalid = SourceError::InvalidResponse;
    let items = data
        .pointer(
            "/contents/0/accountSectionListRenderer/contents/0/accountItemSectionRenderer/contents",
        )
        .and_then(Value::as_array)
        .ok_or(invalid)?;
    let mut identities = Vec::new();
    for item in items.iter().filter_map(|row| row.get("accountItem")) {
        if item.get("isDisabled") != Some(&Value::Bool(false))
            || item.get("hasChannel") != Some(&Value::Bool(true))
        {
            continue;
        }
        let tokens = item
            .pointer("/serviceEndpoint/selectActiveIdentityEndpoint/supportedTokens")
            .and_then(Value::as_array)
            .ok_or(invalid)?;
        let mut pages = tokens.iter().filter_map(|t| t.get("pageIdToken"));
        let page = match (pages.next(), pages.next()) {
            (None, None) if item.get("isSelected") == Some(&Value::Bool(true)) => "",
            (Some(token), None) => token
                .get("pageId")
                .and_then(Value::as_str)
                .filter(|p| valid_page(p))
                .ok_or(invalid)?,
            _ => return Err(invalid),
        };
        if identities.iter().any(|known: &Identity| known.page == page) {
            return Err(invalid);
        }
        let image = item
            .pointer("/accountPhoto/thumbnails")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .rev()
            .filter_map(|photo| photo.get("url")?.as_str())
            .find(|url| crate::approved_branding(url))
            .map(str::to_owned);
        identities.push(Identity {
            name: item
                .get("accountName")
                .and_then(tile_label)
                .ok_or(invalid)?,
            handle: item.get("channelHandle").and_then(tile_label),
            image,
            page: page.to_owned(),
        });
    }
    if identities.is_empty() {
        return Err(invalid);
    }
    Ok(identities)
}

/// The Data API's myRating filter is scoped to the account owner.
pub(crate) fn channel_likes(
    token: &AccessToken,
    cursor: Option<&str>,
) -> Result<VideoPage, SourceError> {
    let payload = cursor.map_or_else(
        || json!({"browseId":"VLLL"}),
        |key| json!({"continuation":key}),
    );
    innertube(token, "browse", payload).map(|response| collection_page(&response))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Direct enabled channels only, with a single unambiguous page token.
    #[test]
    fn account_list_keeps_owner_and_validated_brands_separate() {
        let item = |selected: bool, tokens: Value| {
            json!({"accountItem":{
                "isSelected":selected,"isDisabled":false,"hasChannel":true,
                "accountName":{"simpleText":"Studio"},"channelHandle":{"simpleText":"@studio"},
                "serviceEndpoint":{"selectActiveIdentityEndpoint":{"supportedTokens":tokens}}
            }})
        };
        let response = |items: Value| json!({"contents":[{"accountSectionListRenderer":{"contents":[{"accountItemSectionRenderer":{"contents":items}}]}}]});
        let owner = item(true, json!([{"accountStateToken":{}}]));
        let page = json!({"pageIdToken":{"pageId":"123"}});
        let brand = item(false, json!([page]));
        let result = parse(&response(
            json!([owner,brand,{"accountItem":{"isDisabled":true}}]),
        ))
        .expect("channels");
        assert_eq!(
            result.iter().map(Identity::page).collect::<Vec<_>>(),
            ["", "123"]
        );
        assert_eq!(result[1].handle.as_deref(), Some("@studio"));
        for bad in [
            json!([]),
            json!([page, page]),
            json!([{"pageIdToken":{"pageId":"1\n2"}}]),
        ] {
            assert!(parse(&response(json!([item(false, bad)]))).is_err());
        }
        assert!(parse(&response(json!([brand, brand]))).is_err());
    }
}
