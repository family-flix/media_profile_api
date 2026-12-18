use crate::registry::Manifest;
use anyhow::{Context, Result, bail, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Deserialize, Serialize)]
pub struct Common {
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub adult: bool,
    pub homepage: String,
    pub overview: Option<String>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub original_language: Option<String>,
    #[serde(default)]
    pub genre_ids: Vec<u32>,
    pub popularity: Option<f64>,
    pub vote_average: Option<f64>,
    pub vote_count: Option<u64>,
    pub year: Option<u16>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct MovieSummary {
    #[serde(flatten)]
    pub common: Common,
    pub title: String,
    pub original_title: Option<String>,
    pub release_date: Option<String>,
    pub catalog_number: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TvSummary {
    #[serde(flatten)]
    pub common: Common,
    pub name: String,
    pub original_name: Option<String>,
    pub first_air_date: Option<String>,
    #[serde(default)]
    pub origin_country: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "media_type", rename_all = "lowercase")]
pub enum MediaSummary {
    Movie(MovieSummary),
    Tv(TvSummary),
    Video(MovieSummary),
    /// Music releases (albums) reuse the movie shape: title, release date, rating.
    Music(MovieSummary),
    /// Books reuse the movie shape: title, publication date, rating.
    Book(MovieSummary),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Genre {
    pub id: Option<u32>,
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Cast {
    pub id: Option<String>,
    pub name: String,
    pub character: Option<String>,
    pub order: Option<u32>,
    pub profile_path: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Crew {
    pub id: Option<String>,
    pub name: String,
    pub job: Option<String>,
    pub department: Option<String>,
    pub profile_path: Option<String>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Credits {
    #[serde(default)]
    pub cast: Vec<Cast>,
    #[serde(default)]
    pub crew: Vec<Crew>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ProductionCompany {
    pub id: Option<String>,
    pub name: String,
    pub logo_path: Option<String>,
    pub origin_country: Option<String>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct DetailFields {
    #[serde(default)]
    pub genres: Vec<Genre>,
    #[serde(default)]
    pub credits: Credits,
    #[serde(default)]
    pub production_companies: Vec<ProductionCompany>,
    pub status: Option<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct MovieDetails {
    #[serde(flatten)]
    pub summary: MovieSummary,
    #[serde(flatten)]
    pub details: DetailFields,
    pub runtime: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Episode {
    pub id: String,
    pub name: String,
    pub homepage: String,
    pub episode_number: u32,
    pub season_number: Option<u32>,
    pub overview: Option<String>,
    pub air_date: Option<String>,
    pub still_path: Option<String>,
    pub runtime: Option<u32>,
    pub vote_average: Option<f64>,
    pub vote_count: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Season {
    pub id: Option<String>,
    pub name: Option<String>,
    pub season_number: Option<u32>,
    pub overview: Option<String>,
    pub air_date: Option<String>,
    pub poster_path: Option<String>,
    pub episode_count: Option<u32>,
    #[serde(default)]
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TvDetails {
    #[serde(flatten)]
    pub summary: TvSummary,
    #[serde(flatten)]
    pub details: DetailFields,
    pub number_of_seasons: Option<u32>,
    pub number_of_episodes: Option<u32>,
    #[serde(default)]
    pub seasons: Vec<Season>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "media_type", rename_all = "lowercase")]
pub enum MediaDetails {
    Movie(MovieDetails),
    Tv(TvDetails),
    Video(MovieDetails),
    Music(MovieDetails),
    Book(MovieDetails),
}

/// A performer (actor) record. Stash calls these performers; the media model
/// keeps them separate from cast entries because a performer can be searched,
/// linked and updated on its own.
#[derive(Debug, Deserialize, Serialize)]
pub struct PerformerSummary {
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub adult: bool,
    pub name: String,
    pub disambiguation: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub urls: Vec<String>,
    pub image: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub ethnicity: Option<String>,
    pub country: Option<String>,
    pub eye_color: Option<String>,
    pub hair_color: Option<String>,
    pub height: Option<u32>,
    pub weight: Option<u32>,
    pub measurements: Option<String>,
    pub tattoos: Option<String>,
    pub piercings: Option<String>,
    pub overview: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PerformerDetails {
    #[serde(flatten)]
    pub summary: PerformerSummary,
    /// A page of media associated with the performer. Sources that expose a
    /// filmography (e.g. r18dev) return it inline with details; full paging is
    /// available through performer.works.
    #[serde(default)]
    pub works: Vec<MediaSummary>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// A link to a performer from a gallery or image. `id` is present only when the
/// source can address the performer directly; otherwise the name is kept so the
/// relationship is not silently dropped.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct PerformerLink {
    pub id: Option<String>,
    pub name: Option<String>,
    pub image: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GallerySummary {
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub adult: bool,
    pub title: Option<String>,
    pub homepage: Option<String>,
    pub overview: Option<String>,
    pub image: Option<String>,
    pub date: Option<String>,
    pub rating: Option<f64>,
    pub studio: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub performer_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GalleryDetails {
    #[serde(flatten)]
    pub summary: GallerySummary,
    #[serde(default)]
    pub performers: Vec<PerformerLink>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ImageSummary {
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub adult: bool,
    pub title: Option<String>,
    pub catalog_number: Option<String>,
    pub homepage: Option<String>,
    pub overview: Option<String>,
    pub image: Option<String>,
    pub date: Option<String>,
    pub rating: Option<f64>,
    pub studio: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub performer_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ImageDetails {
    #[serde(flatten)]
    pub summary: ImageSummary,
    #[serde(default)]
    pub performers: Vec<PerformerLink>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

fn text(value: &str, label: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty() && value.len() <= 4096,
        "invalid {label}"
    );
    Ok(())
}

fn url(value: &str) -> Result<()> {
    let parsed = Url::parse(value).context("invalid media URL")?;
    ensure!(
        ["http", "https"].contains(&parsed.scheme())
            && parsed.host_str().is_some()
            && parsed.username().is_empty()
            && parsed.password().is_none(),
        "invalid media URL"
    );
    Ok(())
}

fn image(value: &Option<String>) -> Result<()> {
    if let Some(value) = value {
        url(value)?;
    }
    Ok(())
}

fn date(value: &Option<String>) -> Result<()> {
    let Some(value) = value else {
        return Ok(());
    };
    let bytes = value.as_bytes();
    ensure!(
        bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()),
        "date must be YYYY-MM-DD or null"
    );
    let year: u32 = value[..4].parse()?;
    let month: usize = value[5..7].parse()?;
    let day: u32 = value[8..].parse()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    ensure!(
        year > 0 && (1..=12).contains(&month) && day > 0 && day <= days[month - 1],
        "invalid calendar date"
    );
    Ok(())
}

fn rating(value: Option<f64>) -> Result<()> {
    ensure!(
        value.is_none_or(|v| v.is_finite() && (0.0..=10.0).contains(&v)),
        "vote_average must be 0..10 or null"
    );
    Ok(())
}

impl Common {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.source = manifest.id.clone();
        self.adult = manifest.category == "adult" || self.adult;
        text(&self.id, "id")?;
        url(&self.homepage)?;
        image(&self.poster_path)?;
        image(&self.backdrop_path)?;
        rating(self.vote_average)?;
        ensure!(
            self.popularity.is_none_or(|v| v.is_finite() && v >= 0.0),
            "invalid popularity"
        );
        ensure!(
            self.year.is_none_or(|year| (1..=9999).contains(&year)),
            "invalid year"
        );
        ensure!(
            self.original_language.as_ref().is_none_or(
                |value| value.len() == 2 && value.bytes().all(|c| c.is_ascii_lowercase())
            ),
            "original_language must be an ISO 639-1 code or null"
        );
        Ok(())
    }
}

impl MovieSummary {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.common.validate(manifest)?;
        text(&self.title, "title")?;
        if let Some(number) = &self.catalog_number {
            text(number, "catalog_number")?;
            ensure!(
                number.len() <= 128 && !number.chars().any(char::is_control),
                "invalid catalog_number"
            );
        }
        date(&self.release_date)
    }
}

impl TvSummary {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.common.validate(manifest)?;
        text(&self.name, "name")?;
        ensure!(
            self.origin_country
                .iter()
                .all(|value| value.len() == 2 && value.bytes().all(|c| c.is_ascii_uppercase())),
            "origin_country must contain ISO 3166-1 alpha-2 codes"
        );
        date(&self.first_air_date)
    }
}

impl DetailFields {
    fn validate(&self) -> Result<()> {
        for genre in &self.genres {
            text(&genre.name, "genre name")?;
        }
        for member in &self.credits.cast {
            text(&member.name, "cast name")?;
            image(&member.profile_path)?;
        }
        for member in &self.credits.crew {
            text(&member.name, "crew name")?;
            image(&member.profile_path)?;
        }
        for company in &self.production_companies {
            text(&company.name, "production company name")?;
            if let Some(id) = &company.id {
                text(id, "production company id")?;
            }
            image(&company.logo_path)?;
            ensure!(
                company.origin_country.as_ref().is_none_or(
                    |value| value.len() == 2 && value.bytes().all(|c| c.is_ascii_uppercase())
                ),
                "production company origin_country must be an ISO 3166-1 alpha-2 code or null"
            );
        }
        Ok(())
    }
}

impl MediaSummary {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        match self {
            Self::Movie(value) | Self::Video(value) | Self::Music(value) | Self::Book(value) => {
                value.validate(manifest)
            }
            Self::Tv(value) => value.validate(manifest),
        }
    }
}

impl MediaDetails {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        match self {
            Self::Movie(value) | Self::Video(value) | Self::Music(value) | Self::Book(value) => {
                value.summary.validate(manifest)?;
                value.details.validate()
            }
            Self::Tv(value) => {
                value.summary.validate(manifest)?;
                value.details.validate()?;
                ensure!(value.seasons.len() <= 1000, "too many seasons");
                let mut count = 0;
                let mut regular_count = 0;
                let mut season_numbers = BTreeSet::new();
                for season in &value.seasons {
                    date(&season.air_date)?;
                    image(&season.poster_path)?;
                    if let Some(number) = season.season_number {
                        ensure!(season_numbers.insert(number), "duplicate season_number");
                    }
                    let mut ids = BTreeSet::new();
                    let mut numbers = BTreeSet::new();
                    count += season.episodes.len();
                    if season.season_number != Some(0) {
                        regular_count += season.episodes.len();
                    }
                    ensure!(count <= 10000, "too many episodes");
                    for episode in &season.episodes {
                        text(&episode.id, "episode id")?;
                        text(&episode.name, "episode name")?;
                        url(&episode.homepage)?;
                        date(&episode.air_date)?;
                        image(&episode.still_path)?;
                        rating(episode.vote_average)?;
                        ensure!(
                            episode.episode_number > 0
                                && numbers.insert(episode.episode_number)
                                && ids.insert(&episode.id),
                            "invalid or duplicate episode identity/number"
                        );
                        ensure!(
                            episode.season_number == season.season_number,
                            "episode season_number does not match its season"
                        );
                    }
                    ensure!(
                        season
                            .episode_count
                            .is_none_or(|total| total as usize >= season.episodes.len()),
                        "episode_count is smaller than loaded episodes"
                    );
                }
                ensure!(
                    value
                        .number_of_episodes
                        .is_none_or(|total| total as usize >= regular_count),
                    "number_of_episodes is smaller than loaded episodes"
                );
                ensure!(
                    value.number_of_seasons.is_none_or(|total| total as usize
                        >= value
                            .seasons
                            .iter()
                            .filter(|season| season.season_number != Some(0))
                            .count()),
                    "number_of_seasons is smaller than loaded regular seasons"
                );
                Ok(())
            }
        }
    }
}

const GENDERS: &[&str] = &[
    "male",
    "female",
    "transgender_male",
    "transgender_female",
    "intersex",
    "non_binary",
    "unknown",
];

fn bounded_text(value: &str, label: &str, max_len: usize) -> Result<()> {
    text(value, label)?;
    ensure!(value.len() <= max_len, "invalid {label}");
    Ok(())
}

fn optional_text(value: &Option<String>, label: &str, max_len: usize) -> Result<()> {
    if let Some(value) = value {
        bounded_text(value, label, max_len)?;
    }
    Ok(())
}

fn text_list(values: &[String], label: &str, max_len: usize, limit: usize) -> Result<()> {
    ensure!(values.len() <= limit, "too many {label}");
    for value in values {
        bounded_text(value, label, max_len)?;
    }
    Ok(())
}

fn url_list(values: &[String], label: &str, limit: usize) -> Result<()> {
    ensure!(values.len() <= limit, "too many {label}");
    for value in values {
        url(value)?;
    }
    Ok(())
}

fn warnings(values: &[String]) -> Result<()> {
    ensure!(values.len() <= 100, "too many warnings");
    Ok(())
}

impl PerformerSummary {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.source = manifest.id.clone();
        self.adult = manifest.category == "adult" || self.adult;
        text(&self.id, "id")?;
        text(&self.name, "name")?;
        optional_text(&self.disambiguation, "disambiguation", 512)?;
        text_list(&self.aliases, "alias", 512, 64)?;
        url_list(&self.urls, "performer url", 32)?;
        image(&self.image)?;
        if let Some(gender) = &self.gender {
            let normalized = gender.trim().to_ascii_lowercase().replace([' ', '-'], "_");
            ensure!(
                GENDERS.contains(&normalized.as_str()),
                "invalid performer gender"
            );
            self.gender = Some(normalized);
        }
        date(&self.birth_date)?;
        date(&self.death_date)?;
        optional_text(&self.ethnicity, "ethnicity", 128)?;
        optional_text(&self.country, "country", 128)?;
        optional_text(&self.eye_color, "eye_color", 64)?;
        optional_text(&self.hair_color, "hair_color", 64)?;
        optional_text(&self.measurements, "measurements", 128)?;
        optional_text(&self.tattoos, "tattoos", 2048)?;
        optional_text(&self.piercings, "piercings", 2048)?;
        optional_text(&self.overview, "overview", 4096)?;
        ensure!(
            self.height.is_none_or(|value| value <= 300),
            "invalid height"
        );
        ensure!(
            self.weight.is_none_or(|value| value <= 1000),
            "invalid weight"
        );
        Ok(())
    }
}

impl PerformerDetails {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.summary.validate(manifest)?;
        ensure!(self.works.len() <= 500, "too many works");
        for work in &mut self.works {
            work.validate(manifest)?;
        }
        warnings(&self.warnings)
    }
}

impl PerformerLink {
    fn validate(&self) -> Result<()> {
        if let Some(id) = &self.id {
            bounded_text(id, "performer id", 512)?;
        }
        if let Some(name) = &self.name {
            bounded_text(name, "performer name", 512)?;
        }
        image(&self.image)?;
        ensure!(
            self.id.is_some() || self.name.is_some(),
            "performer link requires an id or name"
        );
        Ok(())
    }
}

impl GallerySummary {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.source = manifest.id.clone();
        self.adult = manifest.category == "adult" || self.adult;
        text(&self.id, "id")?;
        optional_text(&self.title, "title", 512)?;
        image(&self.homepage)?;
        optional_text(&self.overview, "overview", 4096)?;
        image(&self.image)?;
        date(&self.date)?;
        rating(self.rating)?;
        optional_text(&self.studio, "studio", 512)?;
        text_list(&self.tags, "tag", 512, 256)?;
        text_list(&self.performer_ids, "performer id", 512, 1000)?;
        Ok(())
    }
}

impl GalleryDetails {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.summary.validate(manifest)?;
        ensure!(self.performers.len() <= 1000, "too many performers");
        for performer in &self.performers {
            performer.validate()?;
        }
        warnings(&self.warnings)
    }
}

impl ImageSummary {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.source = manifest.id.clone();
        self.adult = manifest.category == "adult" || self.adult;
        text(&self.id, "id")?;
        optional_text(&self.title, "title", 512)?;
        if let Some(number) = &self.catalog_number {
            bounded_text(number, "catalog_number", 128)?;
            ensure!(
                !number.chars().any(char::is_control),
                "invalid catalog_number"
            );
        }
        image(&self.homepage)?;
        optional_text(&self.overview, "overview", 4096)?;
        image(&self.image)?;
        date(&self.date)?;
        rating(self.rating)?;
        optional_text(&self.studio, "studio", 512)?;
        text_list(&self.tags, "tag", 512, 256)?;
        text_list(&self.performer_ids, "performer id", 512, 1000)?;
        Ok(())
    }
}

impl ImageDetails {
    fn validate(&mut self, manifest: &Manifest) -> Result<()> {
        self.summary.validate(manifest)?;
        ensure!(self.performers.len() <= 1000, "too many performers");
        for performer in &self.performers {
            performer.validate()?;
        }
        warnings(&self.warnings)
    }
}

/// Validates a script result against the model for the resource it targets.
/// The media path keeps the original summary/details split; performer search
/// returns summaries while every other entry point returns full details.
pub fn normalize_resource(
    resource: &str,
    operation: &str,
    output: Value,
    manifest: &Manifest,
) -> Result<Value> {
    match resource {
        "media" => normalize(
            output,
            if operation == "search" {
                "search"
            } else {
                "details"
            },
            manifest,
        ),
        "performer" if operation == "search" => {
            let mut items: Vec<PerformerSummary> =
                serde_json::from_value(output).context("invalid performer search schema")?;
            ensure!(items.len() <= 500, "search returned more than 500 items");
            for item in &mut items {
                item.validate(manifest)?;
            }
            Ok(serde_json::to_value(items)?)
        }
        // A performer's works are a paginated list of media summaries, so they
        // share the media search validation path.
        "performer" if operation == "works" => normalize(output, "search", manifest),
        "performer" => {
            let mut details: PerformerDetails =
                serde_json::from_value(output).context("invalid performer details schema")?;
            details.validate(manifest)?;
            Ok(serde_json::to_value(details)?)
        }
        "gallery" if operation == "search" => bail!("gallery does not support search"),
        "gallery" => {
            let mut details: GalleryDetails =
                serde_json::from_value(output).context("invalid gallery details schema")?;
            details.validate(manifest)?;
            Ok(serde_json::to_value(details)?)
        }
        "image" if operation == "search" => bail!("image does not support search"),
        "image" => {
            let mut details: ImageDetails =
                serde_json::from_value(output).context("invalid image details schema")?;
            details.validate(manifest)?;
            Ok(serde_json::to_value(details)?)
        }
        other => bail!("unsupported resource type: {other}"),
    }
}

pub fn normalize(output: Value, operation: &str, manifest: &Manifest) -> Result<Value> {
    if operation == "search" {
        let mut items: Vec<MediaSummary> =
            serde_json::from_value(output).context("invalid search schema")?;
        ensure!(items.len() <= 500, "search returned more than 500 items");
        for item in &mut items {
            item.validate(manifest)?;
        }
        Ok(serde_json::to_value(items)?)
    } else {
        let mut details: MediaDetails =
            serde_json::from_value(output).context("invalid details schema")?;
        details.validate(manifest)?;
        Ok(serde_json::to_value(details)?)
    }
}

#[cfg(test)]
mod tests;
