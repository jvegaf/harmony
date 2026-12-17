//! Checkpoint service for resumable exports
//!
//! This module provides functionality to save and restore export checkpoints,
//! enabling users to resume failed or interrupted exports.

#![allow(dead_code)]

use std::sync::Arc;

use chrono::Utc;
use harmony_domain::{CheckpointState, ExportCheckpoint};
use harmony_ports::{CheckpointRow, ExportRepository};
use uuid::Uuid;

use crate::error::Result;
use crate::services::export::IntoExportRepository;

/// Service for managing export checkpoints
pub struct CheckpointService {
    repo: Arc<dyn ExportRepository>,
}

impl CheckpointService {
    /// Create a new checkpoint service. Legacy callers pass a connection; new callers
    /// pass the repository port directly.
    pub fn new<P: IntoExportRepository>(repo: P) -> Self {
        Self {
            repo: repo.into_export_repository(),
        }
    }

    /// Create a new checkpoint for an export operation
    pub fn create_checkpoint(
        &self,
        device_id: &str,
        device_name: &str,
        playlist_ids: &[String],
    ) -> Result<ExportCheckpoint> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let checkpoint = ExportCheckpoint {
            id: id.clone(),
            device_id: device_id.to_string(),
            device_name: device_name.to_string(),
            started_at: now.clone(),
            state: CheckpointState::Copying {
                current_track_id: None,
                bytes_copied: 0,
            },
            playlist_ids: playlist_ids.to_vec(),
            tracks_completed: Vec::new(),
            tracks_failed: Vec::new(),
            last_updated_at: now,
        };

        self.save_checkpoint(&checkpoint)?;
        Ok(checkpoint)
    }

    fn to_row(checkpoint: &ExportCheckpoint) -> Result<CheckpointRow> {
        let state_json = serde_json::to_string(&checkpoint.state)
            .map_err(|e| crate::error::HarmonyError::Export(format!("Failed to serialize state: {e}")))?;
        let playlist_ids_json = serde_json::to_string(&checkpoint.playlist_ids).map_err(|e| {
            crate::error::HarmonyError::Export(format!("Failed to serialize playlist_ids: {e}"))
        })?;
        let tracks_completed_json =
            serde_json::to_string(&checkpoint.tracks_completed).map_err(|e| {
                crate::error::HarmonyError::Export(format!(
                    "Failed to serialize tracks_completed: {e}"
                ))
            })?;
        let tracks_failed_json = serde_json::to_string(&checkpoint.tracks_failed).map_err(|e| {
            crate::error::HarmonyError::Export(format!("Failed to serialize tracks_failed: {e}"))
        })?;

        Ok(CheckpointRow {
            id: checkpoint.id.clone(),
            device_id: checkpoint.device_id.clone(),
            device_name: checkpoint.device_name.clone(),
            started_at: checkpoint.started_at.clone(),
            state_json,
            playlist_ids_json,
            tracks_completed_json,
            tracks_failed_json,
            last_updated_at: checkpoint.last_updated_at.clone(),
        })
    }

    fn from_row(row: CheckpointRow) -> Result<ExportCheckpoint> {
        let state: CheckpointState = serde_json::from_str(&row.state_json).map_err(|e| {
            crate::error::HarmonyError::Export(format!("Failed to parse state: {e}"))
        })?;
        let playlist_ids: Vec<String> = serde_json::from_str(&row.playlist_ids_json).map_err(|e| {
            crate::error::HarmonyError::Export(format!("Failed to parse playlist_ids: {e}"))
        })?;
        let tracks_completed: Vec<String> =
            serde_json::from_str(&row.tracks_completed_json).map_err(|e| {
                crate::error::HarmonyError::Export(format!(
                    "Failed to parse tracks_completed: {e}"
                ))
            })?;
        let tracks_failed: Vec<(String, String)> =
            serde_json::from_str(&row.tracks_failed_json).map_err(|e| {
                crate::error::HarmonyError::Export(format!("Failed to parse tracks_failed: {e}"))
            })?;

        Ok(ExportCheckpoint {
            id: row.id,
            device_id: row.device_id,
            device_name: row.device_name,
            started_at: row.started_at,
            state,
            playlist_ids,
            tracks_completed,
            tracks_failed,
            last_updated_at: row.last_updated_at,
        })
    }

    /// Save a checkpoint to the database
    pub fn save_checkpoint(&self, checkpoint: &ExportCheckpoint) -> Result<()> {
        let row = Self::to_row(checkpoint)?;
        Ok(self.repo.save_checkpoint(&row)?)
    }

    /// Get a pending checkpoint for a device
    pub fn get_pending_checkpoint(&self, device_id: &str) -> Result<Option<ExportCheckpoint>> {
        match self.repo.checkpoint_by_device(device_id)? {
            Some(row) => Ok(Some(Self::from_row(row)?)),
            None => Ok(None),
        }
    }

    /// Mark a checkpoint as completed (delete it)
    pub fn complete_checkpoint(&self, checkpoint_id: &str) -> Result<()> {
        Ok(self.repo.delete_checkpoint(checkpoint_id)?)
    }

    /// Mark a track as completed in a checkpoint
    pub fn mark_track_completed(&self, checkpoint_id: &str, track_id: &str) -> Result<()> {
        let mut checkpoint = self
            .get_checkpoint_by_id(checkpoint_id)?
            .ok_or_else(|| crate::error::HarmonyError::Export("Checkpoint not found".to_string()))?;

        if !checkpoint.tracks_completed.contains(&track_id.to_string()) {
            checkpoint.tracks_completed.push(track_id.to_string());
        }
        checkpoint.last_updated_at = Utc::now().to_rfc3339();

        self.save_checkpoint(&checkpoint)
    }

    /// Mark a track as failed in a checkpoint
    pub fn mark_track_failed(
        &self,
        checkpoint_id: &str,
        track_id: &str,
        error: &str,
    ) -> Result<()> {
        let mut checkpoint = self
            .get_checkpoint_by_id(checkpoint_id)?
            .ok_or_else(|| crate::error::HarmonyError::Export("Checkpoint not found".to_string()))?;

        checkpoint
            .tracks_failed
            .push((track_id.to_string(), error.to_string()));
        checkpoint.last_updated_at = Utc::now().to_rfc3339();

        self.save_checkpoint(&checkpoint)
    }

    /// Update the checkpoint state
    pub fn update_state(&self, checkpoint_id: &str, state: CheckpointState) -> Result<()> {
        let mut checkpoint = self
            .get_checkpoint_by_id(checkpoint_id)?
            .ok_or_else(|| crate::error::HarmonyError::Export("Checkpoint not found".to_string()))?;

        checkpoint.state = state;
        checkpoint.last_updated_at = Utc::now().to_rfc3339();

        self.save_checkpoint(&checkpoint)
    }

    /// Delete a checkpoint
    pub fn delete_checkpoint(&self, checkpoint_id: &str) -> Result<()> {
        self.complete_checkpoint(checkpoint_id)
    }

    /// Get a checkpoint by ID
    fn get_checkpoint_by_id(&self, checkpoint_id: &str) -> Result<Option<ExportCheckpoint>> {
        match self.repo.checkpoint_by_id(checkpoint_id)? {
            Some(row) => Ok(Some(Self::from_row(row)?)),
            None => Ok(None),
        }
    }
}
