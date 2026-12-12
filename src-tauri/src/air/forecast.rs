//! Historical air forecast. The reporting unit is one original owner's player-game;
//! repeated sorties of the same type/loadout count once for occurrence, individually for quantity.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use super::lineup::{Country, Lineup};
use bax_core::{MatchId, PlayerId};
use serde::{Deserialize, Serialize};

const OPENING_SECS: i64 = 60;
// First locally verified 1.3.0 match (the catalog's compatibility window, Unix milliseconds).
const SINCE: i64 = 1_796_176_119_000;
const DEPTH: usize = 15;
const BACKGROUND: u32 = 256;
const ARM: u8 = 1;
const R37: u8 = 2;
const AIM174: u8 = 4;
const GROUND: u8 = 8;
const AA: u8 = 16;
const OSPREY: u8 = 32;
const TRANSPORT: u8 = 64;
// Opening / later fixed-wing remain independent from opening rotorcraft.
const HELIS: usize = 2;

#[derive(Deserialize)]
struct Slot {
    default: Option<i64>,
    choices: BTreeMap<i64, Vec<i64>>,
}
#[derive(Deserialize)]
struct Plane {
    name: String,
    image: String,
    fixed: Vec<i64>,
    slots: Vec<Slot>,
    mounts: BTreeMap<i64, Mount>,
    helicopter: Option<Helicopter>,
    #[serde(default)]
    replaces: BTreeMap<i64, i64>,
}
#[derive(Deserialize)]
struct Helicopter {
    osprey: bool,
    attack: bool,
    seats: u32,
}
fn planes() -> &'static BTreeMap<i64, Plane> {
    static TABLE: OnceLock<BTreeMap<i64, Plane>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("forecast-catalog.json"))
            .expect("BA-Units forecast catalog")
    })
}
type Mount = (u8, u32, Vec<(u8, String, u32)>);
// Price and weapons refer to the same observed configuration.
// A canonical display kit includes quantities. A price change alone is not a new kit.
type Key = (i64, u8, Vec<String>);
impl Plane {
    fn loadout(&self, options: &[i64]) -> (u8, u32, Vec<String>) {
        let mut mounts = self.fixed.clone();
        for s in &self.slots {
            if let Some(ids) = options
                .iter()
                .find_map(|id| s.choices.get(id))
                .or_else(|| s.default.and_then(|id| s.choices.get(&id)))
            {
                mounts.extend(ids);
            }
        }
        let (mut flags, mut bombs, mut labels) = (0, 0, BTreeMap::new());
        for (f, n, names) in mounts.iter().filter_map(|t| self.mounts.get(t)) {
            flags |= *f;
            bombs += n;
            for (role, name, amount) in names {
                // Put the primary mission's weapons first; preserve every selected hardpoint.
                let order = match *role {
                    ARM => 0,
                    R37 | AIM174 => 1,
                    GROUND => 2,
                    AA => 3,
                    _ => 4, // guns
                };
                *labels.entry((order, name.as_str())).or_insert(0u32) += amount;
            }
        }
        let kind = if let Some(h) = &self.helicopter {
            if h.osprey {
                OSPREY
            } else if h.attack && flags & AA != 0 {
                AA
            } else if h.seats > 0 {
                TRANSPORT
            } else {
                0
            }
        } else if flags & ARM != 0 {
            ARM
        } else if flags & GROUND != 0 {
            GROUND
        } else if flags & (R37 | AIM174) == 0 {
            flags & AA
        } else {
            0
        };
        (
            kind | (flags & (R37 | AIM174)),
            bombs,
            labels
                .into_iter()
                .map(|((_, name), n)| format!("{n}× {name}"))
                .collect(),
        )
    }
}
fn tier(f: u8) -> u8 {
    if f & ARM != 0 {
        0
    } else if f & (GROUND | R37 | AIM174) != 0 {
        1
    } else {
        2
    }
}
fn phase_rank(phase: usize, role: u8) -> u8 {
    match phase {
        HELIS => match role {
            OSPREY => 0,
            AA => 1,
            TRANSPORT => 2,
            _ => 3,
        },
        1 => tier(role),
        _ => 0,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub unit_id: i64,
    pub name: String,
    pub image: String,
    pub role: u8,
    pub percent: u8,
    pub games: u32,
    pub players: u32,
    pub weapons: Vec<String>,
    pub cost: Option<i64>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub match_key: String,
    pub lineup: Lineup,
    pub revision: u32,
    pub opening: Vec<Candidate>,
    pub opening_helicopters: Vec<Candidate>,
    pub later: Vec<Candidate>,
    pub opening_count: Option<[u32; 2]>,
    pub opening_helicopter_count: Option<[u32; 2]>,
    pub nukes: Option<[u32; 2]>,
    pub covered: usize,
    pub opponents: usize,
    pub player_games: usize,
    pub background_games: usize,
}

#[derive(Debug, Default)]
struct PlayerGame {
    country: Option<Country>,
    seen: [BTreeMap<Key, Option<i64>>; 3],
    opening: u32,
    opening_helis: u32,
    nukes: u32,
}
impl PlayerGame {
    fn observe(&mut self, phase: usize, key: Key, cost: Option<i64>) {
        let price = self.seen[phase].entry(key).or_default();
        if price.is_none() {
            *price = cost;
        }
    }
}

#[derive(Debug)]
struct Game {
    end: i64,
    players: BTreeMap<u64, PlayerGame>,
}
#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "matchInfo")]
    info: Info,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Info {
    start_time: i64,
    end_time: i64,
    data: BTreeMap<u64, Player>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Player {
    #[serde(default)]
    team_id: u8,
    unit_data: BTreeMap<String, Unit>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Unit {
    id: Option<i64>,
    cost: Option<serde_json::Value>,
    spawn_time: Option<i64>,
    #[serde(default)]
    option_ids: Vec<i64>,
}
impl Unit {
    fn aircraft(&self) -> Option<(i64, &'static Plane)> {
        let uid = self.id?;
        let base = planes().get(&uid)?;
        // Ka-226's cargo option replaces the airframe and drops all passenger seats.
        match self.option_ids.iter().find_map(|o| base.replaces.get(o)) {
            Some(&variant) => Some((variant, planes().get(&variant)?)),
            None => Some((uid, base)),
        }
    }
}
fn observed_country(ids: impl IntoIterator<Item = i64>) -> Option<Country> {
    static UNITS: OnceLock<BTreeMap<i64, u8>> = OnceLock::new();
    let catalog = UNITS.get_or_init(|| {
        serde_json::from_str(include_str!("unit-countries.json")).expect("unit countries")
    });
    let mut countries = ids.into_iter().filter_map(|id| match catalog.get(&id) {
        Some(1) => Some(Country::Ru),
        Some(2) => Some(Country::Us),
        _ => None,
    });
    let first = countries.next()?;
    countries.all(|c| c == first).then_some(first)
}

fn parse(raw: &str) -> Option<Game> {
    let i = serde_json::from_str::<Envelope>(raw).ok()?.info;
    if i.start_time <= 0
        || i.end_time - i.start_time < OPENING_SECS
        || i.data.len() != 10
        || (0..=1).any(|t| i.data.values().filter(|p| p.team_id == t).count() != 5)
    {
        return None;
    }
    let mut players = BTreeMap::new();
    for (id, p) in i.data {
        if !p
            .unit_data
            .values()
            .any(|u| u.spawn_time.is_some_and(|t| t > 0))
        {
            return None;
        }
        let mut game = PlayerGame {
            country: observed_country(
                p.unit_data
                    .values()
                    .filter(|u| u.spawn_time.is_some_and(|t| t > 0))
                    .filter_map(|u| u.id),
            ),
            ..Default::default()
        };
        for u in p.unit_data.values() {
            let Some((uid, plane)) = u.aircraft() else {
                continue;
            };
            if plane.helicopter.is_some() {
                let Some(t) = u.spawn_time else { continue };
                if !(i.start_time..=i.start_time + OPENING_SECS).contains(&t) {
                    continue;
                }
                let (role, _, labels) = plane.loadout(&u.option_ids);
                game.opening_helis += 1;
                game.observe(
                    HELIS,
                    (uid, role, labels),
                    bax_core::loadout::recorded_cost(u.cost.as_ref()),
                );
                continue;
            }
            let ts = u.spawn_time.filter(|t| *t > 0)?;
            let late = usize::from(ts - i.start_time > OPENING_SECS);
            if late == 0 {
                game.opening += 1;
            }
            let (flags, n, labels) = plane.loadout(&u.option_ids);
            game.nukes += n;
            if n == 0 {
                let cost = bax_core::loadout::recorded_cost(u.cost.as_ref())
                    .or_else(|| super::model::loadout(uid, &u.option_ids).map(|kit| kit.cost));
                game.observe(late, (uid, flags, labels), cost);
            }
        }
        players.insert(id, game);
    }
    Some(Game {
        end: i.end_time,
        players,
    })
}

fn candidates(hist: &[Vec<&PlayerGame>], pool: &[&PlayerGame], phase: usize) -> Vec<Candidate> {
    let mut bg = BTreeMap::<&Key, usize>::new();
    for p in pool {
        for key in p.seen[phase].keys() {
            *bg.entry(key).or_default() += 1;
        }
    }
    let keys: BTreeSet<_> = hist
        .iter()
        .flatten()
        .flat_map(|p| p.seen[phase].keys())
        .collect();
    let mut rows = Vec::new();
    for key in keys {
        let prior = bg.get(key).copied().unwrap_or(0) as f64 / pool.len().max(1) as f64;
        let (mut none, mut games, mut players) = (1., 0, 0);
        let mut prices = BTreeMap::<i64, u32>::new();
        for h in hist {
            let mut hits = 0;
            for p in h {
                if let Some(price) = p.seen[phase].get(key) {
                    hits += 1;
                    if let Some(cost) = price {
                        *prices.entry(*cost).or_default() += 1;
                    }
                }
            }
            none *= 1. - (f64::from(hits) + 2. * prior) / (h.len() as f64 + 2.);
            games += hits;
            players += u32::from(hits > 0);
        }
        let prob = 1. - none;
        if prob < 0.075 {
            continue;
        }
        let pl = &planes()[&key.0];
        let row = Candidate {
            unit_id: key.0,
            name: pl.name.clone(),
            image: pl.image.clone(),
            role: key.1,
            percent: ((prob * 20.).round() as u8) * 5,
            games,
            players,
            weapons: key.2.clone(),
            cost: prices
                .into_iter()
                .max_by_key(|(_, count)| *count)
                .map(|(cost, _)| cost),
        };
        rows.push((row, prob));
    }
    rows.sort_by(|(a, p), (b, q)| {
        phase_rank(phase, a.role)
            .cmp(&phase_rank(phase, b.role))
            .then_with(|| q.total_cmp(p))
            .then(a.unit_id.cmp(&b.unit_id))
    });
    rows.into_iter().map(|(r, _)| r).collect()
}
fn range(
    hist: &[Vec<&PlayerGame>],
    pool: &[&PlayerGame],
    get: fn(&PlayerGame) -> u32,
) -> Option<[u32; 2]> {
    if pool.is_empty() || hist.iter().all(Vec::is_empty) {
        return None;
    }
    let mut base = BTreeMap::<u32, f64>::new();
    for p in pool {
        *base.entry(get(p)).or_default() += 2. / pool.len() as f64
    }
    let mut total = BTreeMap::from([(0u32, 1.)]);
    for h in hist {
        let mut freq = base.clone();
        for p in h {
            *freq.entry(get(p)).or_default() += 1.
        }
        let mut next = BTreeMap::<u32, f64>::new();
        for (a, p) in &total {
            for (b, q) in &freq {
                *next.entry(a + b).or_default() += p * q / (h.len() as f64 + 2.)
            }
        }
        total = next;
    }
    let quant = |q: f64| {
        let mut cum = 0.;
        total
            .iter()
            .find_map(|(&x, &v)| {
                cum += v;
                (cum + 1e-12 >= q).then_some(x)
            })
            .unwrap_or(0)
    };
    Some([quant(0.15), quant(0.85)])
}
/// Cache compact observations (including rejected reports), never the raw JSON. A new stamp
/// invalidates a replaced report; trimming keeps the cache bounded across matches.
#[derive(Debug, Default)]
pub struct History(BTreeMap<u64, (i64, Option<Game>)>);
impl History {
    pub fn forecast(
        &mut self,
        store: &bax_store::Store,
        key: &str,
        mid: MatchId,
        before: i64,
        enemies: &[PlayerId],
        country: Option<Country>,
    ) -> bax_store::Result<Forecast> {
        let pool_keys = store.air_history_keys(None, SINCE, before, mid, BACKGROUND)?;
        let personal = enemies
            .iter()
            .map(|&p| {
                store.air_history_keys(
                    Some(p),
                    SINCE,
                    before,
                    mid,
                    if country.is_some() {
                        (DEPTH * 4) as u32
                    } else {
                        (DEPTH + 5) as u32
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let needed: BTreeMap<_, _> = pool_keys
            .iter()
            .chain(personal.iter().flatten())
            .map(|(m, t)| (m.0, *t))
            .collect();
        self.0.retain(|id, _| needed.contains_key(id));
        for (id, stamp) in needed {
            if self.0.get(&id).is_none_or(|(s, _)| *s != stamp) {
                let g = store.report(MatchId(id))?.and_then(|r| parse(&r.raw));
                self.0.insert(id, (stamp, g));
            }
        }
        let game = |id: MatchId| {
            self.0
                .get(&id.0)?
                .1
                .as_ref()
                .filter(|g| g.end <= (before / 1000))
        };
        let hist: Vec<Vec<_>> = enemies
            .iter()
            .zip(&personal)
            .map(|(p, ids)| {
                ids.iter()
                    .filter_map(|(id, _)| game(*id)?.players.get(&p.get()))
                    .filter(|g| country.is_none() || g.country == country)
                    .take(DEPTH)
                    .collect()
            })
            .collect();
        let games: Vec<_> = pool_keys.iter().filter_map(|(id, _)| game(*id)).collect();
        let pool = games
            .iter()
            .flat_map(|g| g.players.values())
            .filter(|p| country.is_none() || p.country == country)
            .collect::<Vec<_>>();
        Ok(Forecast {
            match_key: key.into(),
            lineup: Lineup::default(),
            revision: 0,
            opening: candidates(&hist, &pool, 0),
            opening_helicopters: candidates(&hist, &pool, HELIS),
            later: candidates(&hist, &pool, 1),
            opening_count: range(&hist, &pool, |p| p.opening),
            opening_helicopter_count: range(&hist, &pool, |p| p.opening_helis),
            nukes: range(&hist, &pool, |p| p.nukes),
            covered: hist.iter().filter(|h| !h.is_empty()).count(),
            opponents: hist.len(),
            player_games: hist.iter().map(Vec::len).sum(),
            background_games: games.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn opening_helis_use_selected_weapons_capacity_and_do_not_change_fixed_wing() {
        let start = 100;
        let units = json!({
            "jet":{"Id":297,"SpawnTime":100},
            "osprey":{"Id":259,"SpawnTime":160},
            "aa":{"Id":46,"SpawnTime":109,"OptionIds":[208,210,212]},
            "aa2":{"Id":46,"SpawnTime":120,"OptionIds":[208,210,212]},
            "troops":{"Id":263,"SpawnTime":119,"OptionIds":[667,675,1669]},
            "cargo":{"Id":258,"SpawnTime":113,"OptionIds":[3028]},
            "scout":{"Id":267,"SpawnTime":115,"OptionIds":[685,689]},
            "before":{"Id":80,"SpawnTime":99},
            "late":{"Id":80,"SpawnTime":161}
        });
        let mut data: BTreeMap<_, _> = (1..=10)
            .map(|p| {
                (
                    p.to_string(),
                    json!({"TeamId":(p-1)/5, "UnitData":{"x":{"Id":1,"SpawnTime":100}}}),
                )
            })
            .collect();
        data.get_mut("1").expect("player 1 fixture")["UnitData"] = units.clone();
        data.get_mut("2").expect("player 2 fixture")["TransferredUnits"] = units;
        let raw = json!({"matchInfo":{"StartTime":start,"EndTime":600,"Data":data}});
        let mut db = bax_store::Store::open_in_memory().expect("open test store");
        let at = bax_core::Timestamp(SINCE + 1000);
        db.save_report(
            MatchId(1),
            &raw.to_string(),
            bax_store::ReportMeta {
                start_time: Some(at),
                ..Default::default()
            },
            at.plus_millis(1000),
        )
        .expect("save report");
        let mut history = History::default();
        let mut predict = |players: &[PlayerId], country| {
            serde_json::to_value(
                history
                    .forecast(&db, "test", MatchId(2), SINCE + 10000, players, country)
                    .expect("compute forecast"),
            )
            .expect("serialize forecast")
        };
        let forecast = predict(&[PlayerId(1)], None);
        assert_eq!(forecast["openingCount"], json!([0, 1]));
        assert_eq!(forecast["openingHelicopterCount"], json!([0, 6]));
        assert_eq!(
            forecast["opening"].as_array().expect("opening units").len(),
            1
        );
        assert_eq!(forecast["later"], json!([]));
        let rows = forecast["openingHelicopters"]
            .as_array()
            .expect("opening helicopter list");
        assert_eq!(
            rows.iter()
                .map(|r| r["unitId"].as_i64().expect("unit ID"))
                .collect::<Vec<_>>(),
            [259, 46, 263, 267, 611]
        );
        assert_eq!(rows[1]["games"], 1);
        assert!(
            rows[1]["weapons"]
                .as_array()
                .expect("unit weapons")
                .contains(&json!("4× Verba"))
        );
        assert!(
            rows[3]["weapons"]
                .as_array()
                .expect("unit weapons")
                .contains(&json!("4× FIM-92K Stinger"))
        );
        assert_eq!(
            predict(&[PlayerId(2)], None)["openingHelicopters"],
            json!([])
        );
        // Player 1 has both countries' units; a manual enemy country drops that player-game.
        assert_eq!(
            predict(&[PlayerId(1)], Some(Country::Ru))["openingHelicopters"],
            json!([])
        );
    }

    #[test]
    fn country_evidence_uses_ground_only_games_and_rejects_mixed_evidence() {
        assert_eq!(observed_country([297, 286]), Some(Country::Us));
        assert_eq!(observed_country([1]), Some(Country::Ru));
        assert_eq!(observed_country([1, 297]), None);
        assert_eq!(observed_country([999999]), None);
    }

    #[test]
    fn country_refresh_recomputes_history_ranges_and_restores_automatic() {
        use bax_core::Timestamp;
        let mut db = bax_store::Store::open_in_memory().expect("open test store");
        for (idx, unit) in [297, 315, 1].into_iter().enumerate() {
            let at = Timestamp(SINCE + (idx as i64 + 1) * 1_000_000);
            let start = at.as_millis() / 1000;
            let players: BTreeMap<_, _> = (1..=10)
                .map(|p| {
                    let mut units = json!({"a":{"Id":unit,"SpawnTime":start+10}});
                    if idx < 2 {
                        let helicopter = [80, 105][idx];
                        units["h"] = json!({"Id":helicopter,"SpawnTime":start+60});
                    }
                    (
                        p.to_string(),
                        json!({
                            "TeamId":(p-1)/5,"UnitData":units
                        }),
                    )
                })
                .collect();
            db.save_report(
                MatchId(idx as u64 + 1),
                &json!({"matchInfo":{
                "StartTime":start,"EndTime":start+300,"Data":players}})
                .to_string(),
                bax_store::ReportMeta {
                    start_time: Some(at),
                    ..Default::default()
                },
                at.plus_millis(400_000),
            )
            .expect("save report");
        }
        let mut h = History::default();
        let mut run = |country| {
            h.forecast(
                &db,
                "live",
                MatchId(20),
                SINCE + 5_000_000,
                &[PlayerId(1)],
                country,
            )
            .expect("compute forecast")
        };
        let baseline = run(None);
        assert_eq!((baseline.player_games, baseline.opening.len()), (3, 2));
        let ru = run(Some(Country::Ru));
        assert_eq!(ru.player_games, 2); // includes the ground-only game
        assert_eq!(
            ru.opening.iter().map(|r| r.unit_id).collect::<Vec<_>>(),
            [315]
        );
        assert_eq!(ru.opening_count, Some([0, 1]));
        assert_eq!(
            ru.opening_helicopters
                .iter()
                .map(|r| r.unit_id)
                .collect::<Vec<_>>(),
            [105]
        );
        assert_eq!(ru.opening_helicopter_count, Some([0, 1]));
        let us = run(Some(Country::Us));
        assert_eq!(
            us.opening_helicopters
                .iter()
                .map(|r| r.unit_id)
                .collect::<Vec<_>>(),
            [80]
        );
        assert_eq!(us.opening_helicopter_count, Some([1, 1]));
        assert_eq!(
            (us.player_games, us.opening[0].unit_id, us.opening_count),
            (1, 297, Some([1, 1]))
        );
        assert_eq!(run(None), baseline);
    }

    #[test]
    fn selected_loadouts_drive_marks_and_round_counts() {
        let t = planes();
        assert_eq!(t[&291].loadout(&[]).0 & AIM174, 0);
        assert_eq!(t[&291].loadout(&[979]).0 & AIM174, AIM174);
        assert_eq!(t[&315].loadout(&[]).0 & R37, R37);
        for (uid, opts) in [
            (293, vec![1026]),
            (299, vec![1083]),
            (317, vec![1740]),
            (702, vec![]),
        ] {
            assert_eq!(t[&uid].loadout(&opts).1, 1);
        }
        assert_eq!(t[&293].loadout(&[]).1, 0);
    }

    #[test]
    fn different_players_same_plane_distinct_kits_have_independent_probabilities() {
        let make = |option, cost| {
            let data: BTreeMap<_, _> = (0..10)
                .map(|p| {
                    (
                        p.to_string(),
                        json!({
                            "TeamId": p/5, "UnitData": {
                                "a":{"Id":286,"SpawnTime":123,"Cost":cost,"OptionIds":[option]},
                                "b":{"Id":286,"SpawnTime":145,"Cost":415,"OptionIds":[option]}
                            }
                        }),
                    )
                })
                .collect();
            parse(&json!({"matchInfo":{"StartTime":100,"EndTime":1200,"Data":data}}).to_string())
                .expect("parse match fixture")
        };
        let a = make(879, 405);
        let b = make(882, 420);
        let (x, y) = (&a.players[&0], &b.players[&1]);
        let empty = PlayerGame::default();
        let rows = candidates(&[vec![x, x], vec![y, &empty]], &[x, y, &empty, &empty], 0);
        assert_eq!(rows.len(), 2);
        // Each kit's prior is 1/4. Union of smoothed per-player probabilities, rounded to 5%.
        assert_eq!(
            (rows[0].games, rows[0].players, rows[0].percent),
            (2, 1, 65)
        );
        assert_eq!(
            (rows[1].games, rows[1].players, rows[1].percent),
            (1, 1, 45)
        );
        assert_ne!(rows[0].weapons, rows[1].weapons);
    }

    #[test]
    fn repeated_hardpoints_and_typical_kits_are_observed_together() {
        let cj = &planes()[&286];
        let (role, _, two) = cj.loadout(&[879]);
        let (_, _, four) = cj.loadout(&[882]);
        assert_eq!(role & ARM, ARM);
        assert!(two.contains(&"2× AGM-88 HARM".to_owned()));
        assert!(four.contains(&"4× AGM-88 HARM".to_owned()));
        let mut a = PlayerGame::default();
        a.observe(1, (286, role, two.clone()), Some(405));
        a.observe(1, (286, role, four.clone()), Some(420));
        let mut b = PlayerGame::default();
        b.observe(1, (286, role, two.clone()), Some(405));
        let rows = candidates(&[vec![&a, &b]], &[&a, &b], 1);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].games, rows[0].percent), (2, 100));
        assert_eq!((rows[1].games, rows[1].percent), (1, 50));
        assert_eq!(rows[1].weapons, four);
        assert_eq!(rows[0].weapons, two);
        assert_eq!(rows[0].cost, Some(405));
    }

    #[test]
    fn forecast_shows_observed_cost_missiles_and_gun_in_priority_order() {
        let data: BTreeMap<_, _> = (0..10).map(|p| (p.to_string(), json!({
            "TeamId": p/5, "UnitData": {"a":{"Id":286,"SpawnTime":123,"Cost":"415","OptionIds":[879]}}
        }))).collect();
        let game =
            parse(&json!({"matchInfo":{"StartTime":100,"EndTime":1200,"Data":data}}).to_string())
                .expect("parse match fixture");
        let p = &game.players[&0];
        let row = candidates(&[vec![p]], &[p], 0).remove(0);
        assert_eq!(
            serde_json::to_value(&row).expect("serialize candidate")["cost"],
            415
        );
        assert_eq!(row.weapons.first().expect("first weapon"), "2× AGM-88 HARM");
        assert!(
            row.weapons
                .iter()
                .any(|w| w.contains("AIM-9") || w.contains("AMRAAM"))
        );
        assert_eq!(row.weapons.last().expect("last weapon"), "1× M61 20mm");
    }

    #[test]
    fn counts_sorties_once_for_the_owner_and_groups_occurrence_by_phase() {
        let mut data = serde_json::Map::new();
        for p in 0..10 {
            data.insert(
                p.to_string(),
                json!({"TeamId":p/5,"UnitData":{"0":{"Id":99999,"SpawnTime":100}}}),
            );
        }
        data["0"]["UnitData"] = json!({
            "a":{"Id":291,"SpawnTime":160,"OptionIds":[979],"IsRefunded":true},
            "b":{"Id":291,"SpawnTime":130,"OptionIds":[979]},
            "c":{"Id":315,"SpawnTime":161},
            "d":{"Id":702,"SpawnTime":170}
        });
        data["1"]["TransferredUnits"] = data["0"]["UnitData"].clone();
        let raw = json!({"matchInfo":{"StartTime":100,"EndTime":1200,"Data":data}});
        let g = parse(&raw.to_string()).expect("complete ranked report fixture");
        let p = &g.players[&0];
        assert_eq!(
            (p.opening, p.nukes, p.seen[0].len(), p.seen[1].len()),
            (2, 1, 1, 1)
        );
        assert_eq!(p.seen[1].keys().next().map(|key| key.0), Some(315));
        assert_eq!(g.players[&1].opening, 0);
        let mut bad = raw;
        bad["matchInfo"]["Data"]["1"]["UnitData"] = json!({});
        assert!(parse(&bad.to_string()).is_none());
    }

    #[test]
    fn one_row_per_kit_and_distinct_unknown_and_zero() {
        let mut p = PlayerGame::default();
        for key in [(315, R37), (291, GROUND), (291, ARM), (297, AA)] {
            p.observe(1, (key.0, key.1, vec![]), None);
        }
        let hist = vec![vec![&p, &p], vec![]];
        let pool = vec![&p];
        let rows = candidates(&hist, &pool, 1);
        assert_eq!(
            rows.iter().map(|r| r.role).collect::<Vec<_>>(),
            [ARM, GROUND, R37, AA]
        );
        assert!(
            rows.iter()
                .all(|r| r.percent % 5 == 0 && r.players == 1 && r.games == 2)
        );
        assert_eq!(range(&hist, &pool, |g| g.nukes), Some([0, 0]));
        assert_eq!(range(&[vec![]], &pool, |g| g.nukes), None);
    }

    /// Optional walk-forward check against a user's local archive, opened read-only.
    /// BAX_AIR_TEST_DB=<archive> cargo test -p bax-app --lib walk_forward -- --ignored --nocapture
    #[test]
    #[ignore = "requires a local ranked archive"]
    fn walk_forward() -> anyhow::Result<()> {
        use bax_core::Team;
        let path = std::env::var("BAX_AIR_TEST_DB").expect("set BAX_AIR_TEST_DB");
        let db = bax_store::Store::open_read_only(std::path::Path::new(&path))?;
        let mut history = History::default();
        let mut evaluated = 0;
        let mut hits = [0; 3];
        let (mut heli_positive, mut heli_listed, mut heli_top3) = (0, 0, 0);
        let mut heli_range_hits = 0;
        let example = std::env::var("BAX_AIR_EXAMPLE").ok();
        let mut nuclear_positive = 0;
        for m in db.recent_matches(100)?.into_iter().rev() {
            let Some(team @ (Team::Alpha | Team::Bravo)) = m.self_team else {
                continue;
            };
            if db.report_mode(m.id)? != Some(bax_store::MatchMode::Ranked) {
                continue;
            }
            let Some(r) = db.report(m.id)? else {
                continue;
            };
            let Ok(envelope) = serde_json::from_str::<Envelope>(&r.raw) else {
                continue;
            };
            let before = envelope.info.start_time * 1000;
            if before <= SINCE {
                continue;
            }
            let Some(truth) = parse(&r.raw) else { continue };
            let enemies: Vec<_> = db
                .match_players(m.id)?
                .into_iter()
                .filter(|p| {
                    matches!(p.team, Some(Team::Alpha | Team::Bravo)) && p.team != Some(team)
                })
                .map(|p| p.player)
                .collect();
            if enemies.len() != 5
                || enemies
                    .iter()
                    .any(|p| !truth.players.contains_key(&p.get()))
            {
                continue;
            }
            let f = history.forecast(&db, "example", m.id, before, &enemies, None)?;
            let (Some(count), Some(nukes)) = (f.opening_count, f.nukes) else {
                continue;
            };
            let actual: Vec<_> = enemies.iter().map(|p| &truth.players[&p.get()]).collect();
            let n = actual.iter().map(|p| p.opening).sum::<u32>();
            let b = actual.iter().map(|p| p.nukes).sum::<u32>();
            nuclear_positive += u32::from(b > 0);
            heli_positive += usize::from(actual.iter().any(|p| !p.seen[HELIS].is_empty()));
            heli_listed += usize::from(!f.opening_helicopters.is_empty());
            let heli_count = actual.iter().map(|p| p.opening_helis).sum::<u32>();
            heli_range_hits += usize::from(
                f.opening_helicopter_count
                    .is_some_and(|[lo, hi]| (lo..=hi).contains(&heli_count)),
            );
            heli_top3 += usize::from(f.opening_helicopters.iter().take(3).any(|r| {
                actual
                    .iter()
                    .any(|p| p.seen[HELIS].contains_key(&(r.unit_id, r.role, r.weapons.clone())))
            }));
            let top = f.opening.iter().take(2).any(|r| {
                actual
                    .iter()
                    .any(|p| p.seen[0].contains_key(&(r.unit_id, r.role, r.weapons.clone())))
            });
            hits[0] += u32::from((count[0]..=count[1]).contains(&n));
            hits[1] += u32::from((nukes[0]..=nukes[1]).contains(&b));
            hits[2] += u32::from(top);
            evaluated += 1;
            if example.as_deref() == Some("all") || example.as_deref() == Some(&m.id.to_string()) {
                println!("EXAMPLE {}", serde_json::to_string(&f)?);
            }
        }
        println!(
            "evaluated={evaluated}, nuclear_positive={nuclear_positive}, opening_range={}, nuclear_range={}, top2_loadout={}",
            hits[0], hits[1], hits[2]
        );
        println!(
            "heli_actual={heli_positive}, heli_forecast_nonempty={heli_listed}, heli_top3_exact_kit={heli_top3}, heli_range_hits={heli_range_hits}"
        );
        assert!(
            evaluated > 0,
            "no complete supported matches with prior opponent history"
        );
        Ok(())
    }

    /// Aggregate only: no match identifiers, names, or player identifiers are emitted.
    #[test]
    #[ignore = "requires a local ranked archive"]
    fn opening_heli_archive() -> anyhow::Result<()> {
        let path = std::env::var("BAX_AIR_TEST_DB")?;
        let db = bax_store::Store::open_read_only(std::path::Path::new(&path))?;
        let keys = db.air_history_keys(None, SINCE, i64::MAX, MatchId(0), BACKGROUND)?;
        let mut matches = 0;
        let (mut sorties, mut player_games, mut with_heli) = ([0u32; 4], [0u32; 4], 0);
        let (mut earliest, mut negative) = (i64::MAX, 0);
        for (id, _) in keys {
            let Some(r) = db.report(id)? else { continue };
            let Some(g) = parse(&r.raw) else { continue };
            let info = serde_json::from_str::<Envelope>(&r.raw)?.info;
            matches += 1;
            with_heli += usize::from(g.players.values().any(|p| !p.seen[HELIS].is_empty()));
            for p in g.players.values() {
                let present: BTreeSet<_> = p.seen[HELIS]
                    .keys()
                    .map(|(_, role, _)| phase_rank(HELIS, *role))
                    .collect();
                for class in present {
                    player_games[class as usize] += 1;
                }
            }
            for u in info.data.values().flat_map(|p| p.unit_data.values()) {
                let Some((_, pl)) = u.aircraft() else {
                    continue;
                };
                if pl.helicopter.is_none() {
                    continue;
                }
                let Some(ts) = u.spawn_time.filter(|&t| t > 0) else {
                    continue;
                };
                let delta = ts - info.start_time;
                earliest = earliest.min(delta);
                negative += u32::from(delta < 0);
                if (0..=OPENING_SECS).contains(&delta) {
                    let role = pl.loadout(&u.option_ids).0;
                    sorties[phase_rank(HELIS, role) as usize] += 1;
                }
            }
        }
        println!(
            "accepted={matches}, with_opening_heli={with_heli}, player_games={}, earliest_spawn_delta={earliest}, before_start={negative}, sorties={sorties:?}, class_positive_player_games={player_games:?}",
            matches * 10
        );
        assert!(matches > 0 && with_heli > 0);
        Ok(())
    }
}
