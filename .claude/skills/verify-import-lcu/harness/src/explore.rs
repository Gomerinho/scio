use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use scio_core::connector::LiveConnectorCoordinator;
use scio_core::error::CoreError;
use scio_core::http::LocalApiClient;
use scio_core::lcu::item_sets::{LcuItemSetBlock, LcuItemSetItem, LcuItemSetPayload};
use scio_core::meta::types::RunePageRecommendation;
use serde_json::{Value, json};

use crate::world::{
    ACCOUNT_ID, Action, ActionKind, Events, FakeApi, Fault, Hits, Owner, Page, Route, Rule, TAG,
    World,
};

pub const SCIO_UID: &str = "scio-active-item-set";
const LATE_REQUESTS: u8 = 2;
const RULES: [Rule; 2] = [Rule::R1, Rule::S1];

pub enum Request {
    Runes(RunePageRecommendation, &'static str),
    InvalidRunes(RunePageRecommendation),
    Sets(Vec<LcuItemSetPayload>),
    InvalidSets(Vec<LcuItemSetPayload>),
    Spells([u32; 2]),
    InvalidSpells([u32; 2]),
}

pub struct Scenario {
    pub world: World,
    pub request: Request,
    pub label: String,
}

type Res = Option<Result<String, CoreError>>;

pub struct Outcome {
    pub w: World,
    pub first: Hits,
    pub res: Vec<Res>,
    pub v0: Option<String>,
}

pub type Best = (usize, usize, usize, Events);

#[derive(Default)]
pub struct Tally {
    pub runs: usize,
    pub requests: usize,
    pub page_posts: usize,
    pub page_rewrites: usize,
    pub puts: usize,
    pub ok: usize,
    pub err: usize,
    pub interrupted: usize,
    pub unknown: bool,
    pub v0: Option<(usize, String)>,
    pub sigs: BTreeMap<String, (usize, Best)>,
}

impl Tally {
    pub fn merge(&mut self, other: Self) {
        self.runs += other.runs;
        self.requests += other.requests;
        self.page_posts += other.page_posts;
        self.page_rewrites += other.page_rewrites;
        self.puts += other.puts;
        self.ok += other.ok;
        self.err += other.err;
        self.interrupted += other.interrupted;
        self.unknown |= other.unknown;
        self.v0 = self
            .v0
            .take()
            .into_iter()
            .chain(other.v0)
            .min_by_key(|(i, _)| *i);
        for (sig, (count, best)) in other.sigs {
            let entry = self.sigs.entry(sig).or_insert((0, best));
            entry.0 += count;
            entry.1 = entry.1.min(best);
        }
    }
}

fn rune_page(name: &str) -> RunePageRecommendation {
    RunePageRecommendation {
        name: name.to_owned(),
        primary_style_id: 8100,
        sub_style_id: 8200,
        selected_perk_ids: vec![8112, 8126, 8138, 8135, 8226, 8233],
        stat_shard_ids: vec![5008, 5008, 5001],
        win_rate: 0.5,
        pick_rate: 0.1,
        games: 100,
        score: 1.0,
        matchup_specific: false,
    }
}

const SET_PAGES: [(&str, &str); 3] = [
    (SCIO_UID, "Scio • BURST AP"),
    ("scio-active-item-set-2", "Scio • AP BRÛLURE"),
    ("scio-active-item-set-3", "Scio • ON-HIT AP"),
];

fn item_sets(last_has_blocks: bool) -> Vec<LcuItemSetPayload> {
    (0..SET_PAGES.len())
        .map(|rank| item_set(rank, last_has_blocks || rank + 1 < SET_PAGES.len()))
        .collect()
}

fn item_set(rank: usize, blocks: bool) -> LcuItemSetPayload {
    let (uid, title) = SET_PAGES[rank];
    let block = LcuItemSetBlock {
        block_type: String::from("Départ"),
        items: vec![LcuItemSetItem {
            id: String::from("1056"),
            count: 1,
        }],
    };
    LcuItemSetPayload {
        uid: String::from(uid),
        title: String::from(title),
        set_type: String::from("custom"),
        map: String::from("any"),
        mode: String::from("any"),
        associated_champions: vec![103],
        associated_maps: vec![11],
        blocks: if blocks { vec![block] } else { Vec::new() },
        sortrank: SET_PAGES.len() - rank,
        started_from: String::from("blank"),
        is_global_for_champions: false,
        is_global_for_maps: false,
    }
}

fn sequences(symbols: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    for len in 0..=3_u32 {
        for code in 0..symbols.pow(len) {
            out.push((0..len).map(|i| code / symbols.pow(i) % symbols).collect());
        }
    }
    out
}

fn page_of(symbol: usize, i: usize) -> Page {
    let n = i + 1;
    let (name, editable, deletable, owner) = match symbol {
        0 => (format!("Perso {n}"), true, true, Owner::Player),
        1 => (format!("Scion perso {n}"), true, true, Owner::Player),
        2 | 6 => (String::from("Scio • Old"), true, true, Owner::Scio),
        3 => (format!("Préréglage {n}"), false, false, Owner::Player),
        4 => (format!("Scio • Figée {n}"), false, true, Owner::Player),
        _ => (format!("Scio • Fixe {n}"), true, false, Owner::Player),
    };
    Page {
        id: i as u64 + 1,
        name,
        editable,
        deletable,
        current: false,
        temporary: symbol == 6,
        owner,
    }
}

fn rune_worlds() -> Vec<World> {
    let mut out = Vec::new();
    for seq in sequences(7) {
        let pages: Vec<Page> = seq
            .iter()
            .enumerate()
            .map(|(i, &s)| page_of(s, i))
            .collect();
        let taken = pages
            .iter()
            .filter(|p| p.editable && p.deletable && !p.temporary)
            .count();
        let owned_options = if taken == 0 {
            vec![0, 1, 2]
        } else {
            vec![taken, taken + 1, taken + 2]
        };
        for current in std::iter::once(None).chain((0..pages.len()).map(Some)) {
            for &owned in &owned_options {
                let mut world = World {
                    pages: pages.clone(),
                    owned,
                    next_id: pages.len() as u64 + 1,
                    ..World::default()
                };
                if let Some(c) = current {
                    world.pages[c].current = true;
                }
                out.push(world);
            }
        }
    }
    out
}

fn player_set(i: usize, uid: Option<&str>, title: &str) -> Value {
    let mut set = json!({
        "title": title, "type": "custom", "map": "any", "mode": "any", "sortrank": 9 - i,
        "associatedMaps": [11], "associatedChampions": [1],
        "blocks": [{"type": "Mon bloc", "hideIfSummonerSpell": "", "items": [{"id": "1055", "count": 1}]}],
        "customUnknown": {"nested": [1, null, {"a": "b"}]}, TAG: format!("p{i}"),
    });
    if let Some(uid) = uid {
        set["uid"] = json!(uid);
    }
    set
}

fn set_worlds() -> Vec<World> {
    let mut out = vec![World::default()];
    for seq in sequences(5) {
        let sets: Vec<Value> = seq
            .iter()
            .enumerate()
            .map(|(i, &s)| match s {
                0 => player_set(i, Some("guid-dupliqué"), "Perso"),
                1 => player_set(i, None, "Sans uid"),
                2 => player_set(i, Some(&format!("guid-{i}")), "Scion early"),
                3 => json!({"uid": SCIO_UID, "title": "Scio • Ahri", "blocks": []}),
                _ => json!({"uid": "scio-old", "title": "Scio • Old", "blocks": []}),
            })
            .collect();
        out.push(World {
            sets: Some(json!({"accountId": ACCOUNT_ID, "timestamp": 1000,
                "unknownRootKey": {"keep": true}, "itemSets": sets})),
            ..World::default()
        });
    }
    out
}

pub fn scenarios() -> Vec<Scenario> {
    let mut out = Vec::new();
    let rune_requests = [
        ("Ahri vs Syndra", "Scio • Ahri vs Syndra"),
        ("", "Scio • Runes"),
        ("Scio • Ahri vs Syndra", "Scio • Ahri vs Syndra"),
    ];
    for world in rune_worlds() {
        for (name, expected) in rune_requests {
            let label = format!("import de la page de runes « {name} »");
            out.push(Scenario {
                world: world.clone(),
                request: Request::Runes(rune_page(name), expected),
                label,
            });
        }
        let mut invalid = rune_page("Invalide");
        invalid.selected_perk_ids = vec![8112];
        invalid.stat_shard_ids = Vec::new();
        let label = String::from("import d'une page de runes invalide");
        out.push(Scenario {
            world: world.clone(),
            request: Request::InvalidRunes(invalid),
            label,
        });
    }
    for world in set_worlds() {
        out.push(Scenario {
            world: world.clone(),
            request: Request::Sets(item_sets(true)),
            label: String::from("import de 3 pages d'items"),
        });
        out.push(Scenario {
            world: world.clone(),
            request: Request::InvalidSets(item_sets(false)),
            label: String::from("import de 3 pages d'items, la dernière sans blocs"),
        });
        out.push(Scenario {
            world,
            request: Request::InvalidSets(Vec::new()),
            label: String::from("import sans aucune page d'items"),
        });
    }
    let world = World {
        pages: vec![page_of(0, 0)],
        ..World::default()
    };
    for (spells, valid) in [
        ([4, 14], true),
        ([4, 4], false),
        ([0, 14], false),
        ([4, 0], false),
    ] {
        out.push(Scenario {
            world: world.clone(),
            request: if valid {
                Request::Spells(spells)
            } else {
                Request::InvalidSpells(spells)
            },
            label: format!("import des sorts {spells:?}"),
        });
    }
    out
}

fn poll_once<F: Future<Output = Result<String, CoreError>>>(future: F) -> Res {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(result) => Some(result),
        Poll::Pending => None,
    }
}

fn v0_error(scn: &Scenario, w: &World, res: &Res) -> Option<String> {
    match (&scn.request, res) {
        (Request::InvalidRunes(_) | Request::InvalidSets(_) | Request::InvalidSpells(_), res) => {
            (w.requests != 0 || !matches!(res, Some(Err(_))))
                .then(|| String::from("une requête invalide doit échouer sans aucune écriture"))
        }
        (Request::Runes(..), _) if !matches!(res, Some(Ok(_))) => Some(String::from(
            "sans événement, l'import de runes doit réussir, même sans emplacement libre",
        )),
        (Request::Sets(_), _) if scn.world.sets.is_some() && !matches!(res, Some(Ok(_))) => Some(
            String::from("sans événement, l'import du set d'items doit réussir"),
        ),
        (Request::Spells([first, second]), res) => {
            let expected = json!({"spell1Id": first, "spell2Id": second});
            let good = matches!(res, Some(Ok(_)))
                && w.writes == w.imports
                && w.selection.as_ref() == Some(&expected);
            (!good).then(|| {
                String::from("l'import des sorts doit écrire les deux sorts et rien d'autre")
            })
        }
        (Request::Runes(_, expected), Some(Ok(name))) => {
            let scio: Vec<&Page> = w.pages.iter().filter(|p| p.owner == Owner::Scio).collect();
            let before = &scn.world.pages;
            let owned = before.iter().filter(|p| p.owner == Owner::Scio).count();
            let good = scio.len() == owned.max(1)
                && name == expected
                && scio.iter().any(|p| p.current && p.name == *expected);
            (!good).then(|| format!("import Ok mais pages Scio inattendues : {} (attendu « {expected} » courante, sans doublon)", scio.len()))
        }
        (Request::Sets(wanted), Some(Ok(_))) => {
            let sets = w.sets.as_ref().and_then(|d| d["itemSets"].as_array());
            let scio: Vec<&Value> = sets
                .into_iter()
                .flatten()
                .filter(|s| s.get(TAG).is_none())
                .collect();
            let good = scio
                .iter()
                .map(|s| s["uid"].as_str())
                .eq(wanted.iter().map(|set| Some(set.uid.as_str())));
            (!good).then(|| {
                format!(
                    "import Ok mais {} sets Scio présents au lieu de {}",
                    scio.len(),
                    wanted.len()
                )
            })
        }
        _ => None,
    }
}

pub fn execute(scn: &Scenario, events: Events, lock: &Path, log: bool) -> Outcome {
    let mut world = scn.world.clone();
    world.events = events;
    world.log = log.then(Vec::new);
    let api = Arc::new(FakeApi::new(world));
    let http: Arc<dyn LocalApiClient> = api.clone();
    let mut coord = LiveConnectorCoordinator::new(http, Some(lock.to_path_buf()), None);
    let quiet = events == Events::default();
    let (mut res, mut first, mut v0) = (Vec::new(), [None; 2], None);
    for n in 0..if quiet { 2 } else { 1 } {
        api.world().begin_import();
        let one = match &scn.request {
            Request::Runes(page, _) | Request::InvalidRunes(page) => {
                poll_once(coord.import_runes(page, None))
            }
            Request::Sets(set) | Request::InvalidSets(set) => {
                poll_once(coord.import_item_sets(set, None))
            }
            Request::Spells(spells) | Request::InvalidSpells(spells) => poll_once(async {
                coord.import_summoner_spells(*spells).await?;
                Ok(String::from("sorts"))
            }),
        };
        let mut w = api.world();
        w.end_import(&one);
        if n == 0 {
            first = w.hits;
        }
        if quiet && v0.is_none() {
            v0 = v0_error(scn, &w, &one);
        }
        res.push(one);
    }
    let w = std::mem::take(&mut *api.world());
    Outcome { w, first, res, v0 }
}

fn event_strings(ev: Events, o: &Outcome) -> [Option<(u8, String)>; 2] {
    let action = ev
        .action
        .zip(o.w.action_route)
        .map(|((k, a), route)| (k, format!("{}@{}", a.kind.name(), route.label())));
    let fault = ev
        .fault
        .zip(o.w.fault_route)
        .map(|((k, f), route)| (k, format!("{}@{}", f.name(), route.label())));
    [action, fault]
}

fn signature(rule: Rule, scio: bool, ev: Events, o: &Outcome) -> String {
    let mut parts: Vec<(u8, String)> = event_strings(ev, o).into_iter().flatten().collect();
    parts.sort_by_key(|p| p.0);
    let events: Vec<String> = parts.into_iter().map(|p| p.1).collect();
    let events = if events.is_empty() {
        let later = o.first[rule as usize].is_none();
        String::from(if later {
            "sans événement, au 2e import"
        } else {
            "sans événement"
        })
    } else {
        events.join(" + ")
    };
    let suffix = if scio && rule != Rule::S1 {
        " [page perso nommée Scio…]"
    } else {
        ""
    };
    format!("{rule:?} {events}{suffix}")
}

fn or_hits(a: Hits, b: Hits) -> Hits {
    std::array::from_fn(|i| match (a[i], b[i]) {
        (Some(x), Some(y)) => Some(x || y),
        (x, None) => x,
        (None, y) => y,
    })
}

struct Cx<'a> {
    idx: usize,
    scn: &'a Scenario,
    lock: &'a Path,
    tally: &'a mut Tally,
    seen: HashMap<String, Hits>,
}

impl Cx<'_> {
    fn run(&mut self, events: Events) -> Outcome {
        let o = execute(self.scn, events, self.lock, false);
        let t = &mut *self.tally;
        t.runs += 1;
        t.requests += o.w.requests;
        t.page_posts += o.w.page_posts;
        t.page_rewrites += o.w.page_rewrites;
        t.puts += o.w.puts;
        t.unknown |= o.w.unknown_endpoint;
        for r in &o.res {
            match r {
                Some(Ok(_)) => t.ok += 1,
                Some(Err(_)) => t.err += 1,
                None => t.interrupted += 1,
            }
        }
        if let Some(msg) = &o.v0
            && t.v0.as_ref().is_none_or(|(i, _)| self.idx < *i)
        {
            t.v0 = Some((self.idx, msg.clone()));
        }
        o
    }

    fn record(&mut self, ev: Events, o: &Outcome, zero: Hits) {
        let strings = event_strings(ev, o);
        let subsets: Vec<Hits> = strings
            .iter()
            .flatten()
            .map(|(_, key)| self.seen.get(key).copied().unwrap_or_default())
            .chain([zero])
            .collect();
        let single = ev.fault.is_some() != ev.action.is_some();
        if single {
            for (_, key) in strings.iter().flatten() {
                let seen = self.seen.entry(key.clone()).or_default();
                *seen = or_hits(*seen, o.w.hits);
            }
        }
        let subsets = if single { &subsets[1..] } else { &subsets[..] };
        for rule in RULES {
            let i = rule as usize;
            let Some(scio) = o.w.hits[i] else { continue };
            if subsets.iter().any(|h| h[i].is_some()) {
                continue;
            }
            let events = usize::from(ev.fault.is_some()) + usize::from(ev.action.is_some());
            let best = (events, o.w.requests, self.idx, ev);
            let entry = self
                .tally
                .sigs
                .entry(signature(rule, scio, ev, o))
                .or_insert((0, best));
            entry.0 += 1;
            entry.1 = entry.1.min(best);
        }
    }

    fn single_faults(&mut self, zero: Hits) -> Vec<(u8, Fault)> {
        let mut out = Vec::new();
        for k in 0..u8::MAX {
            let probe = events_fault(k, Fault::Refused);
            let Some(route) = execute(self.scn, probe, self.lock, false).w.fault_route else {
                for late in k..k + LATE_REQUESTS {
                    out.extend(
                        Fault::kinds_for(Route::PagesPost)
                            .into_iter()
                            .map(|f| (late, f)),
                    );
                }
                break;
            };
            for f in Fault::kinds_for(route) {
                let ev = events_fault(k, f);
                let o = self.run(ev);
                self.record(ev, &o, zero);
                out.push((k, f));
            }
        }
        out
    }

    fn single_actions(&mut self, zero: Hits) {
        for &kind in action_kinds(&self.scn.request) {
            for k in 0..u8::MAX {
                let reached = self.each_nth(kind, |cx, nth| {
                    let ev = Events {
                        fault: None,
                        action: Some((k, Action { kind, nth })),
                    };
                    let o = cx.run(ev);
                    if o.w.action_applied {
                        cx.record(ev, &o, zero);
                    }
                    (o.w.action_route.is_some(), o.w.action_applied)
                });
                if !reached {
                    break;
                }
            }
        }
    }

    fn each_nth(
        &mut self,
        kind: ActionKind,
        mut step: impl FnMut(&mut Self, u8) -> (bool, bool),
    ) -> bool {
        for nth in 0..u8::MAX {
            let (reached, applied) = step(self, nth);
            if !reached {
                return false;
            }
            if !applied || kind.single() {
                break;
            }
        }
        true
    }

    fn pairs(&mut self, zero: Hits, faults: &[(u8, Fault)]) {
        for &(fk, f) in faults {
            for &kind in action_kinds(&self.scn.request) {
                for k in 0..u8::MAX {
                    let reached = self.each_nth(kind, |cx, nth| {
                        let ev = Events {
                            fault: Some((fk, f)),
                            action: Some((k, Action { kind, nth })),
                        };
                        let o = cx.run(ev);
                        if o.w.action_applied && o.w.fault_applied {
                            cx.record(ev, &o, zero);
                        }
                        (o.w.action_route.is_some(), o.w.action_applied)
                    });
                    if !reached {
                        break;
                    }
                }
            }
        }
    }
}

fn events_fault(k: u8, f: Fault) -> Events {
    Events {
        fault: Some((k, f)),
        action: None,
    }
}

fn action_kinds(request: &Request) -> &'static [ActionKind] {
    match request {
        Request::Runes(..) | Request::InvalidRunes(_) => {
            &[ActionKind::CreatePage, ActionKind::DeletePage]
        }
        Request::Sets(_) | Request::InvalidSets(_) => &[
            ActionKind::AddSet,
            ActionKind::EditSet,
            ActionKind::DeleteSet,
        ],
        Request::Spells(_) | Request::InvalidSpells(_) => &[],
    }
}

pub fn explore(idx: usize, scn: &Scenario, lock: &Path, tally: &mut Tally) {
    let mut cx = Cx {
        idx,
        scn,
        lock,
        tally,
        seen: HashMap::new(),
    };
    let zero = cx.run(Events::default());
    cx.record(Events::default(), &zero, [None; 2]);
    if zero.w.requests == 0 {
        return;
    }
    let faults = cx.single_faults(zero.first);
    cx.single_actions(zero.first);
    cx.pairs(zero.first, &faults);
}
