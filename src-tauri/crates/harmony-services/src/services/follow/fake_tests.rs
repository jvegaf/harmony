//! Fake-backed tests: the follow service is exercised through its public methods with
//! no SQLite connection or database schema involved.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use harmony_domain::{FollowHealth, FollowedSource, FollowedSourceCreate};
use harmony_ports::{
    FollowRepository, PortError, ReleaseDayItem, Result, SourceToCheck, WatchGateState,
};

use super::{FollowPorts, FollowService};

#[derive(Default)]
struct FakeFollows {
    sources: Mutex<Vec<FollowedSource>>,
    gates: Mutex<HashMap<String, WatchGateState>>,
    seen: Mutex<HashMap<String, HashMap<String, String>>>,
    baselines: Mutex<HashSet<String>>,
    due: Mutex<Vec<ReleaseDayItem>>,
}

impl FakeFollows {
    fn gate(&self, id: &str) -> WatchGateState {
        self.gates
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_insert(WatchGateState {
                last_checked_at: None,
                health: "unknown".to_string(),
                last_error: None,
                consecutive_failures: 0,
            })
            .clone()
    }
}

impl FollowRepository for FakeFollows {
    fn create_follow(&self, create: &FollowedSourceCreate) -> Result<FollowedSource> {
        let mut sources = self.sources.lock().unwrap();
        let source = FollowedSource {
            id: format!("src-{}", sources.len() + 1),
            url: create.url.clone(),
            source_type: create
                .source_type
                .clone()
                .unwrap_or_else(|| "bandcamp".into()),
            follow_type: create
                .follow_type
                .clone()
                .unwrap_or_else(|| "artist".into()),
            name: create.name.clone(),
            artwork_url: create.artwork_url.clone(),
            artwork_path: None,
            enabled: true,
            date_added: "2020-01-01".into(),
            date_modified: "2020-01-01".into(),
            last_checked_at: None,
            health: "unknown".into(),
            last_error: None,
            new_count: 0,
            last_release_at: None,
        };
        sources.push(source.clone());
        self.gate(&source.id);
        Ok(source)
    }

    fn get_follow(&self, id: &str) -> Result<FollowedSource> {
        self.sources
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or_else(|| PortError::Discovery(format!("Followed source not found: {id}")))
    }

    fn list_follows(&self) -> Result<Vec<FollowedSource>> {
        Ok(self.sources.lock().unwrap().clone())
    }

    fn unfollow(&self, id: &str) -> Result<()> {
        self.sources.lock().unwrap().retain(|s| s.id != id);
        Ok(())
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<FollowedSource> {
        let mut sources = self.sources.lock().unwrap();
        let source = sources.iter_mut().find(|s| s.id == id).unwrap();
        source.enabled = enabled;
        Ok(source.clone())
    }

    fn set_follow_type(&self, id: &str, follow_type: &str) -> Result<FollowedSource> {
        let mut sources = self.sources.lock().unwrap();
        let source = sources.iter_mut().find(|s| s.id == id).unwrap();
        source.follow_type = follow_type.to_string();
        Ok(source.clone())
    }

    fn set_artwork(&self, id: &str, artwork_url: Option<&str>) -> Result<FollowedSource> {
        let mut sources = self.sources.lock().unwrap();
        let source = sources.iter_mut().find(|s| s.id == id).unwrap();
        source.artwork_url = artwork_url.map(str::to_string);
        Ok(source.clone())
    }

    fn set_name(&self, id: &str, name: &str) -> Result<FollowedSource> {
        let mut sources = self.sources.lock().unwrap();
        let source = sources.iter_mut().find(|s| s.id == id).unwrap();
        source.name = Some(name.to_string());
        Ok(source.clone())
    }

    fn record_baseline(&self, source_id: &str, urls: &[String]) -> Result<()> {
        self.baselines.lock().unwrap().insert(source_id.to_string());
        let mut seen = self.seen.lock().unwrap();
        let entry = seen.entry(source_id.to_string()).or_default();
        for url in urls {
            entry.insert(url.clone(), "baseline".to_string());
        }
        let mut gates = self.gates.lock().unwrap();
        let gate = gates
            .entry(source_id.to_string())
            .or_insert(WatchGateState {
                last_checked_at: None,
                health: "unknown".into(),
                last_error: None,
                consecutive_failures: 0,
            });
        gate.health = "ok".into();
        gate.last_checked_at = Some("2020-01-01".into());
        Ok(())
    }

    fn mark_checked(
        &self,
        source_id: &str,
        health: &FollowHealth,
        error: Option<&str>,
    ) -> Result<()> {
        let mut gates = self.gates.lock().unwrap();
        let gate = gates
            .entry(source_id.to_string())
            .or_insert(WatchGateState {
                last_checked_at: None,
                health: "unknown".into(),
                last_error: None,
                consecutive_failures: 0,
            });
        gate.last_checked_at = Some("2020-01-01".into());
        gate.health = health.to_string();
        gate.last_error = error.map(str::to_string);
        if !matches!(health, FollowHealth::Ok) {
            gate.consecutive_failures += 1;
        }
        Ok(())
    }

    fn get_check_gate(&self, source_id: &str) -> Result<WatchGateState> {
        Ok(self.gate(source_id))
    }

    fn get_seen_urls(&self, source_id: &str) -> Result<HashMap<String, String>> {
        Ok(self
            .seen
            .lock()
            .unwrap()
            .get(source_id)
            .cloned()
            .unwrap_or_default())
    }

    fn record_seen(
        &self,
        source_id: &str,
        url: &str,
        status: &str,
        _release_id: Option<&str>,
    ) -> Result<()> {
        self.seen
            .lock()
            .unwrap()
            .entry(source_id.to_string())
            .or_default()
            .insert(url.to_string(), status.to_string());
        Ok(())
    }

    fn add_provenance(&self, _release_id: &str, _source_id: &str) -> Result<()> {
        Ok(())
    }

    fn mark_surfaced(&self, _release_id: &str) -> Result<()> {
        Ok(())
    }

    fn set_new_flag(&self, _release_id: &str, _is_new: bool) -> Result<()> {
        Ok(())
    }

    fn release_id_for_url(&self, _url: &str) -> Result<Option<String>> {
        Ok(None)
    }

    fn enabled_sources(&self) -> Result<Vec<SourceToCheck>> {
        let baselines = self.baselines.lock().unwrap();
        Ok(self
            .sources
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.enabled)
            .map(|s| SourceToCheck {
                id: s.id.clone(),
                url: s.url.clone(),
                source_type: s.source_type.clone(),
                name: s.name.clone(),
                baseline_established: baselines.contains(&s.id),
            })
            .collect())
    }

    fn source_to_check(&self, id: &str) -> Result<SourceToCheck> {
        let source = self.get_follow(id)?;
        Ok(SourceToCheck {
            id: source.id,
            url: source.url,
            source_type: source.source_type,
            name: source.name,
            baseline_established: self.baselines.lock().unwrap().contains(id),
        })
    }

    fn releases_due_today(&self, _today: &str) -> Result<Vec<ReleaseDayItem>> {
        Ok(self.due.lock().unwrap().clone())
    }

    fn mark_release_day_notified(&self, release_id: &str) -> Result<()> {
        self.due
            .lock()
            .unwrap()
            .retain(|i| i.release_id != release_id);
        Ok(())
    }
}

fn service() -> (FollowService, Arc<FakeFollows>) {
    let fake = Arc::new(FakeFollows::default());
    let service = FollowService::with_ports(
        FollowPorts {
            repo: fake.clone() as Arc<dyn FollowRepository>,
            legacy: None,
        },
        PathBuf::new(),
    );
    (service, fake)
}

fn create(service: &FollowService, url: &str) -> FollowedSource {
    service
        .create_follow(FollowedSourceCreate {
            url: url.to_string(),
            source_type: None,
            follow_type: None,
            name: None,
            artwork_url: None,
        })
        .unwrap()
}

#[test]
fn fake_backed_service_lists_and_updates_follows_in_order() {
    let (service, _) = service();
    let first = create(&service, "https://a.bandcamp.com");
    let second = create(&service, "https://b.bandcamp.com");
    assert_eq!(
        service
            .list_follows()
            .unwrap()
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        [first.id.as_str(), second.id.as_str()]
    );

    service.set_enabled(&first.id, false).unwrap();
    service.set_name(&second.id, "B").unwrap();
    assert!(!service.get_follow(&first.id).unwrap().enabled);
    assert_eq!(
        service.get_follow(&second.id).unwrap().name.as_deref(),
        Some("B")
    );
    assert_eq!(service.enabled_sources().unwrap().len(), 1);
}

#[test]
fn fake_backed_service_records_baseline_and_seen_urls() {
    let (service, _) = service();
    let source = create(&service, "https://a.bandcamp.com");
    let urls = vec!["https://a.bandcamp.com/album/x".to_string()];
    service.record_baseline(&source.id, &urls).unwrap();
    service
        .record_seen(
            &source.id,
            "https://a.bandcamp.com/album/y",
            "surfaced",
            Some("rel"),
        )
        .unwrap();

    let seen = service.get_seen_urls(&source.id).unwrap();
    assert_eq!(seen.get(&urls[0]).map(String::as_str), Some("baseline"));
    assert_eq!(
        seen.get("https://a.bandcamp.com/album/y")
            .map(String::as_str),
        Some("surfaced")
    );
    assert!(
        service
            .source_to_check(&source.id)
            .unwrap()
            .baseline_established
    );
    assert_eq!(service.get_check_gate(&source.id).unwrap().health, "ok");

    service
        .mark_checked(&source.id, FollowHealth::RateLimited, Some("429"))
        .unwrap();
    let gate = service.get_check_gate(&source.id).unwrap();
    assert_eq!(gate.health, "rate_limited");
    assert_eq!(gate.consecutive_failures, 1);
    assert_eq!(gate.last_error.as_deref(), Some("429"));
}

#[test]
fn fake_backed_service_reports_missing_source_without_mutating_state() {
    let (service, fake) = service();
    let source = create(&service, "https://a.bandcamp.com");
    let error = service.get_follow("missing").unwrap_err();
    assert_eq!(
        error.to_string(),
        "Discovery error: Followed source not found: missing"
    );
    assert_eq!(fake.sources.lock().unwrap().len(), 1);
    assert_eq!(service.get_follow(&source.id).unwrap().id, source.id);
}

#[test]
fn fake_backed_service_notifies_a_release_day_only_once() {
    let (service, fake) = service();
    fake.due.lock().unwrap().push(ReleaseDayItem {
        release_id: "rel".into(),
        artist: Some("Artist".into()),
        title: Some("Title".into()),
        source_name: Some("Source".into()),
    });
    assert_eq!(service.releases_due_today("2020-01-01").unwrap().len(), 1);
    service.mark_release_day_notified("rel").unwrap();
    assert!(service.releases_due_today("2020-01-01").unwrap().is_empty());
}
