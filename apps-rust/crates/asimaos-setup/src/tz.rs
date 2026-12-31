//! Time-zone data without an external crate: the places from tzdata's `zone.tab` and the current
//! UTC offset read from each zone's TZif file (the same source glibc and Qt read).

use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct Zone {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub keywords: String,
}

const ISO_COUNTRIES: &str = "/usr/share/iso-codes/json/iso_3166-1.json";
const ZONE_TAB: &str = "/usr/share/zoneinfo/zone.tab";
const ZONEINFO: &str = "/usr/share/zoneinfo";

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Country code → (English name, native name) from iso-codes, if present.
fn countries() -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    let Some(text) = read(ISO_COUNTRIES) else {
        return out;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return out;
    };
    for item in json["3166-1"].as_array().into_iter().flatten() {
        let code = item["alpha_2"].as_str().unwrap_or("");
        let name = item["name"].as_str().unwrap_or("");
        let common = item["common_name"].as_str().unwrap_or(name);
        let native = item["official_name"].as_str().unwrap_or(common);
        if !code.is_empty() {
            out.insert(code.to_string(), (common.to_string(), native.to_string()));
        }
    }
    out
}

/// The UTC offset in minutes right now, parsed from a TZif file (version 1 header is enough for
/// the current offset: type 0 is UTC; the transition table gives the latest type in use).
pub fn offset_minutes(id: &str) -> Option<i32> {
    let tz = format!("{ZONEINFO}/{id}");
    let data = std::fs::read(&tz).ok()?;
    // Local time zone on this computer may differ; use UTC now from /proc? We take system clock.
    let now = unix_now();
    tzif_offset(&data, now)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn be32(b: &[u8], at: usize) -> i64 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as i64
}

fn tzif_offset(data: &[u8], now: i64) -> Option<i32> {
    if data.len() < 44 || &data[0..4] != b"TZif" {
        return None;
    }
    let version = data[4];
    let isutcnt = be32(data, 20) as usize;
    let isstdcnt = be32(data, 24) as usize;
    let leapcnt = be32(data, 28) as usize;
    let timecnt = be32(data, 32) as usize;
    let typecnt = be32(data, 36) as usize;
    let charcnt = be32(data, 40) as usize;
    let mut pos = 44usize;
    let v1_trans = timecnt * 4;
    let v1_types = timecnt;
    let v1_ttinfo = typecnt * 6;
    pos += v1_trans + v1_types + v1_ttinfo + charcnt + leapcnt * 8 + isstdcnt + isutcnt;
    if version >= b'2' && data.len() > pos + 44 {
        // Second block (64-bit), starting with another "TZif".
        let b = &data[pos..];
        if &b[0..4] != b"TZif" {
            return None;
        }
        let timecnt = be32(b, 32) as usize;
        let typecnt = be32(b, 36) as usize;
        let trans_start = 44;
        let types_start = trans_start + timecnt * 8;
        let ttinfo_start = types_start + timecnt;
        if b.len() < ttinfo_start + typecnt * 6 {
            return None;
        }
        let mut idx = 0usize;
        for i in 0..timecnt {
            let t = i64::from_be_bytes(
                b[trans_start + i * 8..trans_start + i * 8 + 8]
                    .try_into()
                    .ok()?,
            );
            if t <= now {
                idx = b[types_start + i] as usize;
            } else {
                break;
            }
        }
        if idx >= typecnt {
            idx = 0;
        }
        let off = be32(b, ttinfo_start + idx * 6) as i32;
        return Some(off / 60);
    }
    // Version 1 only.
    let trans_start = 44;
    let types_start = trans_start + timecnt * 4;
    let ttinfo_start = types_start + timecnt;
    let mut idx = 0usize;
    for i in 0..timecnt {
        let t = be32(data, trans_start + i * 4);
        if t <= now {
            idx = data[types_start + i] as usize;
        } else {
            break;
        }
    }
    if idx >= typecnt {
        idx = 0;
    }
    let off = be32(data, ttinfo_start + idx * 6) as i32;
    Some(off / 60)
}

pub fn utc_text(offset: i32) -> String {
    let sign = if offset < 0 { '−' } else { '+' };
    let minutes = offset.abs();
    format!("UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Every place in `zone.tab`, sorted by city, with UTC as the first entry.
pub fn zones() -> Vec<Zone> {
    let names = countries();
    let Some(text) = read(ZONE_TAB) else {
        return vec![utc_zone()];
    };
    let mut first: HashMap<String, String> = HashMap::new();
    let mut count: HashMap<String, usize> = HashMap::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 3 {
            continue;
        }
        let id = f[2].trim();
        if id.is_empty() || !std::path::Path::new(&format!("{ZONEINFO}/{id}")).is_file() {
            continue;
        }
        rows.push(f.iter().map(|s| s.to_string()).collect());
        first
            .entry(f[0].to_string())
            .or_insert_with(|| id.to_string());
        *count.entry(f[0].to_string()).or_default() += 1;
    }
    let mut list: Vec<Zone> = Vec::new();
    for f in rows {
        let country_code = &f[0];
        let id = &f[2];
        let area = f.get(3).cloned().unwrap_or_default();
        let city = id.rsplit('/').next().unwrap_or(id).replace('_', " ");
        let (name, native) = names
            .get(country_code)
            .cloned()
            .unwrap_or_else(|| (country_code.clone(), country_code.clone()));
        let where_ = if count.get(country_code).copied().unwrap_or(0) > 1 && !area.is_empty() {
            format!("{name} · {area}")
        } else {
            name
        };
        let offset = offset_minutes(id).unwrap_or(0);
        let prefix = id.split('/').next().unwrap_or("").to_string();
        list.push(Zone {
            id: id.clone(),
            title: city,
            subtitle: format!("{where_} · {}", utc_text(offset)),
            keywords: format!("{native} {country_code} {prefix}"),
        });
    }
    list.sort_by_key(|a| a.title.to_lowercase());
    let mut out = vec![utc_zone()];
    out.extend(list);
    out
}

pub fn utc_zone() -> Zone {
    Zone {
        id: "UTC".into(),
        title: "UTC".into(),
        subtitle: "Coordinated Universal Time".into(),
        keywords: "UTC".into(),
    }
}

/// The local time in a zone as HH:MM (from the zone's current offset).
pub fn local_time(id: &str) -> String {
    let offset = offset_minutes(id).unwrap_or(0) as i64;
    let secs = (unix_now() + offset * 60).rem_euclid(86_400);
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

/// A zone's main zone by country code (first in zone.tab), or UTC.
pub fn first_for_country(code: &str) -> String {
    let Some(text) = read(ZONE_TAB) else {
        return "UTC".into();
    };
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.first()
            .map(|c| c.eq_ignore_ascii_case(code))
            .unwrap_or(false)
            && f.len() >= 3
        {
            return f[2].to_string();
        }
    }
    "UTC".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_come_from_tzif() {
        // These exist on any Linux with tzdata; UTC is always 0.
        assert_eq!(offset_minutes("UTC"), Some(0));
        if std::path::Path::new("/usr/share/zoneinfo/Asia/Kolkata").is_file() {
            assert_eq!(offset_minutes("Asia/Kolkata"), Some(330));
        }
        assert!(utc_text(330).starts_with("UTC+05:30"));
        assert!(local_time("UTC").len() == 5);
    }
}
