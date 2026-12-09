//! Historical fixed-wing forecast. The reporting unit is one original owner's player-game;
//! repeated sorties of the same type/loadout count once for occurrence, individually for quantity.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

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
}
fn planes() -> &'static BTreeMap<i64, Plane> {
    static TABLE: OnceLock<BTreeMap<i64, Plane>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("forecast-catalog.json"))
            .expect("BA-Units forecast catalog")
    })
}
type Mount = (u8, u32, Vec<(u8, String, u32)>);
type Kit = Vec<String>;
type Key = (i64, u8);
impl Plane {
    fn loadout(&self, options: &[i64]) -> (u8, u32, Kit) {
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
                let order = if *role == ARM {
                    0
                } else if *role == GROUND {
                    1
                } else {
                    2
                };
                *labels.entry((order, name.as_str())).or_insert(0u32) += amount;
            }
        }
        let kind = if flags & ARM != 0 {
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
    pub kit_games: u32,
    /// Other observed long-range configurations, with their own phase probabilities.
    pub other_long_range: Vec<(u8, u8)>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub match_key: String,
    pub opening: Vec<Candidate>,
    pub later: Vec<Candidate>,
    pub opening_count: Option<[u32; 2]>,
    pub nukes: Option<[u32; 2]>,
    pub covered: usize,
    pub opponents: usize,
    pub player_games: usize,
    pub background_games: usize,
}

#[derive(Debug, Default)]
struct PlayerGame {
    seen: [BTreeMap<Key, BTreeSet<Kit>>; 2],
    opening: u32,
    nukes: u32,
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
    spawn_time: Option<i64>,
    #[serde(default)]
    option_ids: Vec<i64>,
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
        let mut game = PlayerGame::default();
        for u in p.unit_data.values() {
            let Some((uid, plane)) = u.id.and_then(|uid| Some((uid, planes().get(&uid)?))) else {
                continue;
            };
            let ts = u.spawn_time.filter(|t| *t > 0)?;
            let late = usize::from(ts - i.start_time > OPENING_SECS);
            if late == 0 {
                game.opening += 1;
            }
            let (flags, n, labels) = plane.loadout(&u.option_ids);
            game.nukes += n;
            if n == 0 {
                game.seen[late]
                    .entry((uid, flags))
                    .or_default()
                    .insert(labels);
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
    let mut bg = BTreeMap::<Key, usize>::new();
    for p in pool {
        for k in p.seen[phase].keys() {
            *bg.entry(*k).or_default() += 1
        }
    }
    let mut keys = BTreeSet::new();
    for p in hist.iter().flatten() {
        keys.extend(p.seen[phase].keys().copied())
    }
    let mut best = BTreeMap::<i64, (Candidate, f64)>::new();
    let mut long_range = BTreeMap::<i64, Vec<(u8, u8)>>::new();
    let rank = |c: &Candidate| (c.games < 2, if phase == 0 { 0 } else { tier(c.role) });
    for key in keys {
        let prior = bg.get(&key).copied().unwrap_or(0) as f64 / pool.len().max(1) as f64;
        let (mut none, mut games, mut players) = (1., 0, 0);
        let mut kits = BTreeMap::<&Kit, u32>::new();
        for h in hist {
            let mut hits = 0;
            for p in h {
                if let Some(w) = p.seen[phase].get(&key) {
                    hits += 1;
                    for kit in w {
                        *kits.entry(kit).or_default() += 1;
                    }
                }
            }
            none *= 1. - (f64::from(hits) + 2. * prior) / (h.len() as f64 + 2.);
            games += hits;
            players += u32::from(hits > 0);
        }
        let prob = 1. - none;
        let percent = ((prob * 20.).round() as u8) * 5;
        if key.1 & (R37 | AIM174) != 0 {
            long_range.entry(key.0).or_default().push((key.1, percent));
        }
        if prob < 0.075 {
            continue;
        }
        let pl = &planes()[&key.0];
        // Count at most once per kit per player-game, and display one co-observed kit.
        let (weapons, kit_games) = kits
            .into_iter()
            .max_by(|(a, n), (b, m)| n.cmp(m).then_with(|| b.cmp(a)))
            .map(|(k, n)| (k.clone(), n))
            .unwrap_or_default();
        let row = Candidate {
            unit_id: key.0,
            name: pl.name.clone(),
            image: pl.image.clone(),
            role: key.1,
            percent,
            games,
            players,
            weapons,
            kit_games,
            other_long_range: Vec::new(),
        };
        if best
            .get(&key.0)
            .is_none_or(|(old, p)| rank(&row) < rank(old) || (rank(&row) == rank(old) && prob > *p))
        {
            best.insert(key.0, (row, prob));
        }
    }
    let mut rows: Vec<_> = best.into_values().collect();
    rows.sort_by(|(a, p), (b, q)| {
        (if phase == 0 { 0 } else { tier(a.role) })
            .cmp(&(if phase == 0 { 0 } else { tier(b.role) }))
            .then_with(|| q.total_cmp(p))
            .then(a.unit_id.cmp(&b.unit_id))
    });
    rows.into_iter()
        .map(|(mut r, _)| {
            r.other_long_range = long_range.remove(&r.unit_id).unwrap_or_default();
            r.other_long_range.retain(|(role, _)| *role != r.role);
            r.other_long_range
                .sort_by_key(|(_, p)| std::cmp::Reverse(*p));
            r
        })
        .collect()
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
    ) -> bax_store::Result<Forecast> {
        let pool_keys = store.air_history_keys(None, SINCE, before, mid, BACKGROUND)?;
        let personal = enemies
            .iter()
            .map(|&p| store.air_history_keys(Some(p), SINCE, before, mid, (DEPTH + 5) as u32))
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
                    .take(DEPTH)
                    .collect()
            })
            .collect();
        let games: Vec<_> = pool_keys.iter().filter_map(|(id, _)| game(*id)).collect();
        let pool = games
            .iter()
            .flat_map(|g| g.players.values())
            .collect::<Vec<_>>();
        Ok(Forecast {
            match_key: key.into(),
            opening: candidates(&hist, &pool, 0),
            later: candidates(&hist, &pool, 1),
            opening_count: range(&hist, &pool, |p| p.opening),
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
    fn repeated_hardpoints_and_typical_kits_are_observed_together() {
        let cj = &planes()[&286];
        let (role, _, two) = cj.loadout(&[879]);
        let (_, _, four) = cj.loadout(&[882]);
        assert_eq!(role & ARM, ARM);
        assert!(two.contains(&"2× AGM-88 HARM".to_owned()));
        assert!(four.contains(&"4× AGM-88 HARM".to_owned()));
        let key = (286, role);
        let mut a = PlayerGame::default();
        a.seen[1].insert(key, BTreeSet::from([two.clone(), four]));
        let mut b = PlayerGame::default();
        b.seen[1].insert(key, BTreeSet::from([two.clone()]));
        let rows = candidates(&[vec![&a, &b]], &[&a, &b], 1);
        assert_eq!(rows[0].kit_games, 2);
        assert_eq!(rows[0].weapons, two);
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
        data["1"]["TransferredUnitData"] = data["0"]["UnitData"].clone();
        let raw = json!({"matchInfo":{"StartTime":100,"EndTime":1200,"Data":data}});
        let g = parse(&raw.to_string()).unwrap();
        let p = &g.players[&0];
        assert_eq!(
            (p.opening, p.nukes, p.seen[0].len(), p.seen[1].len()),
            (2, 1, 1, 1)
        );
        assert_eq!(p.seen[1].keys().next().unwrap().0, 315);
        assert_eq!(g.players[&1].opening, 0);
        let mut bad = raw;
        bad["matchInfo"]["Data"]["1"]["UnitData"] = json!({});
        assert!(parse(&bad.to_string()).is_none());
    }

    #[test]
    fn one_row_per_type_and_distinct_unknown_and_zero() {
        let mut p = PlayerGame::default();
        for key in [(315, R37), (291, GROUND), (291, ARM), (297, AA)] {
            p.seen[1].insert(key, BTreeSet::new());
        }
        let hist = vec![vec![&p, &p], vec![]];
        let pool = vec![&p];
        let rows = candidates(&hist, &pool, 1);
        assert_eq!(
            rows.iter().map(|r| r.role).collect::<Vec<_>>(),
            [ARM, R37, AA]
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
    fn walk_forward() {
        use bax_core::Team;
        let path = std::env::var("BAX_AIR_TEST_DB").expect("set BAX_AIR_TEST_DB");
        let db = bax_store::Store::open_read_only(std::path::Path::new(&path)).unwrap();
        let mut history = History::default();
        let mut evaluated = 0;
        let mut hits = [0; 3];
        let mut nuclear_positive = 0;
        for m in db.recent_matches(100).unwrap().into_iter().rev() {
            let Some(team @ (Team::Alpha | Team::Bravo)) = m.self_team else {
                continue;
            };
            if db.report_mode(m.id).unwrap() != Some(bax_store::MatchMode::Ranked) {
                continue;
            }
            let Some(r) = db.report(m.id).unwrap() else {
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
                .match_players(m.id)
                .unwrap()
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
            let f = history
                .forecast(&db, "example", m.id, before, &enemies)
                .unwrap();
            let (Some(count), Some(nukes)) = (f.opening_count, f.nukes) else {
                continue;
            };
            let actual: Vec<_> = enemies.iter().map(|p| &truth.players[&p.get()]).collect();
            let n = actual.iter().map(|p| p.opening).sum::<u32>();
            let b = actual.iter().map(|p| p.nukes).sum::<u32>();
            nuclear_positive += u32::from(b > 0);
            let top = f.opening.iter().take(2).any(|r| {
                actual
                    .iter()
                    .any(|p| p.seen[0].contains_key(&(r.unit_id, r.role)))
            });
            hits[0] += u32::from((count[0]..=count[1]).contains(&n));
            hits[1] += u32::from((nukes[0]..=nukes[1]).contains(&b));
            hits[2] += u32::from(top);
            evaluated += 1;
            if std::env::var("BAX_AIR_EXAMPLE").ok().as_deref() == Some(&m.id.to_string()) {
                println!("EXAMPLE {}", serde_json::to_string(&f).unwrap());
            }
        }
        println!(
            "evaluated={evaluated}, nuclear_positive={nuclear_positive}, opening_range={}, nuclear_range={}, top2_loadout={}",
            hits[0], hits[1], hits[2]
        );
        assert!(
            evaluated > 0,
            "no complete supported matches with prior opponent history"
        );
    }
}
