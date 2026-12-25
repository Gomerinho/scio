use std::sync::{Arc, Mutex};

use scio_core::connector::LiveConnectorCoordinator;
use scio_core::error::CoreError;
use scio_core::http::{BoxFuture, HttpMethod, LocalApiClient, LocalRequest, LocalResponse};
use scio_core::lcu::item_sets::{LcuItemSetBlock, LcuItemSetItem, LcuItemSetPayload};
use scio_core::meta::types::RunePageRecommendation;
use serde_json::{Value, json};
use tempfile::NamedTempFile;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Clone)]
struct RecordedCall {
    method: HttpMethod,
    path: String,
    body: Option<String>,
}

#[derive(Debug)]
struct SimLcuState {
    pages: Vec<Value>,
    item_sets_status: u16,
    item_sets_body: String,
    calls: Vec<RecordedCall>,
}

#[derive(Debug)]
struct SimLcu {
    state: Mutex<SimLcuState>,
}

impl SimLcu {
    const fn new(pages: Vec<Value>, item_sets_status: u16, item_sets_body: String) -> Self {
        Self {
            state: Mutex::new(SimLcuState {
                pages,
                item_sets_status,
                item_sets_body,
                calls: Vec::new(),
            }),
        }
    }

    fn calls(&self) -> Vec<RecordedCall> {
        self.state
            .lock()
            .map_or_default(|guard| guard.calls.clone())
    }

    fn pages(&self) -> Vec<Value> {
        self.state
            .lock()
            .map_or_default(|guard| guard.pages.clone())
    }

    fn item_sets_body(&self) -> String {
        self.state
            .lock()
            .map_or_default(|guard| guard.item_sets_body.clone())
    }
}

fn route_path(url: &str) -> String {
    url.find("/lol-")
        .map_or_else(|| url.to_owned(), |idx| url[idx..].to_owned())
}

fn parse_written_page(body: Option<&str>, id: u64) -> Value {
    let mut written: Value = body
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_else(|| json!({}));
    if let Value::Object(ref mut obj) = written {
        let _ = obj.insert(String::from("id"), json!(id));
        let _ = obj.insert(String::from("isEditable"), json!(true));
        let _ = obj.insert(String::from("isDeletable"), json!(true));
    }
    written
}

fn clear_current_pages(pages: &mut [Value]) {
    for existing in pages {
        if let Value::Object(obj) = existing {
            let _ = obj.insert(String::from("current"), json!(false));
        }
    }
}

fn handle_perk_write(
    state: &mut SimLcuState,
    method: HttpMethod,
    path: &str,
    body: Option<&str>,
) -> LocalResponse {
    if method == HttpMethod::Post {
        let next_id = state
            .pages
            .iter()
            .filter_map(|p| p.get("id").and_then(Value::as_u64))
            .max()
            .unwrap_or(0)
            + 1;
        let written = parse_written_page(body, next_id);
        clear_current_pages(&mut state.pages);
        state.pages.push(written.clone());
        return LocalResponse {
            status: 200,
            body: written.to_string(),
        };
    }
    let id: u64 = path
        .trim_start_matches("/lol-perks/v1/pages/")
        .parse()
        .unwrap_or(0);
    let written = parse_written_page(body, id);
    clear_current_pages(&mut state.pages);
    for existing in &mut state.pages {
        if existing.get("id").and_then(Value::as_u64) == Some(id) {
            *existing = written.clone();
        }
    }
    LocalResponse {
        status: 200,
        body: written.to_string(),
    }
}

fn handle_sim_request(
    state: &mut SimLcuState,
    method: HttpMethod,
    path: &str,
    body: Option<&str>,
) -> LocalResponse {
    match (method, path) {
        (HttpMethod::Get, "/lol-perks/v1/pages") => LocalResponse {
            status: 200,
            body: Value::Array(state.pages.clone()).to_string(),
        },
        (HttpMethod::Post, "/lol-perks/v1/pages") => handle_perk_write(state, method, path, body),
        (HttpMethod::Put, p) if p.starts_with("/lol-perks/v1/pages/") => {
            handle_perk_write(state, method, p, body)
        }
        (HttpMethod::Get, "/lol-summoner/v1/current-summoner") => LocalResponse {
            status: 200,
            body: r#"{"summonerId":777,"accountId":777}"#.to_owned(),
        },
        (HttpMethod::Get, "/lol-item-sets/v1/item-sets/777/sets") => LocalResponse {
            status: state.item_sets_status,
            body: state.item_sets_body.clone(),
        },
        (HttpMethod::Put, "/lol-item-sets/v1/item-sets/777/sets") => {
            if let Some(raw) = body {
                raw.clone_into(&mut state.item_sets_body);
                state.item_sets_status = 200;
            }
            LocalResponse {
                status: 200,
                body: String::new(),
            }
        }
        (HttpMethod::Patch, "/lol-champ-select/v1/session/my-selection") => LocalResponse {
            status: 204,
            body: String::new(),
        },
        _ => LocalResponse {
            status: 404,
            body: String::new(),
        },
    }
}

impl LocalApiClient for SimLcu {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let path = route_path(req.url);
        let resp = self.state.lock().map_or_else(
            |_| LocalResponse {
                status: 500,
                body: String::new(),
            },
            |mut guard| {
                guard.calls.push(RecordedCall {
                    method: req.method,
                    path: path.clone(),
                    body: req.json_body.map(str::to_owned),
                });
                handle_sim_request(&mut guard, req.method, &path, req.json_body)
            },
        );
        Box::pin(async move { Ok(resp) })
    }
}

fn coordinator_for(lcu: &Arc<SimLcu>, lock: &NamedTempFile) -> LiveConnectorCoordinator {
    let cloned = Arc::clone(lcu);
    let api: Arc<dyn LocalApiClient> = cloned;
    LiveConnectorCoordinator::new(api, Some(lock.path().to_path_buf()), None)
}

fn temp_lockfile() -> TestResult<NamedTempFile> {
    let file = NamedTempFile::new()?;
    std::fs::write(file.path(), "LeagueClient:1:29999:secret:https")?;
    Ok(file)
}

fn valid_rune_page() -> RunePageRecommendation {
    RunePageRecommendation {
        name: String::from("Ahri vs Syndra"),
        primary_style_id: 8100,
        sub_style_id: 8200,
        selected_perk_ids: vec![8112, 8139, 8138, 8106, 8226, 8210],
        stat_shard_ids: vec![5005, 5008, 5001],
        win_rate: 0.52,
        pick_rate: 0.4,
        games: 1000,
        score: 0.6,
        matchup_specific: true,
    }
}

fn valid_item_set() -> LcuItemSetPayload {
    LcuItemSetPayload {
        uid: String::from("scio-active-item-set"),
        title: String::from("Scio • Ahri"),
        set_type: String::from("custom"),
        map: String::from("any"),
        mode: String::from("any"),
        associated_champions: vec![103],
        associated_maps: vec![11],
        blocks: vec![LcuItemSetBlock {
            block_type: String::from("Cœur"),
            items: vec![LcuItemSetItem {
                id: String::from("3118"),
                count: 1,
            }],
        }],
        sortrank: 0,
        started_from: String::from("blank"),
        is_global_for_champions: false,
        is_global_for_maps: false,
    }
}

fn personal_page(id: u64, name: &str, is_editable: bool, is_deletable: bool) -> Value {
    json!({
        "id": id,
        "name": name,
        "isEditable": is_editable,
        "isDeletable": is_deletable,
        "isTemporary": false,
        "current": false,
        "ownerTag": "player"
    })
}

#[tokio::test]
async fn r1_and_v0_runes_never_delete_or_overwrite_personal_pages() -> TestResult {
    let lock = temp_lockfile()?;
    let initial = vec![
        personal_page(10, "Ma page perso", true, true),
        personal_page(11, "Scion Top", true, true),
        personal_page(12, "Scio • Verrouillée", false, true),
        personal_page(13, "Scio • Non supprimable", true, false),
    ];
    let lcu = Arc::new(SimLcu::new(
        initial.clone(),
        200,
        r#"{"itemSets":[]}"#.to_owned(),
    ));
    let mut coord = coordinator_for(&lcu, &lock);

    let first = coord.import_runes(&valid_rune_page(), None).await?;
    assert!(first.starts_with("Scio •"));
    let second = coord.import_runes(&valid_rune_page(), None).await?;
    assert_eq!(first, second);

    let calls = lcu.calls();
    assert!(!calls.iter().any(|c| c.method == HttpMethod::Delete));
    let pages = lcu.pages();
    assert_eq!(pages.len(), 5);
    for expected in &initial {
        let id = expected.get("id").and_then(Value::as_u64);
        let kept = pages
            .iter()
            .find(|p| p.get("id").and_then(Value::as_u64) == id);
        assert_eq!(kept.and_then(|p| p.get("ownerTag")), Some(&json!("player")));
        assert_eq!(kept.and_then(|p| p.get("name")), expected.get("name"));
    }
    let scio_page = pages
        .iter()
        .find(|p| p.get("ownerTag").is_none())
        .ok_or("page Scio absente")?;
    assert_eq!(scio_page.get("isTemporary"), Some(&json!(true)));
    assert_eq!(scio_page.get("current"), Some(&json!(true)));
    Ok(())
}

#[tokio::test]
async fn s1_item_sets_preserve_personal_sets_and_reject_corrupt_reads() -> TestResult {
    let lock = temp_lockfile()?;
    let personal_a = json!({"title": "Perso sans uid", "sortrank": 99, "custom": [1, 2]});
    let personal_b = json!({"uid": "dup", "title": "Scion build", "sortrank": 50});
    let personal_c = json!({"uid": "dup", "title": "Perso 2", "sortrank": 10});
    let initial = json!({
        "accountId": 777,
        "itemSets": [
            personal_a.clone(),
            {"uid": "scio-old", "title": "Scio • Ancien", "blocks": []},
            personal_b.clone(),
            personal_c.clone()
        ]
    });
    let lcu = Arc::new(SimLcu::new(Vec::new(), 200, initial.to_string()));
    let mut coord = coordinator_for(&lcu, &lock);

    let _ = coord
        .import_item_sets(&[valid_item_set()], None, None)
        .await?;
    let after: Value = serde_json::from_str(&lcu.item_sets_body())?;
    let sets = after
        .get("itemSets")
        .and_then(Value::as_array)
        .ok_or("itemSets absent")?;
    assert_eq!(sets.len(), 4);
    assert_eq!(sets[0], personal_a);
    assert_eq!(sets[1], personal_b);
    assert_eq!(sets[2], personal_c);
    assert_eq!(sets[3].get("uid"), Some(&json!("scio-active-item-set")));

    for (status, bad_body) in [
        (404_u16, String::new()),
        (200, "not-json".to_owned()),
        (200, "{}".to_owned()),
        (200, r#"{"itemSets":null}"#.to_owned()),
    ] {
        let bad_lcu = Arc::new(SimLcu::new(Vec::new(), status, bad_body));
        let mut bad_coord = coordinator_for(&bad_lcu, &lock);
        assert!(
            bad_coord
                .import_item_sets(&[valid_item_set()], None, None)
                .await
                .is_err()
        );
        assert!(!bad_lcu.calls().iter().any(|c| c.method == HttpMethod::Put));
    }
    Ok(())
}

#[tokio::test]
async fn v0_invalid_imports_send_zero_requests_and_spells_only_send_spell_ids() -> TestResult {
    let lock = temp_lockfile()?;
    let lcu = Arc::new(SimLcu::new(
        Vec::new(),
        200,
        r#"{"itemSets":[]}"#.to_owned(),
    ));
    let mut coord = coordinator_for(&lcu, &lock);

    let mut bad_runes = valid_rune_page();
    bad_runes.selected_perk_ids = vec![8112, 8112];
    assert!(coord.import_runes(&bad_runes, None).await.is_err());
    assert!(coord.import_item_sets(&[], None, None).await.is_err());
    assert!(coord.import_summoner_spells([4, 4]).await.is_err());
    assert!(coord.import_summoner_spells([0, 4]).await.is_err());
    assert!(coord.import_summoner_spells([4, 0]).await.is_err());
    assert!(lcu.calls().is_empty());

    coord.import_summoner_spells([4, 14]).await?;
    let calls = lcu.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Patch);
    assert_eq!(calls[0].path, "/lol-champ-select/v1/session/my-selection");
    let body: Value = serde_json::from_str(calls[0].body.as_deref().unwrap_or(""))?;
    let obj = body.as_object().ok_or("objet JSON attendu")?;
    assert_eq!(obj.len(), 2);
    assert_eq!(obj.get("spell1Id"), Some(&json!(4)));
    assert_eq!(obj.get("spell2Id"), Some(&json!(14)));
    Ok(())
}
