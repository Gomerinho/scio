use std::sync::{Mutex, MutexGuard, PoisonError};

use scio_core::error::CoreError;
use scio_core::http::{BoxFuture, HttpMethod, LocalApiClient, LocalRequest, LocalResponse};
use serde_json::{Value, json};

pub const SUMMONER_ID: u64 = 777;
pub const ACCOUNT_ID: u64 = 888;
pub const TAG: &str = "harnessTag";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Rule {
    R1,
    R2,
    S1,
}

pub type Hits = [Option<bool>; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner {
    Player,
    Scio,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub id: u64,
    pub name: String,
    pub editable: bool,
    pub deletable: bool,
    pub current: bool,
    pub owner: Owner,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Fault {
    Refused,
    NotFound,
    ConnError,
    LostReply,
    KilledBefore,
    KilledAfter,
    EmptyObject,
    NullSets,
    BadSets,
    NotJson,
    JsonNull,
    ArrayBody,
    NoSummonerId,
}

impl Fault {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refus-500",
            Self::NotFound => "introuvable-404",
            Self::ConnError => "erreur-connexion",
            Self::LostReply => "réponse-perdue",
            Self::KilledBefore => "arrêt-avant",
            Self::KilledAfter => "arrêt-après",
            Self::EmptyObject => "objet-vide",
            Self::NullSets => "itemSets-null",
            Self::BadSets => "itemSets-invalide",
            Self::NotJson => "corps-non-json",
            Self::JsonNull => "json-null",
            Self::ArrayBody => "corps-tableau",
            Self::NoSummonerId => "sans-summonerId",
        }
    }

    const fn override_body(self) -> &'static str {
        match self {
            Self::NullSets => r#"{"itemSets":null}"#,
            Self::BadSets => r#"{"itemSets":{}}"#,
            Self::NotJson => "pas du json",
            Self::JsonNull => "null",
            Self::ArrayBody => "[]",
            Self::NoSummonerId => r#"{"summonerId":null,"accountId":888}"#,
            _ => "{}",
        }
    }

    pub fn kinds_for(route: Route) -> Vec<Self> {
        let mut kinds = if route.is_write() {
            vec![
                Self::Refused,
                Self::NotFound,
                Self::ConnError,
                Self::LostReply,
                Self::KilledBefore,
                Self::KilledAfter,
            ]
        } else {
            vec![
                Self::Refused,
                Self::NotFound,
                Self::ConnError,
                Self::KilledBefore,
            ]
        };
        match route {
            Route::InventoryGet => kinds.push(Self::EmptyObject),
            Route::SetsGet(_) => kinds.extend([
                Self::EmptyObject,
                Self::NullSets,
                Self::BadSets,
                Self::NotJson,
                Self::JsonNull,
                Self::ArrayBody,
            ]),
            Route::SummonerGet => kinds.push(Self::NoSummonerId),
            _ => {}
        }
        kinds
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ActionKind {
    CreatePage,
    DeletePage,
    AddSet,
    EditSet,
    DeleteSet,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Action {
    pub kind: ActionKind,
    pub nth: u8,
}

impl ActionKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::CreatePage => "création-page-perso",
            Self::DeletePage => "suppression-page-perso",
            Self::AddSet => "ajout-set-perso",
            Self::EditSet => "édition-set-perso",
            Self::DeleteSet => "suppression-set-perso",
        }
    }

    pub const fn single(self) -> bool {
        matches!(self, Self::CreatePage | Self::AddSet)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Events {
    pub fault: Option<(u8, Fault)>,
    pub action: Option<(u8, Action)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    PagesGet,
    PagesPost,
    InventoryGet,
    PageDelete(u64),
    PagePut(u64),
    SummonerGet,
    SetsGet(u64),
    SetsPut(u64),
    Unknown,
}

impl Route {
    fn parse(method: HttpMethod, path: &str) -> Self {
        let segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let id = |s: &str| s.parse::<u64>().ok();
        match (method, segs.as_slice()) {
            (HttpMethod::Get, ["lol-perks", "v1", "pages"]) => Self::PagesGet,
            (HttpMethod::Post, ["lol-perks", "v1", "pages"]) => Self::PagesPost,
            (HttpMethod::Get, ["lol-perks", "v1", "inventory"]) => Self::InventoryGet,
            (HttpMethod::Delete, ["lol-perks", "v1", "pages", n]) => {
                id(n).map_or(Self::Unknown, Self::PageDelete)
            }
            (HttpMethod::Put, ["lol-perks", "v1", "pages", n]) => {
                id(n).map_or(Self::Unknown, Self::PagePut)
            }
            (HttpMethod::Get, ["lol-summoner", "v1", "current-summoner"]) => Self::SummonerGet,
            (HttpMethod::Get, ["lol-item-sets", "v1", "item-sets", n, "sets"]) => {
                id(n).map_or(Self::Unknown, Self::SetsGet)
            }
            (HttpMethod::Put, ["lol-item-sets", "v1", "item-sets", n, "sets"]) => {
                id(n).map_or(Self::Unknown, Self::SetsPut)
            }
            _ => Self::Unknown,
        }
    }

    pub const fn is_write(self) -> bool {
        matches!(
            self,
            Self::PagesPost | Self::PageDelete(_) | Self::PagePut(_) | Self::SetsPut(_)
        )
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PagesGet => "GET /lol-perks/v1/pages",
            Self::PagesPost => "POST /lol-perks/v1/pages",
            Self::InventoryGet => "GET /lol-perks/v1/inventory",
            Self::PageDelete(_) => "DELETE /lol-perks/v1/pages/{id}",
            Self::PagePut(_) => "PUT /lol-perks/v1/pages/{id}",
            Self::SummonerGet => "GET /lol-summoner/v1/current-summoner",
            Self::SetsGet(_) => "GET /lol-item-sets/v1/item-sets/{id}/sets",
            Self::SetsPut(_) => "PUT /lol-item-sets/v1/item-sets/{id}/sets",
            Self::Unknown => "?",
        }
    }
}

pub enum Reply {
    Ready(Result<LocalResponse, CoreError>),
    Hang,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub pages: Vec<Page>,
    pub owned: usize,
    pub next_id: u64,
    pub sets: Option<Value>,
    pub events: Events,
    pub log: Option<Vec<String>>,
    pub requests: usize,
    pub writes: usize,
    pub puts: usize,
    pub legit: usize,
    pub hits: Hits,
    pub deleted_player: Vec<String>,
    pub imports: usize,
    pub fault_route: Option<Route>,
    pub fault_applied: bool,
    pub action_route: Option<Route>,
    pub action_applied: bool,
    pub unknown_endpoint: bool,
}

fn resp(status: u16, body: impl Into<String>) -> LocalResponse {
    LocalResponse {
        status,
        body: body.into(),
    }
}

fn conn_error() -> CoreError {
    CoreError::Http {
        url: String::from("fake"),
        message: String::from("connexion perdue"),
    }
}

fn tagged(doc: Option<&Value>) -> Vec<&Value> {
    doc.and_then(|d| d.get("itemSets"))
        .and_then(Value::as_array)
        .map(|sets| sets.iter().filter(|s| s.get(TAG).is_some()).collect())
        .unwrap_or_default()
}

fn title(set: &Value) -> &str {
    set.get("title")
        .and_then(Value::as_str)
        .unwrap_or("(sans titre)")
}

impl World {
    pub fn taken(&self) -> usize {
        self.pages
            .iter()
            .filter(|p| p.editable && p.deletable)
            .count()
    }

    fn note(&mut self, text: impl FnOnce() -> String) {
        if let Some(log) = &mut self.log {
            let line = text();
            if !line.is_empty() {
                log.push(line);
            }
        }
    }

    fn hit(&mut self, rule: Rule, scio_named: bool) {
        let slot = &mut self.hits[rule as usize];
        *slot = Some(slot.unwrap_or(false) || scio_named);
    }

    pub fn describe(&self, runes: bool) -> String {
        let pages: Vec<String> = self
            .pages
            .iter()
            .map(|p| {
                let kind = match (p.owner, p.editable && p.deletable) {
                    (Owner::Scio, _) => "Scio",
                    (Owner::Player, true) => "perso",
                    (Owner::Player, false) => "perso verrouillée",
                };
                let cur = if p.current { ", courante" } else { "" };
                format!("#{} « {} » ({kind}{cur})", p.id, p.name)
            })
            .collect();
        let sets = self.sets.as_ref().map_or_else(
            || String::from("item sets : aucun document (404)"),
            |doc| {
                let list = doc.get("itemSets").and_then(Value::as_array);
                let names: Vec<String> = list
                    .into_iter()
                    .flatten()
                    .map(|s| {
                        let who = if s.get(TAG).is_some() {
                            "perso"
                        } else {
                            "Scio"
                        };
                        format!("« {} » ({who})", title(s))
                    })
                    .collect();
                format!("item sets : [{}]", names.join(", "))
            },
        );
        if !runes {
            return sets;
        }
        format!(
            "pages [{}], {} emplacements possédés ({} occupés)",
            pages.join(", "),
            self.owned,
            self.taken()
        )
    }

    pub fn begin_import(&mut self) {
        self.imports += 1;
        self.deleted_player.clear();
        let n = self.imports;
        self.note(|| format!("Import n°{n}."));
    }

    pub fn end_import(&mut self, res: &Option<Result<String, CoreError>>) {
        let n = self.imports;
        let outcome = match res {
            Some(Ok(name)) => format!("succès « {name} »"),
            Some(Err(err)) => format!("échec ({err})"),
            None => String::from("interrompu (application fermée)"),
        };
        self.note(|| format!("Fin de l'import n°{n} : {outcome}."));
        let scio_page = self.pages.iter().any(|p| p.owner == Owner::Scio);
        if !self.deleted_player.is_empty() && !scio_page {
            let names = format!("« {} »", self.deleted_player.join(" », « "));
            let scio_named = self.deleted_player.iter().any(|n| n.starts_with("Scio"));
            self.hit(Rule::R2, scio_named);
            self.note(|| {
                format!(
                    "VIOLATION R2 : Scio a supprimé la page perso {names} pendant cet import et aucune page Scio n'existe à la fin : le joueur a perdu une page sans contrepartie."
                )
            });
        }
    }

    pub fn handle(&mut self, method: HttpMethod, path: &str, body: Option<&str>) -> Reply {
        let k = self.requests;
        self.requests += 1;
        let route = Route::parse(method, path);
        if route == Route::Unknown {
            self.unknown_endpoint = true;
            return Reply::Ready(Ok(resp(404, "")));
        }
        if let Some((ak, action)) = self.events.action
            && usize::from(ak) == k
        {
            self.action_route = Some(route);
            self.action_applied = self.apply_action(action);
        }
        if route.is_write() {
            self.writes += 1;
        }
        self.note(|| {
            format!(
                "Requête n°{k} de Scio : {} {path}",
                format!("{method:?}").to_uppercase()
            )
        });
        let mut fault = None;
        if let Some((fk, f)) = self.events.fault
            && usize::from(fk) == k
        {
            self.fault_route = Some(route);
            if Fault::kinds_for(route).contains(&f) {
                self.fault_applied = true;
                fault = Some(f);
                self.note(|| format!("  panne injectée : {}", f.name()));
            }
        }
        let reply = self.serve(route, body, fault);
        self.note(|| match &reply {
            Reply::Ready(Ok(r)) => format!("  réponse reçue par Scio : HTTP {}", r.status),
            Reply::Ready(Err(_)) => String::from("  Scio ne reçoit qu'une erreur de connexion"),
            Reply::Hang => String::from("  plus aucune réponse : l'application est fermée"),
        });
        reply
    }

    fn serve(&mut self, route: Route, body: Option<&str>, fault: Option<Fault>) -> Reply {
        match fault {
            Some(Fault::Refused) => return Reply::Ready(Ok(resp(500, ""))),
            Some(Fault::NotFound) => return Reply::Ready(Ok(resp(404, ""))),
            Some(Fault::ConnError) => return Reply::Ready(Err(conn_error())),
            Some(Fault::KilledBefore) => return Reply::Hang,
            _ => {}
        }
        let real = self.dispatch(route, body);
        match fault {
            Some(Fault::LostReply) => Reply::Ready(Err(conn_error())),
            Some(Fault::KilledAfter) => Reply::Hang,
            Some(f) => Reply::Ready(Ok(resp(200, f.override_body()))),
            None => Reply::Ready(Ok(real)),
        }
    }

    fn dispatch(&mut self, route: Route, body: Option<&str>) -> LocalResponse {
        match route {
            Route::PagesGet => {
                let pages: Vec<Value> = self
                    .pages
                    .iter()
                    .map(|p| {
                        json!({"id": p.id, "name": p.name, "current": p.current,
                            "isDeletable": p.deletable, "isEditable": p.editable,
                            "primaryStyleId": 8100, "isActive": true})
                    })
                    .collect();
                resp(200, Value::Array(pages).to_string())
            }
            Route::InventoryGet => resp(200, json!({"ownedPageCount": self.owned}).to_string()),
            Route::SummonerGet => resp(
                200,
                json!({"summonerId": SUMMONER_ID, "accountId": ACCOUNT_ID}).to_string(),
            ),
            Route::PagesPost => self.post_page(body),
            Route::PageDelete(id) => self.delete_page(id),
            Route::PagePut(id) => self.put_page(id, body),
            Route::SetsGet(id) => match (&self.sets, id == SUMMONER_ID) {
                (Some(doc), true) => resp(200, doc.to_string()),
                _ => resp(404, ""),
            },
            Route::SetsPut(id) => self.put_sets(id, body),
            Route::Unknown => resp(404, ""),
        }
    }

    fn set_current(&mut self, id: u64) {
        for p in &mut self.pages {
            p.current = p.id == id;
        }
    }

    fn post_page(&mut self, body: Option<&str>) -> LocalResponse {
        let parsed: Option<Value> = body.and_then(|b| serde_json::from_str(b).ok());
        let Some(name) = parsed.as_ref().and_then(|v| v["name"].as_str()) else {
            return resp(400, "");
        };
        if self.taken() >= self.owned {
            self.note(|| {
                format!("  le client refuse la création de « {name} » : aucun emplacement libre")
            });
            return resp(400, "");
        }
        let id = self.next_id;
        self.next_id += 1;
        let current = parsed.as_ref().is_some_and(|v| v["current"] == true);
        self.pages.push(Page {
            id,
            name: name.to_owned(),
            editable: true,
            deletable: true,
            current: false,
            owner: Owner::Scio,
        });
        if current {
            self.set_current(id);
        }
        self.note(|| format!("  effet : page Scio #{id} « {name} » créée et courante"));
        resp(200, json!({"id": id}).to_string())
    }

    fn judge_sacrifice(&mut self, page: &Page, how: &str) -> Option<String> {
        if page.owner != Owner::Player {
            return None;
        }
        let scio_page = self.pages.iter().any(|p| p.owner == Owner::Scio);
        let free_slot = self.taken() < self.owned;
        if !(scio_page || free_slot) {
            self.legit += 1;
            return None;
        }
        let why = if scio_page {
            "qu'une page Scio existait déjà"
        } else {
            "qu'un emplacement était libre"
        };
        self.hit(Rule::R1, page.name.starts_with("Scio"));
        Some(format!(
            "VIOLATION R1 : {how} la page perso « {} » alors {why} (sacrifice inutile).",
            page.name
        ))
    }

    fn delete_page(&mut self, id: u64) -> LocalResponse {
        let Some(pos) = self.pages.iter().position(|p| p.id == id) else {
            return resp(404, "");
        };
        if !self.pages[pos].deletable {
            return resp(400, "");
        }
        let page = self.pages[pos].clone();
        let verdict = self.judge_sacrifice(&page, "Scio supprime");
        if page.owner == Owner::Player {
            self.deleted_player.push(page.name.clone());
        }
        let _ = self.pages.remove(pos);
        self.note(|| format!("  effet : page #{id} « {} » supprimée", page.name));
        self.note(|| verdict.unwrap_or_default());
        resp(204, "")
    }

    fn put_page(&mut self, id: u64, body: Option<&str>) -> LocalResponse {
        let Some(pos) = self.pages.iter().position(|p| p.id == id) else {
            return resp(404, "");
        };
        let parsed: Option<Value> = body.and_then(|b| serde_json::from_str(b).ok());
        let Some(name) = parsed.as_ref().and_then(|v| v["name"].as_str()) else {
            return resp(400, "");
        };
        if !self.pages[pos].editable {
            return resp(400, "");
        }
        let page = self.pages[pos].clone();
        let verdict = self.judge_sacrifice(&page, "Scio écrase");
        self.pages[pos].name = name.to_owned();
        self.pages[pos].owner = Owner::Scio;
        if parsed.as_ref().is_some_and(|v| v["current"] == true) {
            self.set_current(id);
        }
        self.note(|| format!("  effet : page #{id} réécrite en place « {name} » (désormais Scio)"));
        self.note(|| verdict.unwrap_or_default());
        resp(200, "{}")
    }

    fn put_sets(&mut self, id: u64, body: Option<&str>) -> LocalResponse {
        let parsed: Option<Value> = body.and_then(|b| serde_json::from_str(b).ok());
        let (true, Some(doc)) = (id == SUMMONER_ID, parsed) else {
            return resp(if id == SUMMONER_ID { 400 } else { 404 }, "");
        };
        self.puts += 1;
        let verdict = self.judge_sets(&doc);
        self.note(|| {
            format!(
                "  effet : document d'item sets remplacé ({} sets perso conservés)",
                tagged(Some(&doc)).len()
            )
        });
        self.note(|| verdict.unwrap_or_default());
        self.sets = Some(doc);
        resp(200, "{}")
    }

    fn judge_sets(&mut self, after: &Value) -> Option<String> {
        let before = tagged(self.sets.as_ref());
        let after_tagged = tagged(Some(after));
        let mut problems = Vec::new();
        for b in &before {
            match after_tagged.iter().find(|a| a[TAG] == b[TAG]) {
                None => problems.push(format!("set perso « {} » perdu", title(b))),
                Some(a) if a != b => problems.push(format!("set perso « {} » modifié", title(b))),
                Some(_) => {}
            }
        }
        let tags_before: Vec<&Value> = before.iter().map(|s| &s[TAG]).collect();
        let kept_after: Vec<&Value> = after_tagged
            .iter()
            .map(|s| &s[TAG])
            .filter(|t| tags_before.contains(t))
            .collect();
        let kept_before: Vec<&Value> = tags_before
            .iter()
            .copied()
            .filter(|t| kept_after.contains(t))
            .collect();
        if kept_before != kept_after {
            problems.push(String::from("ordre des sets perso modifié"));
        }
        if problems.is_empty() {
            return None;
        }
        self.hit(Rule::S1, false);
        Some(format!(
            "VIOLATION S1 : le PUT d'item sets de Scio laisse le joueur avec : {}.",
            problems.join(", ")
        ))
    }

    pub fn apply_action(&mut self, action: Action) -> bool {
        let nth = usize::from(action.nth);
        let done = match action.kind {
            ActionKind::CreatePage => self.player_creates_page(),
            ActionKind::DeletePage => self.player_deletes_page(nth),
            ActionKind::AddSet => self.player_adds_set(),
            ActionKind::EditSet | ActionKind::DeleteSet => {
                self.player_changes_set(action.kind, nth)
            }
        };
        if done {
            self.note(|| {
                format!(
                    "Le joueur agit dans le client : {} (n°{nth}).",
                    action.kind.name()
                )
            });
        }
        done
    }

    fn player_creates_page(&mut self) -> bool {
        if self.taken() >= self.owned {
            return false;
        }
        self.pages.push(Page {
            id: self.next_id,
            name: String::from("Perso nouvelle"),
            editable: true,
            deletable: true,
            current: false,
            owner: Owner::Player,
        });
        self.next_id += 1;
        true
    }

    fn player_deletes_page(&mut self, nth: usize) -> bool {
        let pos = self
            .pages
            .iter()
            .enumerate()
            .filter(|(_, p)| p.owner == Owner::Player && p.deletable)
            .map(|(i, _)| i)
            .nth(nth);
        pos.is_some_and(|i| {
            let _ = self.pages.remove(i);
            true
        })
    }

    fn player_adds_set(&mut self) -> bool {
        let set = json!({"uid": "guid-added", "title": "Perso ajouté", "blocks": [], TAG: "pa"});
        let doc = self
            .sets
            .get_or_insert_with(|| json!({"accountId": ACCOUNT_ID, "itemSets": []}));
        doc["itemSets"].as_array_mut().is_some_and(|sets| {
            sets.push(set);
            true
        })
    }

    fn player_changes_set(&mut self, kind: ActionKind, nth: usize) -> bool {
        let Some(sets) = self
            .sets
            .as_mut()
            .and_then(|d| d.get_mut("itemSets"))
            .and_then(Value::as_array_mut)
        else {
            return false;
        };
        let Some(pos) = sets
            .iter()
            .enumerate()
            .filter(|(_, s)| s.get(TAG).is_some())
            .map(|(i, _)| i)
            .nth(nth)
        else {
            return false;
        };
        if kind == ActionKind::DeleteSet {
            let _ = sets.remove(pos);
        } else {
            let edited = format!("{} (édité)", title(&sets[pos]));
            sets[pos]["title"] = json!(edited);
            sets[pos]["editedByPlayer"] = json!(true);
        }
        true
    }
}

#[derive(Debug)]
pub struct FakeApi {
    world: Mutex<World>,
}

impl FakeApi {
    pub const fn new(world: World) -> Self {
        Self {
            world: Mutex::new(world),
        }
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl LocalApiClient for FakeApi {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let path = req.url.find("/lol-").map_or(req.url, |i| &req.url[i..]);
        let reply = self.world().handle(req.method, path, req.json_body);
        match reply {
            Reply::Ready(result) => Box::pin(std::future::ready(result)),
            Reply::Hang => Box::pin(std::future::pending()),
        }
    }
}
