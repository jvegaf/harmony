use std::sync::Arc;

use harmony_domain::{Tag, TagCategory};
use harmony_ports::TagRepository;

use crate::error::Result;

/// Construction bridge: legacy callers hold the app's shared connection, while new
/// callers (and tests) pass the port. The service only ever stores the port.
pub trait IntoTagsRepository {
    fn into_tags_repository(self) -> Arc<dyn TagRepository>;
}

impl IntoTagsRepository for Arc<dyn TagRepository> {
    fn into_tags_repository(self) -> Arc<dyn TagRepository> {
        self
    }
}

pub struct TagService {
    repo: Arc<dyn TagRepository>,
}

impl TagService {
    pub fn new<P: IntoTagsRepository>(repo: P) -> Self {
        Self {
            repo: repo.into_tags_repository(),
        }
    }

    pub fn get_categories(&self) -> Result<Vec<TagCategory>> {
        Ok(self.repo.get_categories()?)
    }

    pub fn create_category(&self, name: String, color: Option<String>) -> Result<TagCategory> {
        Ok(self.repo.create_category(&name, color.as_deref())?)
    }

    pub fn update_category(
        &self,
        id: &str,
        name: Option<String>,
        color: Option<String>,
    ) -> Result<TagCategory> {
        Ok(self
            .repo
            .update_category(id, name.as_deref(), color.as_deref())?)
    }

    pub fn delete_category(&self, id: &str) -> Result<()> {
        Ok(self.repo.delete_category(id)?)
    }

    pub fn create_tag(
        &self,
        category_id: String,
        name: String,
        color: Option<String>,
    ) -> Result<Tag> {
        Ok(self
            .repo
            .create_tag(&category_id, &name, color.as_deref())?)
    }

    pub fn update_tag(&self, id: &str, name: Option<String>, color: Option<String>) -> Result<Tag> {
        Ok(self
            .repo
            .update_tag(id, name.as_deref(), color.as_deref())?)
    }

    pub fn move_tag(&self, tag_id: &str, target_category_id: &str) -> Result<Tag> {
        Ok(self.repo.move_tag(tag_id, target_category_id)?)
    }

    pub fn delete_tag(&self, id: &str) -> Result<()> {
        Ok(self.repo.delete_tag(id)?)
    }

    pub fn assign_tags(&self, track_ids: Vec<String>, tag_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.assign_tags(&track_ids, &tag_ids)?)
    }

    pub fn remove_tags(&self, track_ids: Vec<String>, tag_ids: Vec<String>) -> Result<()> {
        Ok(self.repo.remove_tags(&track_ids, &tag_ids)?)
    }

    #[allow(dead_code)]
    pub fn get_tracks_by_tag(&self, tag_id: &str) -> Result<Vec<String>> {
        Ok(self.repo.get_tracks_by_tag(tag_id)?)
    }
}

#[cfg(test)]
mod fake_tests {
    use super::*;
    use harmony_ports::{PortError, Result};
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeTags {
        categories: Mutex<Vec<TagCategory>>,
        assignments: Mutex<Vec<(String, String)>>,
    }

    impl TagRepository for FakeTags {
        fn get_categories(&self) -> Result<Vec<TagCategory>> {
            let mut categories = self.categories.lock().unwrap().clone();
            categories.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then(a.name.cmp(&b.name)));
            for category in &mut categories {
                category
                    .tags
                    .sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then(a.name.cmp(&b.name)));
            }
            Ok(categories)
        }

        fn create_category(&self, name: &str, color: Option<&str>) -> Result<TagCategory> {
            let mut categories = self.categories.lock().unwrap();
            if categories.len() >= 4 {
                return Err(PortError::InvalidOperation(
                    "Maximum of 4 tag categories allowed".to_string(),
                ));
            }
            let sort_order = categories.iter().map(|c| c.sort_order).max().unwrap_or(-1) + 1;
            let category = TagCategory {
                id: format!("cat-{}", categories.len() + 1),
                name: name.to_string(),
                color: color
                    .map(str::to_string)
                    .or_else(|| Some("#6366f1".to_string())),
                sort_order,
                tags: Vec::new(),
            };
            categories.push(category.clone());
            Ok(category)
        }

        fn update_category(
            &self,
            id: &str,
            name: Option<&str>,
            color: Option<&str>,
        ) -> Result<TagCategory> {
            let mut categories = self.categories.lock().unwrap();
            let category = categories
                .iter_mut()
                .find(|c| c.id == id)
                .ok_or_else(|| PortError::InvalidOperation("missing category".to_string()))?;
            if let Some(name) = name {
                category.name = name.to_string();
            }
            if let Some(color) = color {
                category.color = Some(color.to_string());
            }
            Ok(category.clone())
        }

        fn delete_category(&self, id: &str) -> Result<()> {
            self.categories.lock().unwrap().retain(|c| c.id != id);
            Ok(())
        }

        fn create_tag(&self, category_id: &str, name: &str, color: Option<&str>) -> Result<Tag> {
            let mut categories = self.categories.lock().unwrap();
            let category = categories
                .iter_mut()
                .find(|c| c.id == category_id)
                .ok_or_else(|| PortError::InvalidOperation("missing category".to_string()))?;
            let sort_order = category
                .tags
                .iter()
                .map(|t| t.sort_order)
                .max()
                .unwrap_or(-1)
                + 1;
            let tag = Tag {
                id: format!("tag-{}-{name}", category.id),
                category_id: category_id.to_string(),
                name: name.to_string(),
                color: color.map(str::to_string),
                sort_order,
            };
            category.tags.push(tag.clone());
            Ok(tag)
        }

        fn update_tag(&self, id: &str, name: Option<&str>, color: Option<&str>) -> Result<Tag> {
            let mut categories = self.categories.lock().unwrap();
            for category in categories.iter_mut() {
                if let Some(tag) = category.tags.iter_mut().find(|t| t.id == id) {
                    if let Some(name) = name {
                        tag.name = name.to_string();
                    }
                    if let Some(color) = color {
                        tag.color = Some(color.to_string());
                    }
                    return Ok(tag.clone());
                }
            }
            Err(PortError::InvalidOperation("missing tag".to_string()))
        }

        fn move_tag(&self, tag_id: &str, target_category_id: &str) -> Result<Tag> {
            let mut categories = self.categories.lock().unwrap();
            let source = categories
                .iter()
                .find(|c| c.tags.iter().any(|t| t.id == tag_id))
                .ok_or_else(|| PortError::InvalidOperation("missing tag".to_string()))?;
            if source.id == target_category_id {
                return Ok(source.tags.iter().find(|t| t.id == tag_id).unwrap().clone());
            }
            let name = source
                .tags
                .iter()
                .find(|t| t.id == tag_id)
                .unwrap()
                .name
                .clone();
            let target = categories
                .iter()
                .find(|c| c.id == target_category_id)
                .ok_or_else(|| PortError::InvalidOperation("missing category".to_string()))?;
            if target.tags.iter().any(|t| t.name == name) {
                return Err(PortError::InvalidOperation(
                    "A tag with this name already exists in the target category".to_string(),
                ));
            }
            let sort_order = target.tags.iter().map(|t| t.sort_order).max().unwrap_or(-1) + 1;
            let mut tag = source.tags.iter().find(|t| t.id == tag_id).unwrap().clone();
            tag.category_id = target_category_id.to_string();
            tag.sort_order = sort_order;
            for category in categories.iter_mut() {
                category.tags.retain(|t| t.id != tag_id);
            }
            categories
                .iter_mut()
                .find(|c| c.id == target_category_id)
                .unwrap()
                .tags
                .push(tag.clone());
            Ok(tag)
        }

        fn delete_tag(&self, id: &str) -> Result<()> {
            for category in self.categories.lock().unwrap().iter_mut() {
                category.tags.retain(|t| t.id != id);
            }
            Ok(())
        }

        fn assign_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()> {
            let mut assignments = self.assignments.lock().unwrap();
            for track_id in track_ids {
                for tag_id in tag_ids {
                    let pair = (track_id.clone(), tag_id.clone());
                    if !assignments.contains(&pair) {
                        assignments.push(pair);
                    }
                }
            }
            Ok(())
        }

        fn remove_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()> {
            self.assignments
                .lock()
                .unwrap()
                .retain(|(track, tag)| !(track_ids.contains(track) && tag_ids.contains(tag)));
            Ok(())
        }

        fn get_tracks_by_tag(&self, tag_id: &str) -> Result<Vec<String>> {
            Ok(self
                .assignments
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, tag)| tag == tag_id)
                .map(|(track, _)| track.clone())
                .collect())
        }
    }

    fn service() -> (TagService, Arc<FakeTags>) {
        let fake = Arc::new(FakeTags::default());
        let service = TagService::new(fake.clone() as Arc<dyn TagRepository>);
        (service, fake)
    }

    #[test]
    fn fake_backed_service_groups_tags_by_category() {
        let (service, _) = service();
        let alpha = service.create_category("Alpha".into(), None).unwrap();
        let beta = service
            .create_category("Beta".into(), Some("#000000".into()))
            .unwrap();
        service
            .create_tag(alpha.id.clone(), "z".into(), None)
            .unwrap();
        service
            .create_tag(alpha.id.clone(), "a".into(), None)
            .unwrap();
        service
            .create_tag(beta.id.clone(), "only".into(), None)
            .unwrap();

        let categories = service.get_categories().unwrap();
        assert_eq!(
            categories
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Alpha", "Beta"]
        );
        assert_eq!(
            categories[0]
                .tags
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>(),
            ["z", "a"]
        );
        assert_eq!(
            categories[1]
                .tags
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>(),
            ["only"]
        );
        assert_eq!(categories[0].color.as_deref(), Some("#6366f1"));
        assert_eq!(categories[1].color.as_deref(), Some("#000000"));
    }

    #[test]
    fn fake_backed_service_rejects_fifth_category_without_mutating_state() {
        let (service, fake) = service();
        for name in ["a", "b", "c", "d"] {
            service.create_category(name.into(), None).unwrap();
        }
        let error = service.create_category("e".into(), None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Invalid operation: Maximum of 4 tag categories allowed"
        );
        assert_eq!(fake.categories.lock().unwrap().len(), 4);
        assert!(service
            .get_categories()
            .unwrap()
            .iter()
            .all(|c| c.name != "e"));
    }

    #[test]
    fn fake_backed_service_preserves_tags_when_move_collides() {
        let (service, _) = service();
        let first = service.create_category("first".into(), None).unwrap();
        let second = service.create_category("second".into(), None).unwrap();
        let tag = service
            .create_tag(first.id.clone(), "dupe".into(), None)
            .unwrap();
        service
            .create_tag(second.id.clone(), "dupe".into(), None)
            .unwrap();

        let error = service.move_tag(&tag.id, &second.id).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Invalid operation: A tag with this name already exists in the target category"
        );
        let categories = service.get_categories().unwrap();
        assert_eq!(categories[0].tags.len(), 1);
        assert_eq!(categories[0].tags[0].id, tag.id);
        assert_eq!(categories[1].tags.len(), 1);
    }

    #[test]
    fn fake_backed_service_tracks_assignments_and_removals() {
        let (service, _) = service();
        service
            .assign_tags(vec!["t1".into(), "t2".into()], vec!["tag-1".into()])
            .unwrap();
        assert_eq!(service.get_tracks_by_tag("tag-1").unwrap(), ["t1", "t2"]);
        service
            .remove_tags(vec!["t1".into()], vec!["tag-1".into()])
            .unwrap();
        assert_eq!(service.get_tracks_by_tag("tag-1").unwrap(), ["t2"]);
    }
}
