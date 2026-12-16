//! Share-intent intake (#62) + outbound share sheet.
//!
//! `take_shared_texts` drains URLs shared INTO the app. On desktop nothing is ever
//! queued, so it returns an empty list — the command exists to keep the frontend
//! wiring unconditional-safe.
//!
//! `share_url` opens the OS share sheet to share a URL OUT. Desktop keeps its own
//! Open/Copy URL menu items and never surfaces the Share action, so it is a no-op here.

use crate::error::Result;

/// Take (and clear) all pending shared texts. Each entry is the raw shared text of one
/// share — often a bare URL, but share sheets commonly wrap it in prose; URL extraction
/// happens frontend-side next to the rest of the discovery-link parsing
/// (`shared/utils/discoveryLinks.ts`).
#[tauri::command]
pub fn take_shared_texts() -> Result<Vec<String>> {
    Ok(Vec::new())
}

/// Open the OS share sheet for a URL. Desktop no-op.
#[tauri::command]
pub fn share_url(url: String, title: Option<String>, app: tauri::AppHandle) -> Result<()> {
    let _ = (url, title, app);
    Ok(())
}
