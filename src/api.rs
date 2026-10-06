use std::time::Duration;

use anyhow::{Context, Result};
use chrono::Local;
use reqwest::Client;
use serde::Deserialize;

use crate::config::{Location, Units};
use crate::model::{AirResponse, ForecastResponse, WeatherData};

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const AIR_URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";
const GEOCODE_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";

const CURRENT_FIELDS: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,wind_speed_10m,wind_gusts_10m,wind_direction_10m,cloud_cover,surface_pressure,dew_point_2m";
const HOURLY_FIELDS: &str = "temperature_2m,weather_code,precipitation_probability,precipitation";
const DAILY_FIELDS: &str = "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,uv_index_max,daylight_duration,sunrise,sunset,wind_speed_10m_max,wind_direction_10m_dominant";
const POLLEN_FIELDS: &str =
    "alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen";

pub fn client() -> Client {
    // Without a timeout a request that never answers leaves its location on
    // "loading" until restart.
    Client::builder()
        .user_agent("weather-tui/0.1")
        .timeout(Duration::from_secs(10))
        .build()
        .expect("failed to build HTTP client")
}

/// Fetch forecast and air quality concurrently. Air quality is optional —
/// a failure there does not fail the whole request.
pub async fn fetch_weather(client: &Client, loc: &Location, units: Units) -> Result<WeatherData> {
    let (forecast, air) = tokio::join!(fetch_forecast(client, loc, units), fetch_air(client, loc),);
    let forecast = forecast?;
    Ok(WeatherData::build(forecast, air.ok(), Local::now()))
}

async fn fetch_forecast(client: &Client, loc: &Location, units: Units) -> Result<ForecastResponse> {
    let lat = loc.lat.to_string();
    let lon = loc.lon.to_string();
    let resp = client
        .get(FORECAST_URL)
        .query(&[
            ("latitude", lat.as_str()),
            ("longitude", lon.as_str()),
            ("current", CURRENT_FIELDS),
            ("hourly", HOURLY_FIELDS),
            ("daily", DAILY_FIELDS),
            ("timezone", "auto"),
            ("forecast_days", "16"),
            ("temperature_unit", units.temp_param()),
            ("wind_speed_unit", units.wind_param()),
            ("precipitation_unit", units.precip_param()),
        ])
        .send()
        .await
        .context("forecast request failed")?
        .error_for_status()
        .context("forecast returned an error status")?
        .json::<ForecastResponse>()
        .await
        .context("could not decode forecast response")?;
    Ok(resp)
}

async fn fetch_air(client: &Client, loc: &Location) -> Result<AirResponse> {
    let lat = loc.lat.to_string();
    let lon = loc.lon.to_string();
    let resp = client
        .get(AIR_URL)
        .query(&[
            ("latitude", lat.as_str()),
            ("longitude", lon.as_str()),
            ("current", "european_aqi,pm2_5,pm10"),
            ("hourly", POLLEN_FIELDS),
            ("timezone", "auto"),
            ("forecast_days", "1"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<AirResponse>()
        .await?;
    Ok(resp)
}

#[derive(Debug, Deserialize)]
struct GeoResponse {
    #[serde(default)]
    results: Vec<GeoResult>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeoResult {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub admin1: Option<String>,
}

impl GeoResult {
    pub fn label(&self) -> String {
        match (&self.admin1, &self.country) {
            (Some(a), Some(c)) => format!("{}, {a}, {c}", self.name),
            (None, Some(c)) => format!("{}, {c}", self.name),
            _ => self.name.clone(),
        }
    }
}

pub async fn geocode(client: &Client, query: &str) -> Result<Vec<GeoResult>> {
    let resp = client
        .get(GEOCODE_URL)
        .query(&[
            ("name", query),
            ("count", "8"),
            ("language", "en"),
            ("format", "json"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<GeoResponse>()
        .await?;
    Ok(resp.results)
}
