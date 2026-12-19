//! Fake-backed tests: collection CRUD, ownership and gap logic are exercised through
//! the service's public methods with no SQLite connection or schema involved.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use harmony_domain::{
    deterministic_account_id, deterministic_collection_item_id, CollectionAccount, CollectionItem,
    FollowHealth, ScrapedCollectionItem,
};
use harmony_ports::{
    AccountToRefresh, CollectionRepository, ItemRows, LibraryTrackRow, OwnedItemRow, OwnershipRows,
    PortError, Result, TrackMatchRow, WatchGateState,
};

use super::{CollectionPorts, CollectionService};
use crate::services::discovery::normalize_url;

#[derive(Default)]
struct FakeCollections {
    accounts: Mutex<Vec<CollectionAccount>>,
    items: Mutex<Vec<CollectionItem>>,
    gates: Mutex<HashMap<String, WatchGateState>>,
    complete: Mutex<HashSet<String>>,
    library: Mutex<Vec<LibraryTrackRow>>,
    tracks: Mutex<Vec<TrackMatchRow>>,
}

impl FakeCollections {
    fn gate(&self, id: &str) -> WatchGateState {
        self.gates
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_insert(WatchGateState {
                last_checked_at: None,
                health: "unknown".into(),
                last_error: None,
                consecutive_failures: 0,
            })
            .clone()
    }
}

impl CollectionRepository for FakeCollections {
    fn link_account(
        &self,
        url: &str,
        source_type: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<CollectionAccount> {
        let mut accounts = self.accounts.lock().unwrap();
        let id = deterministic_account_id(&normalize_url(url));
        if let Some(account) = accounts.iter_mut().find(|a| a.id == id) {
            account.enabled = true;
            account.external_id = external_id
                .map(str::to_string)
                .or(account.external_id.clone());
            account.username = username.map(str::to_string).or(account.username.clone());
            account.name = name.map(str::to_string).or(account.name.clone());
            account.avatar_url = avatar_url
                .map(str::to_string)
                .or(account.avatar_url.clone());
            return Ok(account.clone());
        }
        let account = CollectionAccount {
            id,
            url: normalize_url(url),
            source_type: source_type.to_string(),
            external_id: external_id.map(str::to_string),
            username: username.map(str::to_string),
            name: name.map(str::to_string),
            avatar_url: avatar_url.map(str::to_string),
            enabled: true,
            date_added: "2020-01-01".into(),
            date_modified: "2020-01-01".into(),
            last_checked_at: None,
            health: "unknown".into(),
            last_error: None,
            item_count: 0,
        };
        accounts.push(account.clone());
        self.gate(&account.id);
        Ok(account)
    }

    fn get_account(&self, id: &str) -> Result<CollectionAccount> {
        self.accounts
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| PortError::Discovery(format!("Collection account not found: {id}")))
    }

    fn list_accounts(&self) -> Result<Vec<CollectionAccount>> {
        Ok(self.accounts.lock().unwrap().clone())
    }

    fn unlink_account(&self, id: &str) -> Result<()> {
        self.accounts.lock().unwrap().retain(|a| a.id != id);
        self.items.lock().unwrap().retain(|i| i.account_id != id);
        Ok(())
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<CollectionAccount> {
        let mut accounts = self.accounts.lock().unwrap();
        let account = accounts.iter_mut().find(|a| a.id == id).unwrap();
        account.enabled = enabled;
        Ok(account.clone())
    }

    fn set_profile(
        &self,
        id: &str,
        external_id: Option<&str>,
        username: Option<&str>,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<()> {
        let mut accounts = self.accounts.lock().unwrap();
        if let Some(account) = accounts.iter_mut().find(|a| a.id == id) {
            account.external_id = external_id
                .map(str::to_string)
                .or(account.external_id.clone());
            account.username = username.map(str::to_string).or(account.username.clone());
            account.name = name.map(str::to_string).or(account.name.clone());
            account.avatar_url = avatar_url
                .map(str::to_string)
                .or(account.avatar_url.clone());
        }
        Ok(())
    }

    fn upsert_items(&self, account_id: &str, items: &[ScrapedCollectionItem]) -> Result<usize> {
        let mut stored = self.items.lock().unwrap();
        let mut new_count = 0;
        for item in items {
            let url = normalize_url(&item.url);
            let id = deterministic_collection_item_id(account_id, &url);
            if let Some(existing) = stored.iter_mut().find(|i| i.id == id) {
                existing.item_type = item.item_type.clone();
                existing.artist = item.artist.clone();
                existing.title = item.title.clone();
            } else {
                new_count += 1;
                stored.push(CollectionItem {
                    id,
                    account_id: account_id.to_string(),
                    source_type: "bandcamp".into(),
                    item_type: item.item_type.clone(),
                    url,
                    external_id: item.external_id.clone(),
                    artist: item.artist.clone(),
                    title: item.title.clone(),
                    artwork_url: item.artwork_url.clone(),
                    purchased_at: item.purchased_at.clone(),
                    date_added: "2020-01-01".into(),
                    matched_release_id: None,
                });
            }
        }
        Ok(new_count)
    }

    fn known_item_ids(&self, account_id: &str) -> Result<HashSet<String>> {
        Ok(self
            .items
            .lock()
            .unwrap()
            .iter()
            .filter(|i| i.account_id == account_id)
            .map(|i| i.id.clone())
            .collect())
    }

    fn item_rows(&self) -> Result<ItemRows> {
        Ok(ItemRows {
            items: self.items.lock().unwrap().clone(),
            tracks: self.tracks.lock().unwrap().clone(),
        })
    }

    fn mark_checked(
        &self,
        account_id: &str,
        health: &FollowHealth,
        error: Option<&str>,
        _item_count: Option<i64>,
        walk_complete: Option<bool>,
    ) -> Result<()> {
        let mut gates = self.gates.lock().unwrap();
        let gate = gates
            .entry(account_id.to_string())
            .or_insert(WatchGateState {
                last_checked_at: None,
                health: "unknown".into(),
                last_error: None,
                consecutive_failures: 0,
            });
        gate.last_checked_at = Some("2020-01-01".into());
        gate.health = health.to_string();
        gate.last_error = error.map(str::to_string);
        if let Some(complete) = walk_complete {
            if complete {
                self.complete.lock().unwrap().insert(account_id.to_string());
            } else {
                self.complete.lock().unwrap().remove(account_id);
            }
        }
        Ok(())
    }

    fn last_walk_complete(&self, account_id: &str) -> Result<bool> {
        Ok(self.complete.lock().unwrap().contains(account_id))
    }

    fn get_check_gate(&self, account_id: &str) -> Result<WatchGateState> {
        Ok(self.gate(account_id))
    }

    fn enabled_accounts(&self) -> Result<Vec<AccountToRefresh>> {
        Ok(self
            .accounts
            .lock()
            .unwrap()
            .iter()
            .filter(|a| a.enabled)
            .map(|a| AccountToRefresh {
                id: a.id.clone(),
                url: a.url.clone(),
                name: a.name.clone(),
            })
            .collect())
    }

    fn account_to_refresh(&self, id: &str) -> Result<AccountToRefresh> {
        let account = self.get_account(id)?;
        Ok(AccountToRefresh {
            id: account.id,
            url: account.url,
            name: account.name,
        })
    }

    fn ownership_rows(&self) -> Result<OwnershipRows> {
        let enabled: HashSet<String> = self
            .accounts
            .lock()
            .unwrap()
            .iter()
            .filter(|a| a.enabled)
            .map(|a| a.id.clone())
            .collect();
        let owned = self
            .items
            .lock()
            .unwrap()
            .iter()
            .filter(|i| enabled.contains(&i.account_id))
            .map(|i| OwnedItemRow {
                item_type: i.item_type.clone(),
                url: i.url.clone(),
                title: i.title.clone(),
            })
            .collect();
        Ok(OwnershipRows {
            owned,
            fully_matched_release_ids: Vec::new(),
            tracks: self.tracks.lock().unwrap().clone(),
        })
    }

    fn library_tracks(&self) -> Result<Vec<LibraryTrackRow>> {
        Ok(self.library.lock().unwrap().clone())
    }
}

fn service() -> (CollectionService, Arc<FakeCollections>) {
    let fake = Arc::new(FakeCollections::default());
    let service = CollectionService::with_ports(
        CollectionPorts {
            repo: fake.clone() as Arc<dyn CollectionRepository>,
            legacy: None,
        },
        PathBuf::new(),
    );
    (service, fake)
}

fn item(item_type: &str, url: &str, title: &str) -> ScrapedCollectionItem {
    ScrapedCollectionItem {
        item_type: item_type.to_string(),
        url: url.to_string(),
        external_id: None,
        artist: Some("Artist".into()),
        title: Some(title.to_string()),
        artwork_url: None,
        purchased_at: Some("2020-01-01".into()),
    }
}

#[test]
fn fake_backed_service_links_lists_and_unlinks_accounts() {
    let (service, _) = service();
    let a = service
        .link_account(
            "https://a.bandcamp.com/fan",
            "bandcamp",
            None,
            None,
            None,
            None,
        )
        .unwrap();
    let b = service
        .link_account(
            "https://b.bandcamp.com/fan",
            "bandcamp",
            None,
            None,
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        service
            .list_accounts()
            .unwrap()
            .iter()
            .map(|x| x.id.as_str())
            .collect::<Vec<_>>(),
        [a.id.as_str(), b.id.as_str()]
    );
    service.set_enabled(&a.id, false).unwrap();
    assert_eq!(service.enabled_accounts().unwrap().len(), 1);
    assert_eq!(service.account_to_refresh(&b.id).unwrap().url, b.url);
    assert_eq!(
        service.get_account("missing").unwrap_err().to_string(),
        "Discovery error: Collection account not found: missing"
    );
    service.unlink_account(&a.id).unwrap();
    assert!(service.get_account(&a.id).is_err());
}

#[test]
fn fake_backed_service_upserts_only_new_items() {
    let (service, fake) = service();
    let account = service
        .link_account(
            "https://a.bandcamp.com/fan",
            "bandcamp",
            None,
            None,
            None,
            None,
        )
        .unwrap();
    let batch = vec![
        item("album", "https://a.bandcamp.com/album/x", "X"),
        item("track", "https://a.bandcamp.com/track/y", "Y"),
    ];
    assert_eq!(service.upsert_items(&account.id, &batch).unwrap(), 2);
    assert_eq!(service.upsert_items(&account.id, &batch).unwrap(), 0);
    assert_eq!(service.known_item_ids(&account.id).unwrap().len(), 2);
    assert_eq!(service.list_items().unwrap().len(), 2);
    assert_eq!(fake.items.lock().unwrap().len(), 2);
}

#[test]
fn fake_backed_service_derives_ownership_from_fake_rows() {
    let (service, fake) = service();
    service
        .link_account(
            "https://a.bandcamp.com/fan",
            "bandcamp",
            None,
            None,
            None,
            None,
        )
        .unwrap();
    *fake.tracks.lock().unwrap() = vec![
        TrackMatchRow {
            track_id: "t0".into(),
            release_id: "rel".into(),
            name: "t0".into(),
            url: Some("https://a.bandcamp.com/track/t0".into()),
            release_url: "https://a.bandcamp.com/album/x".into(),
        },
        TrackMatchRow {
            track_id: "t1".into(),
            release_id: "rel".into(),
            name: "t1".into(),
            url: None,
            release_url: "https://a.bandcamp.com/album/x".into(),
        },
    ];
    let account = service.list_accounts().unwrap().remove(0);
    service
        .upsert_items(
            &account.id,
            &[item("track", "https://a.bandcamp.com/track/t0", "t0")],
        )
        .unwrap();

    let ownership = service.compute_ownership().unwrap();
    assert!(ownership.fully_owned_release_ids.is_empty());
    assert_eq!(ownership.partially_owned_release_ids, ["rel"]);
    assert_eq!(ownership.owned_track_ids, ["t0"]);
}

#[test]
fn fake_backed_service_marks_library_gap_from_fake_rows() {
    let (service, fake) = service();
    let account = service
        .link_account(
            "https://a.bandcamp.com/fan",
            "bandcamp",
            None,
            None,
            None,
            None,
        )
        .unwrap();
    service
        .upsert_items(
            &account.id,
            &[
                item("album", "https://a.bandcamp.com/album/x", "X"),
                item("album", "https://a.bandcamp.com/album/y", "Y"),
            ],
        )
        .unwrap();
    *fake.library.lock().unwrap() = vec![LibraryTrackRow {
        artist: Some(" ARTIST ".into()),
        album: Some("x".into()),
        title: None,
    }];

    let gaps = service.library_gap().unwrap();
    let present: Vec<_> = gaps
        .iter()
        .filter(|g| g.in_library)
        .map(|g| g.item.url.as_str())
        .collect();
    assert_eq!(present, ["https://a.bandcamp.com/album/x"]);
    assert_eq!(gaps.len(), 2);
}

#[test]
fn fake_backed_service_refresh_gate_round_trips_through_ports() {
    let (service, _) = service();
    let account = service
        .link_account(
            "https://a.bandcamp.com/fan",
            "bandcamp",
            None,
            None,
            None,
            None,
        )
        .unwrap();
    assert!(!service.last_walk_complete(&account.id).unwrap());
    service
        .mark_checked(&account.id, FollowHealth::Ok, None, Some(10), Some(true))
        .unwrap();
    assert!(service.last_walk_complete(&account.id).unwrap());
    let gate = service.get_check_gate(&account.id).unwrap();
    assert_eq!(gate.health, "ok");
    assert_eq!(gate.last_error, None);
    service
        .mark_checked(&account.id, FollowHealth::Error, Some("boom"), None, None)
        .unwrap();
    assert!(service.last_walk_complete(&account.id).unwrap());
    assert_eq!(service.get_check_gate(&account.id).unwrap().health, "error");
}
