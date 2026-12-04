//! Filters on known normalized metadata, not claims about provider-side search.
use crate::{EngineError, Media, providers, results::ResultGroup};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    Portrait,
    Landscape,
    Square,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetadataFilters {
    pub min_width: Option<u32>,
    pub min_height: Option<u32>,
    pub orientation: Option<Orientation>,
    pub min_aspect: Option<f64>,
    pub max_aspect: Option<f64>,
    pub formats: Vec<String>,
    pub media_types: Vec<String>,
    pub reusable_only: bool,
    pub author_contains: String,
    pub published_from: Option<String>,
    pub published_until: Option<String>,
}

impl MetadataFilters {
    pub fn validate(&self) -> Result<(), EngineError> {
        if [self.min_width, self.min_height]
            .into_iter()
            .flatten()
            .any(|v| v == 0 || v > 100_000)
            || [self.min_aspect, self.max_aspect]
                .into_iter()
                .flatten()
                .any(|v| !v.is_finite() || !(0.001..=1000.0).contains(&v))
            || self
                .min_aspect
                .zip(self.max_aspect)
                .is_some_and(|(min, max)| min > max)
            || self.formats.len() > 16
            || self.formats.iter().any(|v| {
                v.is_empty() || v.len() > 16 || !v.bytes().all(|c| c.is_ascii_alphanumeric())
            })
            || self.media_types.len() > 4
            || self
                .media_types
                .iter()
                .any(|v| !["image", "gif", "sticker", "video"].contains(&v.as_str()))
            || self.author_contains.len() > 256
            || [
                self.published_from.as_deref(),
                self.published_until.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(|date| date.len() != 10 || calendar_date(date).is_none())
            || self
                .published_from
                .as_ref()
                .zip(self.published_until.as_ref())
                .is_some_and(|(from, until)| from > until)
        {
            return Err(EngineError::Invalid(
                "unsupported metadata filter values".into(),
            ));
        }
        Ok(())
    }

    fn matches(&self, media: &Media) -> bool {
        if self.published_from.is_some() || self.published_until.is_some() {
            let Some(date) = media.published_at.as_deref().and_then(calendar_date) else {
                return false;
            };
            if self
                .published_from
                .as_deref()
                .is_some_and(|from| date < from)
                || self
                    .published_until
                    .as_deref()
                    .is_some_and(|until| date > until)
            {
                return false;
            }
        }
        if self
            .min_width
            .is_some_and(|min| media.width.is_none_or(|w| w < min))
            || self
                .min_height
                .is_some_and(|min| media.height.is_none_or(|h| h < min))
        {
            return false;
        }
        if self.orientation.is_some() || self.min_aspect.is_some() || self.max_aspect.is_some() {
            let Some((w, h)) = media
                .width
                .zip(media.height)
                .filter(|(w, h)| *w > 0 && *h > 0)
            else {
                return false;
            };
            let orientation_matches = match self.orientation {
                Some(Orientation::Portrait) => w < h,
                Some(Orientation::Landscape) => w > h,
                Some(Orientation::Square) => w == h,
                None => true,
            };
            let aspect = f64::from(w) / f64::from(h);
            if !orientation_matches
                || self.min_aspect.is_some_and(|min| aspect < min)
                || self.max_aspect.is_some_and(|max| aspect > max)
            {
                return false;
            }
        }
        if !self.formats.is_empty()
            && !media.format.as_deref().is_some_and(|format| {
                self.formats
                    .iter()
                    .any(|wanted| normalize_format(format) == normalize_format(wanted))
            })
        {
            return false;
        }
        if !self.media_types.is_empty() && !self.media_types.contains(&media.media_type) {
            return false;
        }
        if self.reusable_only
            && !media
                .license
                .as_deref()
                .is_some_and(providers::reusable_license)
        {
            return false;
        }
        let author = self.author_contains.trim();
        if !author.is_empty()
            && !media
                .author
                .as_deref()
                .is_some_and(|known| known.to_lowercase().contains(&author.to_lowercase()))
        {
            return false;
        }
        true
    }

    /// Keep a matching source as representative without discarding other sources.
    pub fn apply(&self, groups: &mut Vec<ResultGroup>) -> Result<(), EngineError> {
        self.validate()?;
        groups.retain_mut(|group| {
            let Some(source) = group.sources.iter().find(|source| self.matches(source)) else {
                return false;
            };
            if !self.matches(&group.representative) {
                group.representative = source.clone();
            }
            true
        });
        Ok(())
    }
}

fn normalize_format(value: &str) -> String {
    let value = value.to_ascii_lowercase();
    let value = value.strip_prefix("image/").unwrap_or(&value);
    if value == "jpeg" {
        "jpg".into()
    } else {
        value.to_owned()
    }
}

/// Reported calendar date only: no inferred time zone or creation/publication conversion.
pub(crate) fn calendar_date(value: &str) -> Option<&str> {
    let date = value.get(..10)?;
    let bytes = date.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes
            .iter()
            .enumerate()
            .any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
        || (value.len() > 10 && !matches!(value.as_bytes()[10], b'T' | b' '))
    {
        return None;
    }
    let year: u32 = date[..4].parse().ok()?;
    let month: u32 = date[5..7].parse().ok()?;
    let day: u32 = date[8..].parse().ok()?;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) {
                29
            } else {
                28
            }
        }
        _ => return None,
    };
    (year > 0 && (1..=max_day).contains(&day)).then_some(date)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn image() -> Media {
        let mut media = Media::empty(
            "openverse",
            "known".into(),
            "Image".into(),
            "https://example.org/source".into(),
        );
        media.width = Some(1920);
        media.height = Some(1080);
        media.format = Some("image/jpeg".into());
        media.author = Some("Jane Artist".into());
        media.license = Some("CC BY 4.0".into());
        media
    }
    #[test]
    fn constraints_use_known_metadata_and_do_not_guess_missing_values() {
        let filters = MetadataFilters {
            min_width: Some(1000),
            min_height: Some(1000),
            orientation: Some(Orientation::Landscape),
            min_aspect: Some(1.7),
            max_aspect: Some(1.8),
            formats: vec!["JPG".into()],
            media_types: vec!["image".into()],
            reusable_only: true,
            author_contains: "jane".into(),
            ..Default::default()
        };
        filters.validate().unwrap();
        let mut media = image();
        assert!(filters.matches(&media));
        media.width = None;
        assert!(!filters.matches(&media));
        media = image();
        media.license = None;
        assert!(!filters.matches(&media));
        media = image();
        media.author = None;
        assert!(!filters.matches(&media));
        media = image();
        media.format = None;
        assert!(!filters.matches(&media));
        media = image();
        media.height = Some(0);
        assert!(!filters.matches(&media));
    }
    #[test]
    fn matching_one_source_preserves_all_attribution_and_changes_representative() {
        let known = image();
        let unknown = Media::empty(
            "wikimedia",
            "unknown".into(),
            "Other source".into(),
            "https://example.org/other".into(),
        );
        let mut groups = vec![ResultGroup {
            representative: unknown.clone(),
            sources: vec![unknown, known],
            visually_similar: false,
        }];
        MetadataFilters {
            min_width: Some(1000),
            ..Default::default()
        }
        .apply(&mut groups)
        .unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].sources.len(), 2);
        assert_eq!(groups[0].representative.id, "known");
        MetadataFilters {
            orientation: Some(Orientation::Portrait),
            ..Default::default()
        }
        .apply(&mut groups)
        .unwrap();
        assert!(groups.is_empty());
    }
    #[test]
    fn malformed_bounds_and_unrecognized_options_fail_instead_of_silently_disabling() {
        for filters in [
            MetadataFilters {
                min_width: Some(0),
                ..Default::default()
            },
            MetadataFilters {
                min_aspect: Some(f64::NAN),
                ..Default::default()
            },
            MetadataFilters {
                min_aspect: Some(2.0),
                max_aspect: Some(1.0),
                ..Default::default()
            },
            MetadataFilters {
                formats: vec!["image/jpeg".into()],
                ..Default::default()
            },
            MetadataFilters {
                media_types: vec!["anything".into()],
                ..Default::default()
            },
        ] {
            assert!(filters.validate().is_err());
        }
        assert!(
            serde_json::from_str::<MetadataFilters>(r#"{"pretend_provider_filter":true}"#).is_err()
        );
    }

    #[test]
    fn publication_ranges_validate_calendar_dates_and_exclude_unknown_or_creation_only() {
        assert!(calendar_date("2024-02-29T23:59:59Z").is_some());
        for date in [
            "2023-02-29",
            "1900-02-29",
            "2026-04-31",
            "0000-01-01",
            "2026-12-01garbage",
            "1884-86",
        ] {
            assert!(calendar_date(date).is_none(), "{date}");
        }
        let filters = MetadataFilters {
            published_from: Some("2026-01-01".into()),
            published_until: Some("2026-12-31".into()),
            ..Default::default()
        };
        filters.validate().unwrap();
        let mut media = image();
        media.published_at = Some("2026-12-01T10:00:00+02:00".into());
        assert!(filters.matches(&media));
        media.published_at = None;
        media
            .metadata
            .insert("creation_date".into(), "2026-12-01".into());
        assert!(!filters.matches(&media));
        assert!(
            MetadataFilters {
                published_from: Some("2026-12-01".into()),
                published_until: Some("2026-01-01".into()),
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
}
