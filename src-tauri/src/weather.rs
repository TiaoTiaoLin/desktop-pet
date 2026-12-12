//! Weather, opt-in: the one thing Mochi goes online for. When you turn it on
//! and type a city, Mochi asks Open-Meteo (free, no account) for the forecast
//! about once an hour, dresses for it, and mentions it in the morning hello.
//! Nothing else is sent anywhere, and the AI itself never gets the internet.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::db::{self, Db};
use crate::pet::{Cmd, PetHandle};
use crate::settings::{Place, SettingsStore};

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const PLACE_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const REFRESH: Duration = Duration::from_secs(60 * 60);
/// Retry sooner after a failed check (offline, say).
const RETRY: Duration = Duration::from_secs(10 * 60);
/// A forecast older than this is too old to dress by: fall back to the season.
const STALE_SECS: i64 = 6 * 3600;
const STATE_KEY: &str = "weather";
/// How long a preview from Settings lasts.
const PREVIEW: Duration = Duration::from_secs(60);

/// The kind of weather Mochi dresses and acts for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outfit {
    Rain,
    Snow,
    Cold,
    Hot,
    /// A clear, mild day: no special clothes, but butterflies.
    Sunny,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    pub fetched_at: i64,
    pub lat: f64,
    pub temp: f64,
    /// WMO weather code for right now.
    pub code: i64,
    pub precipitation: f64,
    pub today_min: f64,
    pub today_max: f64,
    pub today_code: i64,
    pub rain_chance: i64,
    #[serde(default = "daytime")]
    pub is_day: bool,
}

fn daytime() -> bool {
    true
}

impl Forecast {
    fn from_json(v: &Value, lat: f64) -> Option<Forecast> {
        let cur = &v["current"];
        let day = &v["daily"];
        let first = |k: &str| day[k].get(0).and_then(Value::as_f64);
        Some(Forecast {
            fetched_at: db::now(),
            lat,
            temp: cur["temperature_2m"].as_f64()?,
            code: cur["weather_code"].as_i64()?,
            precipitation: cur["precipitation"].as_f64().unwrap_or(0.0),
            today_min: first("temperature_2m_min")?,
            today_max: first("temperature_2m_max")?,
            today_code: first("weather_code")? as i64,
            rain_chance: first("precipitation_probability_max").unwrap_or(0.0) as i64,
            is_day: cur["is_day"].as_i64().is_none_or(|d| d != 0),
        })
    }

    fn outfit(&self) -> Option<Outfit> {
        match self.code {
            71..=77 | 85 | 86 => Some(Outfit::Snow),
            51..=67 | 80..=82 | 95..=99 => Some(Outfit::Rain),
            _ if self.precipitation > 0.1 => Some(Outfit::Rain),
            _ if self.temp < 8.0 => Some(Outfit::Cold),
            _ if self.temp >= 28.0 => Some(Outfit::Hot),
            0 | 1 if self.is_day => Some(Outfit::Sunny),
            _ => None,
        }
    }

    /// One line for Mochi's prompt.
    pub fn describe(&self, place: &str) -> String {
        format!(
            "Weather in {place}: now {}°C and {}; today {} to {}°C, {}, {}% chance of rain or snow.",
            degrees(self.temp),
            describe_code(self.code),
            degrees(self.today_min),
            degrees(self.today_max),
            describe_code(self.today_code),
            self.rain_chance
        )
    }
}

/// Whole degrees, without a "-0".
fn degrees(t: f64) -> i64 {
    t.round() as i64
}

fn describe_code(code: i64) -> &'static str {
    match code {
        0 => "clear",
        1 | 2 => "partly cloudy",
        3 => "overcast",
        45 | 48 => "foggy",
        51..=57 => "drizzle",
        61..=67 => "rain",
        71..=77 => "snow",
        80..=82 => "rain showers",
        85 | 86 => "snow showers",
        95..=99 => "thunderstorms",
        _ => "mixed",
    }
}

/// Without a fresh forecast: a scarf in winter, nothing special otherwise.
fn seasonal(month: u32, lat: f64) -> Option<Outfit> {
    let winter = if lat < 0.0 { matches!(month, 6..=8) } else { matches!(month, 12 | 1 | 2) };
    winter.then_some(Outfit::Cold)
}

/// What Mochi shows the Settings window.
#[derive(Clone, Serialize)]
pub struct WeatherStatus {
    pub outfit: Option<Outfit>,
    /// The latest forecast in words, if there is one.
    pub summary: Option<String>,
    pub fetched_at: Option<i64>,
    pub error: Option<String>,
}

#[derive(Default)]
struct Inner {
    forecast: Option<Forecast>,
    error: Option<String>,
}

pub struct Weather {
    inner: Mutex<Inner>,
    wake: Notify,
    /// A kind of weather shown from Settings for a minute, whatever the sky says.
    preview: Mutex<Option<(Outfit, Instant)>>,
}

impl Weather {
    /// Starts with the last saved forecast, so a restart offline still knows it.
    pub fn load(db: &Db) -> Weather {
        let forecast = db.get_state(STATE_KEY).and_then(|s| serde_json::from_str(&s).ok());
        Weather { inner: Mutex::new(Inner { forecast, error: None }), wake: Notify::new(), preview: Mutex::new(None) }
    }

    /// Checks again right away (the setting or city changed).
    pub fn refresh_now(&self) {
        self.wake.notify_one();
    }

    /// The forecast, if weather is on and it's recent enough to trust.
    pub fn fresh(&self, app: &AppHandle) -> Option<(Forecast, String)> {
        let settings = app.state::<SettingsStore>().get();
        let place = settings.place.filter(|_| settings.weather)?;
        let f = self.inner.lock().ok()?.forecast.clone()?;
        (db::now() - f.fetched_at < STALE_SECS && (f.lat - place.lat).abs() < 0.01).then_some((f, place.name))
    }

    pub fn outfit(&self, app: &AppHandle) -> Option<Outfit> {
        let preview = self.preview.lock().ok().and_then(|p| *p).filter(|(_, until)| Instant::now() < *until);
        if let Some((outfit, _)) = preview {
            return Some(outfit);
        }
        let settings = app.state::<SettingsStore>().get();
        if !settings.weather {
            return None;
        }
        match self.fresh(app) {
            Some((f, _)) => f.outfit(),
            None => seasonal(Local::now().month(), settings.place.map_or(1.0, |p| p.lat)),
        }
    }

    pub fn status(&self, app: &AppHandle) -> WeatherStatus {
        let fresh = self.fresh(app);
        WeatherStatus {
            outfit: self.outfit(app),
            summary: fresh.as_ref().map(|(f, place)| f.describe(place)),
            fetched_at: fresh.map(|(f, _)| f.fetched_at),
            error: self.inner.lock().ok().and_then(|i| i.error.clone()),
        }
    }

    /// Tells the pet window what to wear, the pet what weather it's in, and
    /// Settings what Mochi is wearing (a preview, then the real outfit again).
    fn publish(&self, app: &AppHandle) {
        let outfit = self.outfit(app);
        let _ = app.emit("outfit", outfit);
        let _ = app.state::<PetHandle>().tx.send(Cmd::Weather(outfit));
        let _ = app.emit("weather-changed", self.status(app));
    }

    /// Dresses Mochi for `outfit` for a minute and plays one of its weather
    /// moments, so you can see them without waiting for the weather.
    pub fn preview(&self, app: &AppHandle, outfit: Outfit) {
        if let Ok(mut p) = self.preview.lock() {
            *p = Some((outfit, Instant::now() + PREVIEW));
        }
        self.publish(app);
        let _ = app.state::<PetHandle>().tx.send(Cmd::WeatherMoment);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(PREVIEW + Duration::from_millis(200)).await;
            app.state::<Weather>().publish(&app);
        });
    }

    async fn update(&self, app: &AppHandle) -> bool {
        let settings = app.state::<SettingsStore>().get();
        let Some(place) = settings.place.filter(|_| settings.weather) else {
            return true;
        };
        let result = fetch(&place).await;
        let ok = result.is_ok();
        if let Ok(mut inner) = self.inner.lock() {
            match result {
                Ok(f) => {
                    if let Ok(json) = serde_json::to_string(&f) {
                        let _ = app.state::<Arc<Db>>().set_state(STATE_KEY, &json);
                    }
                    inner.forecast = Some(f);
                    inner.error = None;
                }
                Err(e) => inner.error = Some(e),
            }
        }
        ok
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("desktop-pet")
        .build()
        .map_err(|e| e.to_string())
}

async fn fetch(place: &Place) -> Result<Forecast, String> {
    let v: Value = client()?
        .get(FORECAST_URL)
        .query(&[
            ("latitude", format!("{:.2}", place.lat)),
            ("longitude", format!("{:.2}", place.lon)),
            ("current", "temperature_2m,weather_code,precipitation,is_day".into()),
            ("daily", "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max".into()),
            ("timezone", "auto".into()),
            ("forecast_days", "1".into()),
        ])
        .send()
        .await
        .map_err(|_| "Couldn't reach the weather service (offline?)".to_string())?
        .error_for_status()
        .map_err(|e| format!("The weather service said no: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Forecast::from_json(&v, place.lat).ok_or_else(|| "The weather service sent something unexpected".into())
}

/// Looks up a city by name: up to five matches, best first. The service only
/// matches a bare name, so "Sudbury, Ontario" searches "Sudbury" and uses
/// "Ontario" to pick among the results.
pub async fn find_place(query: &str, chinese: bool) -> Result<Vec<Place>, String> {
    let mut parts = query.split([',', '，']).map(str::trim).filter(|p| !p.is_empty());
    let Some(name) = parts.next() else {
        return Ok(Vec::new());
    };
    let hints: Vec<String> = parts.map(str::to_lowercase).collect();
    let client = client()?;
    let results = search(&client, name, chinese).await?;
    let mut chosen: Vec<Value> = results.iter().filter(|r| matches_hints(r, &hints)).cloned().collect();
    if chosen.is_empty() && !hints.is_empty() {
        // Some cities go by an official "Greater …" name (Greater Sudbury, Ontario).
        let greater = search(&client, &format!("Greater {name}"), chinese).await.unwrap_or_default();
        chosen = greater.into_iter().filter(|r| matches_hints(r, &hints)).collect();
    }
    // If the hints match nothing, show what the name alone found.
    if chosen.is_empty() {
        chosen = results;
    }
    chosen.truncate(5);
    Ok(label_places(&chosen))
}

/// Populated places (not airports, dams or parks) with this name.
async fn search(client: &reqwest::Client, name: &str, chinese: bool) -> Result<Vec<Value>, String> {
    let v: Value = client
        .get(PLACE_URL)
        .query(&[("name", name), ("count", "20"), ("language", if chinese { "zh" } else { "en" }), ("format", "json")])
        .send()
        .await
        .map_err(|_| "Couldn't reach the weather service (offline?)".to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["feature_code"].as_str().is_none_or(|c| c.starts_with("PPL")))
        .cloned()
        .collect())
}

/// "Sudbury, Ontario, Canada"; with the county too when two would read the same.
fn label_places(results: &[Value]) -> Vec<Place> {
    let label = |r: &Value, county: bool| {
        let keys: &[&str] = if county { &["name", "admin2", "admin1", "country"] } else { &["name", "admin1", "country"] };
        let mut parts: Vec<&str> = Vec::new();
        for p in keys.iter().filter_map(|k| r[*k].as_str()) {
            if !parts.contains(&p) {
                parts.push(p);
            }
        }
        parts.join(", ")
    };
    let short: Vec<String> = results.iter().map(|r| label(r, false)).collect();
    results
        .iter()
        .zip(&short)
        .filter_map(|(r, name)| {
            let twins = short.iter().filter(|s| *s == name).count() > 1;
            Some(Place {
                name: if twins { label(r, true) } else { name.clone() },
                lat: r["latitude"].as_f64()?,
                lon: r["longitude"].as_f64()?,
            })
        })
        .collect()
}

/// Whether every hint ("ontario", "canada", "on") names the result's region,
/// county or country.
fn matches_hints(r: &Value, hints: &[String]) -> bool {
    let fields: Vec<String> = ["admin1", "admin2", "admin3", "country", "country_code"]
        .iter()
        .filter_map(|k| r[*k].as_str())
        .map(str::to_lowercase)
        .collect();
    hints.iter().all(|h| fields.iter().any(|f| f == h || f.starts_with(h.as_str())))
}

/// Checks the weather about once an hour (or when settings change), and
/// tells the pet window what to wear.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let weather = app.state::<Weather>();
            let ok = weather.update(&app).await;
            weather.publish(&app);
            let wait = if ok { REFRESH } else { RETRY };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = weather.wake.notified() => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forecast(code: i64, temp: f64) -> Forecast {
        Forecast {
            fetched_at: 0,
            lat: 31.2,
            temp,
            code,
            precipitation: 0.0,
            today_min: temp - 3.0,
            today_max: temp + 3.0,
            today_code: code,
            rain_chance: 10,
            is_day: true,
        }
    }

    #[test]
    fn dresses_for_the_weather() {
        assert_eq!(forecast(61, 15.0).outfit(), Some(Outfit::Rain));
        assert_eq!(forecast(73, -2.0).outfit(), Some(Outfit::Snow));
        assert_eq!(forecast(1, 3.0).outfit(), Some(Outfit::Cold));
        assert_eq!(forecast(0, 31.0).outfit(), Some(Outfit::Hot));
        assert_eq!(forecast(2, 20.0).outfit(), None);
        assert_eq!(forecast(0, 20.0).outfit(), Some(Outfit::Sunny));
        assert_eq!(Forecast { is_day: false, ..forecast(0, 20.0) }.outfit(), None);
    }

    #[test]
    fn hints_pick_the_right_city() {
        let ontario: Value = serde_json::from_str(r#"{"admin1":"Ontario","country":"Canada","country_code":"CA"}"#).unwrap();
        let suffolk: Value = serde_json::from_str(r#"{"admin1":"England","admin2":"Suffolk","country":"United Kingdom","country_code":"GB"}"#).unwrap();
        let hints = |s: &[&str]| s.iter().map(|h| h.to_string()).collect::<Vec<_>>();
        assert!(matches_hints(&ontario, &hints(&["ontario"])));
        assert!(matches_hints(&ontario, &hints(&["on", "canada"])));
        assert!(matches_hints(&ontario, &hints(&["ca"])));
        assert!(!matches_hints(&suffolk, &hints(&["ontario"])));
        assert!(matches_hints(&suffolk, &hints(&[])));
    }

    #[test]
    fn same_named_places_get_their_county() {
        let rs: Vec<Value> = serde_json::from_str(
            r#"[{"name":"Sudbury","admin1":"England","admin2":"Suffolk","country":"United Kingdom","latitude":52.0,"longitude":0.7},
                {"name":"Sudbury","admin1":"England","admin2":"Derbyshire","country":"United Kingdom","latitude":52.9,"longitude":-1.7},
                {"name":"Sudbury","admin1":"Vermont","admin2":"Rutland","country":"United States","latitude":43.8,"longitude":-73.2}]"#,
        )
        .unwrap();
        let names: Vec<String> = label_places(&rs).into_iter().map(|p| p.name).collect();
        assert_eq!(names, [
            "Sudbury, Suffolk, England, United Kingdom",
            "Sudbury, Derbyshire, England, United Kingdom",
            "Sudbury, Vermont, United States"
        ]);
    }

    #[test]
    fn winter_depends_on_the_hemisphere() {
        assert_eq!(seasonal(1, 31.2), Some(Outfit::Cold));
        assert_eq!(seasonal(7, 31.2), None);
        assert_eq!(seasonal(7, -33.9), Some(Outfit::Cold));
    }

    /// Talks to the real service. cargo test live_weather -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_weather() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let places = rt.block_on(find_place("Sudbury, Ontario", false)).unwrap();
        println!("{places:?}");
        let f = rt.block_on(fetch(&places[0])).unwrap();
        println!("{} -> {:?}", f.describe(&places[0].name), f.outfit());
    }

    #[test]
    fn reads_an_open_meteo_reply() {
        let v: Value = serde_json::from_str(
            r#"{"current":{"temperature_2m":6.4,"weather_code":61,"precipitation":0.3},
                "daily":{"weather_code":[63],"temperature_2m_max":[9.1],"temperature_2m_min":[4.0],"precipitation_probability_max":[80]}}"#,
        )
        .unwrap();
        let f = Forecast::from_json(&v, 31.2).unwrap();
        assert_eq!((f.code, f.today_code, f.rain_chance), (61, 63, 80));
        assert_eq!(f.outfit(), Some(Outfit::Rain));
        assert!(f.describe("Shanghai").contains("80% chance of rain or snow"));
    }
}
