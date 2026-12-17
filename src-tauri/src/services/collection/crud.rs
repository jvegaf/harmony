//! Port-backed synchronous methods for `CollectionService`. All SQL now lives in the
//! SQLite adapter; this module only translates port values into the app's value types.

use std::collections::HashSet;

use harmony_domain::{
    CollectionAccount, CollectionItem, FollowHealth, ScrapedCollectionItem,
};

use super::{AccountToRefresh, CollectionService};
use crate::error::Result;
use crate::services::watch_gate::CheckGate;

impl CollectionService {
    /// Insert a collection-account row + its local state row. Idempotent on URL (the
    /// deterministic id encodes it): re-linking re-enables and refreshes the profile.
    pub fn link_account(
        &self,
        url: &str,
        source_type: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<CollectionAccount> {
        Ok(self.repo.link_account(
            url,
            source_type,
            external_id,
            username,
            name,
            avatar_url,
        )?)
    }

    pub fn get_account(&self, id: &str) -> Result<CollectionAccount> {
        Ok(self.repo.get_account(id)?)
    }

    pub fn list_accounts(&self) -> Result<Vec<CollectionAccount>> {
        Ok(self.repo.list_accounts()?)
    }

    /// Unlink an account: delete it; the cascade removes items + state locally.
    pub fn unlink_account(&self, id: &str) -> Result<()> {
        Ok(self.repo.unlink_account(id)?)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<CollectionAccount> {
        Ok(self.repo.set_enabled(id, enabled)?)
    }

    /// Backfill the account's profile (fan_id, handle, display name, avatar) from a
    /// completed page fetch.
    pub fn set_profile(
        &self,
        id: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<()> {
        Ok(self
            .repo
            .set_profile(id, external_id, username, name, avatar_url)?)
    }

    /// Upsert a scraped batch. Rows whose content is unchanged are left untouched so
    /// steady-state rescans don't churn the rows for nothing. Returns how many were NEW.
    pub fn upsert_items(&self, account_id: &str, items: &[ScrapedCollectionItem]) -> Result<usize> {
        Ok(self.repo.upsert_items(account_id, items)?)
    }

    /// Deterministic ids of every item already stored for an account — the incremental
    /// scrape's stop set.
    pub fn known_item_ids(&self, account_id: &str) -> Result<HashSet<String>> {
        Ok(self.repo.known_item_ids(account_id)?)
    }

    /// The union of owned items across enabled accounts, newest purchases first,
    /// deduped by URL. A track purchase whose URL matches no release directly is
    /// matched to the discovery release containing that track via the pure matcher.
    pub fn list_items(&self) -> Result<Vec<CollectionItem>> {
        use super::matching::PurchaseMatcher;

        let rows = self.repo.item_rows()?;
        let matcher = PurchaseMatcher::from_rows(&rows.tracks);
        let mut seen_urls = HashSet::new();
        let mut items = Vec::new();
        for mut item in rows.items {
            if item.matched_release_id.is_none() {
                let title = (item.item_type == "track")
                    .then_some(item.title.as_deref())
                    .flatten();
                item.matched_release_id = matcher.release_for(&item.url, title);
            }
            if seen_urls.insert(item.url.clone()) {
                items.push(item);
            }
        }
        Ok(items)
    }

    pub fn mark_checked(
        &self,
        account_id: &str,
        health: FollowHealth,
        error: Option<&str>,
        item_count: Option<i64>,
        walk_complete: Option<bool>,
    ) -> Result<()> {
        Ok(self.repo.mark_checked(
            account_id,
            &health,
            error,
            item_count,
            walk_complete,
        )?)
    }

    /// Whether this account's last collection walk covered everything.
    pub fn last_walk_complete(&self, account_id: &str) -> Result<bool> {
        Ok(self.repo.last_walk_complete(account_id)?)
    }

    /// Local refresh-state fields for the check gate (cooldown + failure backoff).
    pub fn get_check_gate(&self, account_id: &str) -> Result<CheckGate> {
        let gate = self.repo.get_check_gate(account_id)?;
        Ok(CheckGate {
            last_checked_at: gate.last_checked_at,
            health: gate.health,
            last_error: gate.last_error,
            consecutive_failures: gate.consecutive_failures,
        })
    }

    pub fn enabled_accounts(&self) -> Result<Vec<AccountToRefresh>> {
        Ok(self.repo.enabled_accounts()?)
    }

    pub fn account_to_refresh(&self, id: &str) -> Result<AccountToRefresh> {
        Ok(self.repo.account_to_refresh(id)?)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use rusqlite::Connection;

    use super::*;

    fn service() -> CollectionService {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for migration in crate::db::schema::get_migrations() {
            conn.execute_batch(migration.sql).unwrap();
        }
        CollectionService::new(Arc::new(Mutex::new(conn)), PathBuf::new())
    }

    #[test]
    fn walk_completeness_round_trips_through_account_state() {
        let svc = service();
        let account = svc
            .link_account(
                "https://bandcamp.com/fan",
                "bandcamp",
                None,
                None,
                None,
                None,
            )
            .unwrap();

        // Never walked: the incremental early exit must not be trusted.
        assert!(!svc.last_walk_complete(&account.id).unwrap());

        svc.mark_checked(&account.id, FollowHealth::Ok, None, Some(10), Some(true))
            .unwrap();
        assert!(svc.last_walk_complete(&account.id).unwrap());

        // A failed check leaves coverage untouched…
        svc.mark_checked(&account.id, FollowHealth::Error, Some("boom"), None, None)
            .unwrap();
        assert!(svc.last_walk_complete(&account.id).unwrap());

        // …and so does an OK check that doesn't report on it.
        svc.mark_checked(&account.id, FollowHealth::Ok, None, None, None)
            .unwrap();
        assert!(svc.last_walk_complete(&account.id).unwrap());

        // A capped walk (MAX_BATCHES) demotes coverage until a full walk finishes.
        svc.mark_checked(&account.id, FollowHealth::Ok, None, None, Some(false))
            .unwrap();
        assert!(!svc.last_walk_complete(&account.id).unwrap());
    }
}
