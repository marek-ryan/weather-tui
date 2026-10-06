use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeDelta, Utc};
use serde::Deserialize;

// ---------------------------------------------------------------------------
// Raw Open-Meteo responses
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ForecastResponse {
    #[serde(default)]
    pub utc_offset_seconds: i64,
    #[serde(default)]
    pub timezone_abbreviation: String,
    pub current: Current,
    pub hourly: Hourly,
    pub daily: Daily,
}

#[derive(Debug, Deserialize)]
pub struct Current {
    pub time: String,
    pub temperature_2m: f64,
    pub relative_humidity_2m: f64,
    pub apparent_temperature: f64,
    pub is_day: i64,
    pub precipitation: f64,
    pub weather_code: i64,
    pub wind_speed_10m: f64,
    pub wind_gusts_10m: f64,
    pub wind_direction_10m: f64,
    #[serde(default)]
    pub cloud_cover: Option<f64>,
    #[serde(default)]
    pub surface_pressure: Option<f64>,
    #[serde(default)]
    pub dew_point_2m: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct Hourly {
    pub time: Vec<String>,
    pub temperature_2m: Vec<Option<f64>>,
    pub weather_code: Vec<Option<i64>>,
    pub precipitation_probability: Vec<Option<i64>>,
    #[serde(default)]
    pub precipitation: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
pub struct Daily {
    pub time: Vec<String>,
    pub weather_code: Vec<Option<i64>>,
    pub temperature_2m_max: Vec<Option<f64>>,
    pub temperature_2m_min: Vec<Option<f64>>,
    pub precipitation_probability_max: Vec<Option<i64>>,
    pub precipitation_sum: Vec<Option<f64>>,
    pub uv_index_max: Vec<Option<f64>>,
    #[serde(default)]
    pub daylight_duration: Vec<Option<f64>>,
    pub sunrise: Vec<String>,
    pub sunset: Vec<String>,
    #[serde(default)]
    pub wind_speed_10m_max: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_direction_10m_dominant: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
pub struct AirResponse {
    #[serde(default)]
    pub current: Option<AirCurrent>,
    #[serde(default)]
    pub hourly: Option<AirHourly>,
}

#[derive(Debug, Deserialize)]
pub struct AirCurrent {
    #[serde(default)]
    pub european_aqi: Option<f64>,
    #[serde(default)]
    pub pm2_5: Option<f64>,
    #[serde(default)]
    pub pm10: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct AirHourly {
    pub time: Vec<String>,
    #[serde(default)]
    pub alder_pollen: Option<Vec<Option<f64>>>,
    #[serde(default)]
    pub birch_pollen: Option<Vec<Option<f64>>>,
    #[serde(default)]
    pub grass_pollen: Option<Vec<Option<f64>>>,
    #[serde(default)]
    pub mugwort_pollen: Option<Vec<Option<f64>>>,
    #[serde(default)]
    pub olive_pollen: Option<Vec<Option<f64>>>,
    #[serde(default)]
    pub ragweed_pollen: Option<Vec<Option<f64>>>,
}

// ---------------------------------------------------------------------------
// Normalized model consumed by the UI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct WeatherData {
    pub current: CurrentNow,
    pub hours: Vec<HourPoint>,
    pub days: Vec<DayPoint>,
    pub air: AirNow,
    pub fetched_at: DateTime<Local>,
    /// Seconds east of UTC for this location's timezone.
    pub utc_offset: i64,
    /// Short timezone label from the API (e.g. "GMT+2").
    pub tz_abbr: String,
}

impl WeatherData {
    /// Wall-clock time at this location, which can differ from the machine's.
    pub fn local_now(&self) -> NaiveDateTime {
        clock_at(Utc::now(), self.utc_offset)
    }
}

/// Shift a UTC instant to a fixed offset and drop the zone.
pub fn clock_at(utc: DateTime<Utc>, offset_secs: i64) -> NaiveDateTime {
    (utc + TimeDelta::seconds(offset_secs)).naive_utc()
}

#[derive(Debug, Clone)]
pub struct CurrentNow {
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub dew_point: Option<f64>,
    pub precip: f64,
    pub code: i64,
    pub is_day: bool,
    pub wind: f64,
    pub gusts: f64,
    pub wind_dir: f64,
    pub cloud_cover: Option<f64>,
    pub pressure: Option<f64>,
    pub time_raw: String,
}

#[derive(Debug, Clone)]
pub struct HourPoint {
    pub time: NaiveDateTime,
    pub temp: f64,
    pub code: i64,
    pub precip_prob: Option<i64>,
    pub precip: f64,
}

#[derive(Debug, Clone)]
pub struct DayPoint {
    pub date: NaiveDate,
    pub code: i64,
    pub tmax: f64,
    pub tmin: f64,
    pub precip_prob: Option<i64>,
    pub precip_sum: f64,
    pub uv_max: f64,
    pub wind: f64,
    pub wind_dir: f64,
    pub daylight: Option<f64>,
    pub sunrise: NaiveDateTime,
    pub sunset: NaiveDateTime,
}

#[derive(Debug, Clone, Default)]
pub struct AirNow {
    pub aqi: Option<f64>,
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
    pub grass: Option<f64>,
    pub birch: Option<f64>,
    pub alder: Option<f64>,
    pub mugwort: Option<f64>,
    pub ragweed: Option<f64>,
    pub olive: Option<f64>,
}

fn epoch() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(1970, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
}

fn parse_dt(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap_or_else(|_| epoch())
}

fn parse_date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_else(|_| epoch().date())
}

impl WeatherData {
    pub fn build(
        f: ForecastResponse,
        air: Option<AirResponse>,
        fetched_at: DateTime<Local>,
    ) -> Self {
        let current = CurrentNow {
            temp: f.current.temperature_2m,
            feels: f.current.apparent_temperature,
            humidity: f.current.relative_humidity_2m,
            dew_point: f.current.dew_point_2m,
            precip: f.current.precipitation,
            code: f.current.weather_code,
            is_day: f.current.is_day != 0,
            wind: f.current.wind_speed_10m,
            gusts: f.current.wind_gusts_10m,
            wind_dir: f.current.wind_direction_10m,
            cloud_cover: f.current.cloud_cover,
            pressure: f.current.surface_pressure,
            time_raw: f.current.time,
        };

        let n = f.hourly.time.len();
        let mut hours = Vec::with_capacity(n);
        for i in 0..n {
            // Skip trailing hours past the forecast horizon (null temperature).
            let Some(temp) = f.hourly.temperature_2m.get(i).copied().flatten() else {
                continue;
            };
            hours.push(HourPoint {
                time: parse_dt(&f.hourly.time[i]),
                temp,
                code: f.hourly.weather_code.get(i).copied().flatten().unwrap_or(0),
                precip_prob: f.hourly.precipitation_probability.get(i).copied().flatten(),
                precip: f
                    .hourly
                    .precipitation
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(0.0),
            });
        }

        let nd = f.daily.time.len();
        let mut days = Vec::with_capacity(nd);
        for i in 0..nd {
            // Drop the final incomplete day (null max temperature).
            let Some(tmax) = f.daily.temperature_2m_max.get(i).copied().flatten() else {
                continue;
            };
            days.push(DayPoint {
                date: parse_date(&f.daily.time[i]),
                code: f.daily.weather_code.get(i).copied().flatten().unwrap_or(0),
                tmax,
                tmin: f
                    .daily
                    .temperature_2m_min
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(tmax),
                precip_prob: f
                    .daily
                    .precipitation_probability_max
                    .get(i)
                    .copied()
                    .flatten(),
                precip_sum: f
                    .daily
                    .precipitation_sum
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(0.0),
                uv_max: f
                    .daily
                    .uv_index_max
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(0.0),
                wind: f
                    .daily
                    .wind_speed_10m_max
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(0.0),
                wind_dir: f
                    .daily
                    .wind_direction_10m_dominant
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(0.0),
                daylight: f.daily.daylight_duration.get(i).copied().flatten(),
                sunrise: f
                    .daily
                    .sunrise
                    .get(i)
                    .map(|s| parse_dt(s))
                    .unwrap_or_else(epoch),
                sunset: f
                    .daily
                    .sunset
                    .get(i)
                    .map(|s| parse_dt(s))
                    .unwrap_or_else(epoch),
            });
        }

        let air = air
            .map(|a| build_air(a, &current.time_raw))
            .unwrap_or_default();

        WeatherData {
            current,
            hours,
            days,
            air,
            fetched_at,
            utc_offset: f.utc_offset_seconds,
            tz_abbr: f.timezone_abbreviation,
        }
    }
}

fn build_air(a: AirResponse, current_time: &str) -> AirNow {
    let mut out = AirNow::default();
    if let Some(c) = a.current {
        out.aqi = c.european_aqi;
        out.pm2_5 = c.pm2_5;
        out.pm10 = c.pm10;
    }
    if let Some(h) = a.hourly {
        // Match the current hour against the hourly pollen series.
        let target = if current_time.len() >= 13 {
            format!("{}:00", &current_time[..13])
        } else {
            current_time.to_string()
        };
        let idx = h.time.iter().position(|t| *t == target).unwrap_or(0);
        let pick = |v: &Option<Vec<Option<f64>>>| -> Option<f64> {
            v.as_ref()
                .and_then(|series| series.get(idx).copied().flatten())
        };
        out.grass = pick(&h.grass_pollen);
        out.birch = pick(&h.birch_pollen);
        out.alder = pick(&h.alder_pollen);
        out.mugwort = pick(&h.mugwort_pollen);
        out.ragweed = pick(&h.ragweed_pollen);
        out.olive = pick(&h.olive_pollen);
    }
    out
}

/// A forecast built from a recorded London reply, for tests across the crate.
#[cfg(test)]
pub fn sample() -> WeatherData {
    WeatherData::build(tests::london(), None, Local::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Timelike};

    pub fn london() -> ForecastResponse {
        serde_json::from_str(include_str!("../tests/fixtures/forecast_london.json")).unwrap()
    }

    /// Open-Meteo pads the 16th day past its horizon with nulls. Both the
    /// empty day and the empty hours have to go, or the Days pane grows a
    /// row of zeros.
    #[test]
    fn the_empty_last_day_and_hours_are_dropped() {
        let raw = london();
        assert_eq!(raw.daily.time.len(), 16);
        assert_eq!(raw.hourly.time.len(), 384);

        let d = WeatherData::build(raw, None, Local::now());
        assert_eq!(d.days.len(), 15);
        assert_eq!(d.hours.len(), 364);
        assert_eq!(d.days[0].date.to_string(), "2026-10-06");
        assert_eq!(d.days[14].date.to_string(), "2026-10-20");
        assert_eq!(d.utc_offset, 3600);
    }

    /// Pollen comes as an hourly series; the reading shown is the one for
    /// the hour the current conditions fall in.
    #[test]
    fn pollen_is_read_at_the_current_hour() {
        let series = |scale: f64| Some((0..24).map(|h| Some(h as f64 * scale)).collect());
        let air = AirResponse {
            current: None,
            hourly: Some(AirHourly {
                time: (0..24).map(|h| format!("2026-10-06T{h:02}:00")).collect(),
                grass_pollen: series(1.0),
                birch_pollen: series(10.0),
                alder_pollen: None,
                mugwort_pollen: None,
                olive_pollen: None,
                ragweed_pollen: None,
            }),
        };
        let now = build_air(air, "2026-10-06T16:45");
        assert_eq!(now.grass, Some(16.0));
        assert_eq!(now.birch, Some(160.0));
        assert_eq!(now.alder, None);
    }

    #[test]
    fn clock_follows_the_location_offset() {
        let utc = Utc.with_ymd_and_hms(2026, 10, 6, 7, 45, 0).unwrap();
        assert_eq!(clock_at(utc, -4 * 3600).hour(), 3);
        assert_eq!(clock_at(utc, 3600).hour(), 8);
        let before_midnight = Utc.with_ymd_and_hms(2026, 10, 6, 23, 30, 0).unwrap();
        assert_eq!(
            clock_at(before_midnight, 2 * 3600).date().to_string(),
            "2026-10-07"
        );
    }
}
