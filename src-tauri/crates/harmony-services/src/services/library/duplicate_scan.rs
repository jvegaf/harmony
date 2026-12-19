//! Collection-wide duplicate detection: read-only, deterministic, and driven by
//! caller-supplied criteria (S2, S6, S7, S13).

use super::*;
use crate::models::{DuplicateGroup, DuplicateScanParams, DuplicateScanResult, DuplicateTrackRef};
use crate::services::tagger::{levenshtein_similarity, normalize_string};

/// Fold Latin diacritics to their base letter before the tagger's normalizer
/// case-folds and turns punctuation into word separators. Ligatures expand to two
/// letters; scripts outside the Latin repertoire keep their characters and are
/// still compared case-insensitively. No new dependency is needed for this table.
fn fold_latin_accents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'À'..='Å' | 'à'..='å' | '\u{0100}'..='\u{0105}' => out.push('a'),
            'Æ' | 'æ' => out.push_str("ae"),
            'Ç' | 'ç' | '\u{0106}'..='\u{010D}' => out.push('c'),
            '\u{010E}'..='\u{0111}' => out.push('d'),
            'È'..='Ë' | 'è'..='ë' | '\u{0112}'..='\u{011B}' => out.push('e'),
            '\u{011C}'..='\u{0122}' => out.push('g'),
            '\u{0124}'..='\u{0127}' => out.push('h'),
            'Ì'..='Ï' | 'ì'..='ï' | '\u{0128}'..='\u{0131}' => out.push('i'),
            '\u{0139}'..='\u{0142}' => out.push('l'),
            'Ñ' | 'ñ' | '\u{0143}'..='\u{0149}' => out.push('n'),
            'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' | '\u{014C}'..='\u{0151}' => out.push('o'),
            'Œ' | 'œ' => out.push_str("oe"),
            '\u{0154}'..='\u{0159}' => out.push('r'),
            'ß' => out.push_str("ss"),
            '\u{015A}'..='\u{0161}' => out.push('s'),
            '\u{0162}'..='\u{0167}' => out.push('t'),
            'Ù'..='Ü' | 'ù'..='ü' | '\u{0168}'..='\u{0173}' => out.push('u'),
            '\u{0174}'..='\u{0175}' => out.push('w'),
            'Ý' | 'ý' | 'ÿ' | '\u{0176}'..='\u{0178}' => out.push('y'),
            '\u{0179}'..='\u{017E}' => out.push('z'),
            _ => out.push(c),
        }
    }
    out
}

/// Case-folded, accent-free, punctuation-free, whitespace-collapsed text.
///
/// Punctuation is dropped *before* the tagger's normalizer runs: that normalizer
/// turns punctuation into word separators, which would make `Don't` vs `Dont`
/// and `AC/DC` vs `ACDC` differ. It then case-folds and collapses whitespace.
fn normalized(s: Option<&str>) -> String {
    let folded = fold_latin_accents(s.unwrap_or(""));
    let cleaned: String = folded
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    normalize_string(&cleaned)
}

/// Necessary length condition for similarity >= `percent / 100`.
///
/// With `d = levenshtein(a, b)` and `max`/`min` the character lengths, the score
/// is `1 - d/max`. Reaching `t = percent/100` needs `d <= (1-t)*max`, while every
/// edit changes the length by at most one, so `d >= max-min`. Combining both gives
/// `min >= t*max`, i.e. `max * percent <= min * 100` in exact integer arithmetic.
fn length_compatible(min_len: usize, max_len: usize, percent: i64) -> bool {
    (max_len as u128) * (percent as u128) <= (min_len as u128) * 100
}

/// Duration is a hard filter (S7), never a score contribution.
fn duration_within(a_ms: i64, b_ms: i64, tolerance_secs: i64) -> bool {
    (a_ms as i128 - b_ms as i128).abs() <= (tolerance_secs as i128) * 1000
}

fn find_root(parent: &mut [usize], mut node: usize) -> usize {
    while parent[node] != node {
        parent[node] = parent[parent[node]];
        node = parent[node];
    }
    node
}

struct Candidate {
    track_id: String,
    file_path: String,
    title: Option<String>,
    artist: Option<String>,
    duration_ms: i64,
    relative_path: Option<String>,
    artwork_path: Option<String>,
    bitrate: Option<i32>,
    norm_title: String,
    title_len: usize,
    norm_artist: String,
    artist_len: usize,
}

impl LibraryService {
    /// Find groups of duplicate tracks across the whole collection.
    ///
    /// Read-only: the only service call is the existing bulk `get_tracks(None)`;
    /// nothing is written to the library, the files or the settings (S13). Both
    /// title and artist must individually reach the threshold; duration, when
    /// enabled, is an additional hard filter.
    ///
    /// Complexity: `O(n log n)` to sort by artist length, then `O(n + C)` window
    /// steps where `C` counts pairs satisfying the length bound above. Each such
    /// pair costs `O(L^2)` in the two Levenshtein comparisons (`L` = field length).
    /// The worst case is still `O(n^2 * L^2)` (all fields the same length), but a
    /// collection with varied title/artist lengths compares only `C << n^2`
    /// pairs. Memory is `O(n)`.
    pub fn find_duplicates(&self, params: DuplicateScanParams) -> Result<DuplicateScanResult> {
        // Settings validation already bounds this to 50..=100; clamp defensively
        // so a direct caller cannot turn the length bound into a division by zero.
        let percent = params.similarity_threshold.clamp(1, 100);
        let threshold = percent as f64 / 100.0;

        let mut candidates = Vec::new();
        for track in self.get_tracks(None)? {
            let norm_title = normalized(track.title.as_deref());
            let norm_artist = normalized(track.artist.as_deref());
            // Either field missing means there is no text evidence to compare:
            // two untagged files must not become duplicates just for both being empty.
            if norm_title.is_empty() || norm_artist.is_empty() {
                continue;
            }
            candidates.push(Candidate {
                title_len: norm_title.chars().count(),
                norm_title,
                artist_len: norm_artist.chars().count(),
                norm_artist,
                track_id: track.id,
                file_path: track.file_path,
                title: track.title,
                artist: track.artist,
                duration_ms: track.duration_ms,
                relative_path: track.relative_path,
                artwork_path: track.artwork_path,
                bitrate: track.bitrate,
            });
        }
        // Id order is the canonical order for members, roots and groups.
        candidates.sort_by(|a, b| a.track_id.cmp(&b.track_id));
        let n = candidates.len();

        // Cheap prefilter: sort by artist length, then only look forward while the
        // length bound can still hold. The same bound is applied to the title
        // before any fuzzy work. A pair that reaches the threshold cannot be
        // skipped by either check (see `length_compatible`), so this changes only
        // cost, never the result.
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| {
            candidates[a]
                .artist_len
                .cmp(&candidates[b].artist_len)
                .then_with(|| candidates[a].track_id.cmp(&candidates[b].track_id))
        });

        let mut parent: Vec<usize> = (0..n).collect();
        for (pos, &left) in order.iter().enumerate() {
            for &right in order.iter().skip(pos + 1) {
                if !length_compatible(
                    candidates[left].artist_len,
                    candidates[right].artist_len,
                    percent,
                ) {
                    break;
                }
                let (a, b) = (&candidates[left], &candidates[right]);
                if !length_compatible(a.title_len, b.title_len, percent) {
                    continue;
                }
                if params.duration_enabled
                    && !duration_within(
                        a.duration_ms,
                        b.duration_ms,
                        params.duration_tolerance_secs,
                    )
                {
                    continue;
                }
                if levenshtein_similarity(&a.norm_artist, &b.norm_artist) < threshold {
                    continue;
                }
                if levenshtein_similarity(&a.norm_title, &b.norm_title) < threshold {
                    continue;
                }
                let (ra, rb) = (find_root(&mut parent, left), find_root(&mut parent, right));
                if ra != rb {
                    // The smaller root is always the smaller (id-sorted) index.
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }

        // Union-find roots are the smallest member index, so buckets are already
        // ordered by their first member's id and each bucket is id-sorted.
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); n];
        for idx in 0..n {
            buckets[find_root(&mut parent, idx)].push(idx);
        }
        let groups = buckets
            .into_iter()
            .filter_map(|members| {
                if members.len() < 2 {
                    return None;
                }
                let id = candidates[members[0]].track_id.clone();
                let tracks = members
                    .into_iter()
                    .map(|idx| {
                        let track = &candidates[idx];
                        DuplicateTrackRef {
                            track_id: track.track_id.clone(),
                            file_path: track.file_path.clone(),
                            title: track.title.clone(),
                            artist: track.artist.clone(),
                            duration_ms: track.duration_ms,
                            relative_path: track.relative_path.clone(),
                            artwork_path: track.artwork_path.clone(),
                            bitrate: track.bitrate,
                        }
                    })
                    .collect();
                Some(DuplicateGroup { id, tracks })
            })
            .collect();
        Ok(DuplicateScanResult { groups })
    }
}

#[cfg(test)]
mod tests {
    use crate::models::{DuplicateScanParams, DuplicateScanResult};

    use super::super::fake_tests::{service, store, track};

    fn params(duration_enabled: bool, tolerance_secs: i64, threshold: i64) -> DuplicateScanParams {
        DuplicateScanParams {
            duration_enabled,
            duration_tolerance_secs: tolerance_secs,
            similarity_threshold: threshold,
        }
    }

    fn group_ids(result: &DuplicateScanResult) -> Vec<Vec<&str>> {
        result
            .groups
            .iter()
            .map(|group| {
                group
                    .tracks
                    .iter()
                    .map(|member| member.track_id.as_str())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn exact_duplicates_form_one_group() {
        let tracks = store(vec![
            track("t1", "Song One", "Artist One", 180_000),
            track("t2", "Song One", "Artist One", 180_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);
    }

    #[test]
    fn case_accents_and_punctuation_do_not_hide_a_duplicate() {
        let tracks = store(vec![
            track("t1", "Café — Déjà Vu", "Björk", 200_000),
            track("t2", "CAFE!  DEJA VU?", "BJORK", 205_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);
    }

    #[test]
    fn punctuation_only_variants_match_at_the_default_threshold() {
        let tracks = store(vec![
            track("t1", "Don't Stop Me Now", "AC/DC", 200_000),
            track("t2", "Dont Stop Me Now", "ACDC", 200_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);
    }

    #[test]
    fn an_artist_below_the_threshold_is_not_a_duplicate() {
        let tracks = store(vec![
            track("t1", "Song One", "Artist", 180_000),
            track("t2", "Song One", "Zebra", 180_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert!(result.groups.is_empty());
    }

    #[test]
    fn a_pair_exactly_at_the_threshold_matches_and_above_it_does_not() {
        // Ten characters, one edit: similarity is exactly 0.9.
        let tracks = store(vec![
            track("t1", "abcdefghij", "Artist", 100_000),
            track("t2", "abcdefghix", "Artist", 100_000),
        ]);
        let at = service(tracks.clone())
            .find_duplicates(params(false, 2, 90))
            .unwrap();
        assert_eq!(group_ids(&at), vec![vec!["t1", "t2"]]);

        let above = service(tracks)
            .find_duplicates(params(false, 2, 91))
            .unwrap();
        assert!(above.groups.is_empty());
    }

    #[test]
    fn duration_disabled_ignores_different_durations() {
        let tracks = store(vec![
            track("t1", "Song One", "Artist", 100_000),
            track("t2", "Song One", "Artist", 400_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);
    }

    #[test]
    fn duration_enabled_accepts_the_tolerance_and_rejects_one_second_over() {
        let within = store(vec![
            track("t1", "Song One", "Artist", 100_000),
            track("t2", "Song One", "Artist", 102_000),
        ]);
        let result = service(within)
            .find_duplicates(params(true, 2, 85))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);

        let over = store(vec![
            track("t1", "Song One", "Artist", 100_000),
            track("t2", "Song One", "Artist", 103_000),
        ]);
        let result = service(over).find_duplicates(params(true, 2, 85)).unwrap();
        assert!(result.groups.is_empty());
    }

    #[test]
    fn unrelated_tracks_produce_no_groups() {
        let tracks = store(vec![
            track("t1", "Song One", "Artist One", 100_000),
            track("t2", "Completely Different", "Someone Else", 100_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert!(result.groups.is_empty());
    }

    #[test]
    fn matching_is_transitive_even_when_the_endpoints_do_not_match() {
        // A~B and B~C at 0.9, A~C only 0.8: one group must still contain all three.
        let tracks = store(vec![
            track("a", "abcdefghij", "Artist", 100_000),
            track("b", "abxdefghij", "Artist", 100_000),
            track("c", "abxdefyhij", "Artist", 100_000),
        ]);
        let result = service(tracks)
            .find_duplicates(params(false, 2, 90))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["a", "b", "c"]]);
    }

    #[test]
    fn groups_and_members_are_ordered_deterministically() {
        let tracks = store(vec![
            track("z-1", "Zebra Song", "Zed", 100_000),
            track("a-1", "Zebra Song!", "Zed", 110_000),
            track("m-1", "Alpha Tune", "Ann", 100_000),
            track("b-1", "Álpha Tune", "Ann", 100_000),
        ]);
        let first = service(tracks.clone())
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        let second = service(tracks)
            .find_duplicates(params(false, 2, 85))
            .unwrap();

        assert_eq!(first, second);
        assert_eq!(
            group_ids(&first),
            vec![vec!["a-1", "z-1"], vec!["b-1", "m-1"]]
        );
    }

    #[test]
    fn scanning_does_not_mutate_the_library() {
        let tracks = store(vec![
            track("t1", "Song One", "Artist", 100_000),
            track("t2", "Song One!", "Artist", 102_000),
        ]);
        let library = service(tracks);
        let snapshot = || {
            library
                .get_tracks(None)
                .unwrap()
                .into_iter()
                .map(|track| {
                    (
                        track.id,
                        track.file_path,
                        track.title,
                        track.artist,
                        track.duration_ms,
                    )
                })
                .collect::<Vec<_>>()
        };
        let before = snapshot();
        let result = library.find_duplicates(params(true, 2, 85)).unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);
        assert_eq!(snapshot(), before);
    }

    #[test]
    fn scan_carries_relative_path_artwork_and_bitrate() {
        let mut tagged = track("t1", "Song One", "Artist One", 180_000);
        tagged.relative_path = Some("library/Song One.mp3".to_string());
        tagged.artwork_path = Some("/artwork/t1.jpg".to_string());
        tagged.bitrate = Some(320);
        let untagged = track("t2", "Song One!", "Artist One", 180_000);

        let result = service(store(vec![tagged, untagged]))
            .find_duplicates(params(false, 2, 85))
            .unwrap();
        assert_eq!(group_ids(&result), vec![vec!["t1", "t2"]]);
        let tracks = &result.groups[0].tracks;

        assert_eq!(
            tracks[0].relative_path.as_deref(),
            Some("library/Song One.mp3")
        );
        assert_eq!(tracks[0].artwork_path.as_deref(), Some("/artwork/t1.jpg"));
        assert_eq!(tracks[0].bitrate, Some(320));

        // The fields existing consumers read are unchanged.
        assert_eq!(tracks[0].file_path, "/music/t1.mp3");
        assert_eq!(tracks[0].title.as_deref(), Some("Song One"));
        assert_eq!(tracks[0].artist.as_deref(), Some("Artist One"));
        assert_eq!(tracks[0].duration_ms, 180_000);

        assert_eq!(tracks[1].relative_path, None);
        assert_eq!(tracks[1].artwork_path, None);
        assert_eq!(tracks[1].bitrate, None);

        // Absent values serialize as JSON null, never as an error or an empty string.
        let json = serde_json::to_value(&tracks[1]).unwrap();
        assert!(json.get("relativePath").unwrap().is_null());
        assert!(json.get("artworkPath").unwrap().is_null());
        assert!(json.get("bitrate").unwrap().is_null());
    }
}
