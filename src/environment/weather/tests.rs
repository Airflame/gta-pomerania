use super::*;
use crate::render::MAX_PRECIPITATION_PARTICLES;
use macroquad::math::Vec3;

fn calendar(month: u32, day: u32) -> Calendar {
    let mut calendar = Calendar { day: 0.0, running: false };
    calendar.set_date(month, day);
    calendar
}

/// Runs the weather for `minutes` of game time in one-minute steps.
fn run(weather: &mut Weather, calendar: &Calendar, minutes: usize) {
    for _ in 0..minutes {
        weather.update(1.0, 1.0, calendar, 13.0);
    }
}

#[test]
fn names_parse_back() {
    for kind in WeatherKind::ALL {
        assert_eq!(WeatherKind::parse(kind.name()), Some(kind));
    }
    assert_eq!(WeatherKind::parse("STORM"), Some(WeatherKind::Storm));
    assert_eq!(WeatherKind::parse("hail"), None);
}

#[test]
fn rain_wets_the_streets_and_they_dry_afterwards() {
    let summer = calendar(7, 10);
    let mut weather = Weather::new(Some(WeatherKind::Clear), &summer, 13.0, 7);
    assert!(weather.wetness < 0.1 && weather.precipitation == 0.0);
    weather.hold(Some(WeatherKind::Rain));
    run(&mut weather, &summer, 30);
    assert!(weather.precipitation > 0.6 && weather.wetness > 0.95, "precipitation {} wetness {}", weather.precipitation, weather.wetness);
    assert!(weather.traction() < 0.85);
    weather.hold(Some(WeatherKind::Clear));
    run(&mut weather, &summer, 30);
    assert!(weather.precipitation < 0.05 && weather.wetness > 0.3, "it should still be wet: {}", weather.wetness);
    run(&mut weather, &summer, 300);
    assert!(weather.wetness < 0.1, "it should have dried: {}", weather.wetness);
}

#[test]
fn snow_lies_and_melts_in_the_warmth() {
    let summer = calendar(7, 10);
    let mut weather = Weather::new(Some(WeatherKind::Clear), &summer, 13.0, 3);
    assert_eq!(weather.snow_cover, 0.0);
    weather.hold(Some(WeatherKind::Snow));
    run(&mut weather, &summer, 90);
    assert!(weather.snow_cover > 0.9 && weather.temperature < 0.0, "snow {} at {} C", weather.snow_cover, weather.temperature);
    assert!(weather.traction() < 0.6);
    weather.hold(Some(WeatherKind::Clear));
    run(&mut weather, &summer, 120);
    assert!(weather.snow_cover < 0.05, "a summer day melts it: {}", weather.snow_cover);
}

#[test]
fn winter_starts_white_and_frozen_and_summer_does_not() {
    let weather = Weather::new(Some(WeatherKind::Snow), &calendar(1, 20), 13.0, 1);
    assert!(weather.snow_cover > 0.5 && weather.lake_ice > 0.3, "snow {} ice {}", weather.snow_cover, weather.lake_ice);
    let weather = Weather::new(Some(WeatherKind::Clear), &calendar(7, 20), 13.0, 1);
    assert!(weather.snow_cover == 0.0 && weather.lake_ice == 0.0);
    assert!(weather.temperature > 15.0, "{}", weather.temperature);
}

#[test]
fn left_alone_it_changes_with_the_season() {
    for (month, snow_expected) in [(1, true), (7, false)] {
        let calendar = calendar(month, 15);
        let mut weather = Weather::new(None, &calendar, 12.0, 11);
        let mut seen = Vec::new();
        for _ in 0..20_000 {
            let before = weather.kind;
            weather.update(1.0, 0.0, &calendar, 12.0);
            if weather.kind != before {
                // never straight from a clear sky or fog into rain or snow
                assert!(!(weather.kind.falls() && matches!(before, WeatherKind::Clear | WeatherKind::Fog)), "{before:?} -> {:?}", weather.kind);
            }
            seen.push(weather.kind);
        }
        let kinds = WeatherKind::ALL.iter().filter(|kind| seen.contains(kind)).count();
        assert!(kinds >= 4, "month {month}: only {kinds} kinds of weather");
        assert_eq!(seen.contains(&WeatherKind::Snow), snow_expected, "month {month}");
        assert_eq!(seen.contains(&WeatherKind::Storm), !snow_expected, "month {month}");
    }
}

#[test]
fn held_weather_stays() {
    let calendar = calendar(4, 1);
    let mut weather = Weather::new(Some(WeatherKind::Fog), &calendar, 6.0, 5);
    for _ in 0..2000 {
        weather.update(1.0, 0.0, &calendar, 6.0);
    }
    assert_eq!(weather.kind, WeatherKind::Fog);
    assert!(weather.visibility() < 0.3);
}

#[test]
fn thunderstorms_flash() {
    let calendar = calendar(7, 1);
    let mut weather = Weather::new(Some(WeatherKind::Storm), &calendar, 15.0, 9);
    let mut brightest = 0.0f32;
    for _ in 0..2000 {
        weather.update(0.0, 0.02, &calendar, 15.0);
        brightest = brightest.max(weather.flash());
    }
    assert!(brightest > 0.9);
    let calm = Weather::new(Some(WeatherKind::Clear), &calendar, 15.0, 9);
    assert!(calm.flash() < 1e-3);
}

#[test]
fn the_particles_stay_in_their_box_as_the_camera_moves() {
    let calendar = calendar(1, 1);
    let mut weather = Weather::new(Some(WeatherKind::Snow), &calendar, 15.0, 2);
    let environment = daynight::sky(15.0, calendar.declination()).1;
    for step in 0..50 {
        weather.update(0.0, 0.1, &calendar, 15.0);
        let camera = Vec3::new(9000.0 + step as f32 * 37.3, 40.0, -3000.0);
        for precipitation in weather.precipitation(camera, Vec3::ZERO, &environment, 0.0) {
            assert!(precipitation.shift.iter().all(|fraction| (0.0..=1.0).contains(fraction)));
            assert!(precipitation.count <= MAX_PRECIPITATION_PARTICLES);
        }
    }
}

/// Weather saved and loaded again changes on as it would have, spell after spell.
#[test]
fn saved_weather_goes_on_as_before() {
    let summer = calendar(7, 10);
    let mut weather = Weather::new(None, &summer, 13.0, 7);
    run(&mut weather, &summer, 100);
    let mut loaded: Weather = serde_json::from_str(&serde_json::to_string(&weather).unwrap()).unwrap();
    for _ in 0..24 {
        run(&mut weather, &summer, 60);
        run(&mut loaded, &summer, 60);
        assert_eq!((loaded.kind, loaded.cloud_cover, loaded.wetness, loaded.wind), (weather.kind, weather.cloud_cover, weather.wetness, weather.wind));
    }
}
