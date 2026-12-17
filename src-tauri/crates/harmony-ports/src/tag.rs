//! Storage contract used by the tag service.
//!
//! Categories, tags and their track assignments cross this boundary as domain values.
//! The adapter owns every SQL statement, including the category limit, default color,
//! sort-order calculation and move collision check, so the service only sees values
//! and the port error.

use harmony_domain::{Tag, TagCategory};

use crate::error::Result;

/// Read/write access to persisted tag categories and tags. Object-safe so the service
/// can hold an `Arc<dyn TagRepository>` and stay independent of any database crate.
pub trait TagRepository: Send + Sync {
    /// Categories in `sort_order, name` order, each with its tags in the same order.
    fn get_categories(&self) -> Result<Vec<TagCategory>>;
    fn create_category(&self, name: &str, color: Option<&str>) -> Result<TagCategory>;
    fn update_category(
        &self,
        id: &str,
        name: Option<&str>,
        color: Option<&str>,
    ) -> Result<TagCategory>;
    fn delete_category(&self, id: &str) -> Result<()>;

    fn create_tag(&self, category_id: &str, name: &str, color: Option<&str>) -> Result<Tag>;
    fn update_tag(&self, id: &str, name: Option<&str>, color: Option<&str>) -> Result<Tag>;
    /// Move a tag, rejecting a name collision in the target category.
    fn move_tag(&self, tag_id: &str, target_category_id: &str) -> Result<Tag>;
    fn delete_tag(&self, id: &str) -> Result<()>;

    fn assign_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()>;
    fn remove_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()>;
    fn get_tracks_by_tag(&self, tag_id: &str) -> Result<Vec<String>>;
}
