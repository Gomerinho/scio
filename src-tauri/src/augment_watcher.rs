#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use scio_core::augment_vision::lexicon::{AugmentLexicon, load_en_names};
use scio_core::augment_vision::locator::{
    Band, CardSpan, Region, band_region, card_permille, hovered_card, locate_cards,
    reroll_available,
};
use scio_core::augment_vision::title::{ocr_image, same_title, title_crop};
use scio_core::augment_vision::watch::{AugmentWatch, DetectedAugments, Reading};
use scio_core::augment_vision::{Frame, GrayImage};
use scio_core::config::DataSourceMode;
use scio_core::connector::apply_live_snapshot;
use scio_core::data::types::{AugmentPool, PatchDatabase};
use scio_core::error::CoreError;
use scio_core::http::ReqwestHttpClient;
use scio_core::state::{AppPhase, GameMode, OfferedCard};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;
use tracing::{info, warn};

use crate::connectors::merge_detected_augments;
use crate::ocr::TitleReader;
use crate::window::win32::{CapturedFrame, capture_game_region, game_client_size, game_cursor};
use crate::{AppController, builtin_db, emit_snapshot};

const IDLE_TICK: Duration = Duration::from_millis(400);
const OPEN_TICK: Duration = Duration::from_millis(250);
const RETRY_DELAY: Duration = Duration::from_mins(1);
const MAX_READ_ATTEMPTS: u8 = 3;
const UNREADABLE_NOTE: &str =
    "Cartes repérées mais titres illisibles : choisis les augments à la main";
const OCR_UNAVAILABLE_NOTE: &str = "Reconnaissance de texte Windows indisponible : ajoute une langue avec OCR dans les paramètres Windows";

struct MayhemContext {
    in_game: bool,
    pool: AugmentPool,
    db: Arc<PatchDatabase>,
}

#[derive(Debug, Clone)]
struct Slot {
    crop: GrayImage,
    id: Option<u32>,
    lines: Vec<String>,
    attempts: u8,
}

type Slots = [Option<Slot>; 3];
type EnglishNames = BTreeMap<u32, String>;
type NamesTask = JoinHandle<Result<EnglishNames, CoreError>>;

struct Scan {
    reading: Option<Reading>,
    slots: Slots,
    ocr_error: Option<String>,
}

struct Reader<'a> {
    lexicon: &'a AugmentLexicon,
    engine: &'a Mutex<Option<TitleReader>>,
    allow_init: bool,
    client_height: u32,
    error: Option<String>,
}

struct LexiconState {
    patch: String,
    pool: AugmentPool,
    lexicon: Arc<AugmentLexicon>,
    complete: bool,
}

struct WatcherState {
    watch: AugmentWatch,
    slots: Slots,
    lexicon: Option<LexiconState>,
    names_task: Option<NamesTask>,
    names_retry_at: Option<Instant>,
    engine: Arc<Mutex<Option<TitleReader>>>,
    engine_retry_at: Option<Instant>,
    note: Option<String>,
    warned: bool,
    active: bool,
    published: DetectedAugments,
}

fn read_context(controller: &AppController) -> Option<MayhemContext> {
    controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            let Some(pool) = snap
                .game_mode
                .and_then(GameMode::augment_pool)
                .filter(|_| rt.active_data_source == DataSourceMode::Live)
            else {
                return Ok(None);
            };
            let game = snap.in_game.as_ref();
            Ok(Some(MayhemContext {
                pool,
                in_game: snap.phase == AppPhase::InGame && game.is_some_and(|g| g.mayhem.is_some()),
                db: rt.patch_db.as_ref().map_or_else(builtin_db, Arc::clone),
            }))
        })
        .ok()
        .flatten()
}

fn publish(app: &AppHandle, controller: &AppController, detected: Option<DetectedAugments>) {
    let updated = controller.with_runtime(|rt| {
        rt.detected_augments = detected;
        if rt.active_data_source != DataSourceMode::Live {
            return Ok(None);
        }
        let mut next = rt.machine.snapshot().clone();
        merge_detected_augments(&mut next, rt.detected_augments.as_ref());
        let changed = apply_live_snapshot(&mut rt.machine, next)?;
        Ok(changed.then(|| rt.machine.snapshot().clone()))
    });
    if let Ok(Some(snapshot)) = updated
        && let Err(err) = emit_snapshot(app, &snapshot)
    {
        warn!(%err, "impossible de diffuser les augments détectés");
    }
}

fn grab(band: Band, client: (u32, u32)) -> Option<(Region, CapturedFrame)> {
    let region = band_region(band, client.0, client.1);
    let frame = capture_game_region(
        i32::try_from(region.x).ok()?,
        i32::try_from(region.y).ok()?,
        i32::try_from(region.width).ok()?,
        i32::try_from(region.height).ok()?,
    )?;
    Some((region, frame))
}

const fn frame_of(captured: &CapturedFrame) -> Frame<'_> {
    Frame {
        width: captured.width,
        height: captured.height,
        bgra: captured.bgra.as_slice(),
    }
}

impl Reader<'_> {
    fn lines(&mut self, crop: &GrayImage) -> Vec<String> {
        let Ok(mut engine) = self.engine.lock() else {
            return Vec::new();
        };
        if engine.is_none() && self.allow_init {
            match TitleReader::new() {
                Ok(created) => *engine = Some(created),
                Err(err) => self.error = Some(err.to_string()),
            }
        }
        let Some(reader) = engine.as_ref() else {
            return Vec::new();
        };
        reader
            .read(&ocr_image(crop, self.client_height))
            .unwrap_or_else(|err| {
                self.error = Some(err.to_string());
                Vec::new()
            })
    }

    fn read_slot(&mut self, previous: Option<&Slot>, crop: GrayImage) -> Slot {
        let unchanged = previous.filter(|prev| same_title(&prev.crop, &crop));
        if let Some(prev) = unchanged
            && (prev.id.is_some() || prev.attempts >= MAX_READ_ATTEMPTS)
        {
            return Slot {
                crop,
                ..prev.clone()
            };
        }
        let lines = self.lines(&crop);
        Slot {
            id: self.lexicon.identify(&lines),
            attempts: unchanged.map_or(0, |prev| prev.attempts) + 1,
            lines,
            crop,
        }
    }
}

fn scan(
    previous: &Slots,
    reader: &mut Reader<'_>,
    client: (u32, u32),
) -> Option<(Option<Reading>, Slots)> {
    let (origin, band) = grab(Band::Locator, client)?;
    let Some(spans) = locate_cards(&frame_of(&band), client.1) else {
        return Some((None, previous.clone()));
    };
    let (_, titles) = grab(Band::Title, client)?;
    let (_, rerolls) = grab(Band::Reroll, client)?;
    let (title_frame, reroll_frame) = (frame_of(&titles), frame_of(&rerolls));
    let mut slots: Slots = [None, None, None];
    for (index, span) in spans.iter().enumerate() {
        let crop = title_crop(&title_frame, *span, client.1)?;
        slots[index] = Some(reader.read_slot(previous[index].as_ref(), crop));
    }
    let ids = [0, 1, 2].map(|i| slots[i].as_ref().and_then(|slot| slot.id));
    let cards = spans.map(|span| OfferedCard {
        reroll_available: reroll_available(&reroll_frame, span, client.1),
        ..card(span, origin.x, client)
    });
    let hovered = game_cursor().and_then(|(x, y)| {
        hovered_card(
            &spans,
            (i64::from(x) - i64::from(origin.x), i64::from(y)),
            client.1,
        )
    });
    Some((
        Some(Reading {
            ids,
            cards,
            hovered,
        }),
        slots,
    ))
}

fn card(span: CardSpan, origin_x: u32, client: (u32, u32)) -> OfferedCard {
    let (center_permille, width_permille) = card_permille(span, origin_x, client);
    OfferedCard {
        center_permille,
        width_permille,
        reroll_available: false,
    }
}

fn scan_blocking(
    previous: &Slots,
    lexicon: &AugmentLexicon,
    engine: &Mutex<Option<TitleReader>>,
    allow_init: bool,
) -> Option<Scan> {
    let client = game_client_size()?;
    let mut reader = Reader {
        lexicon,
        engine,
        allow_init,
        client_height: client.1,
        error: None,
    };
    let (reading, slots) = scan(previous, &mut reader, client)?;
    Some(Scan {
        reading,
        slots,
        ocr_error: reader.error,
    })
}

impl WatcherState {
    fn new() -> Self {
        Self {
            watch: AugmentWatch::default(),
            slots: [None, None, None],
            lexicon: None,
            names_task: None,
            names_retry_at: None,
            engine: Arc::new(Mutex::new(None)),
            engine_retry_at: None,
            note: None,
            warned: false,
            active: false,
            published: DetectedAugments::default(),
        }
    }

    fn end_game(&mut self, app: &AppHandle, controller: &AppController) {
        if !self.active {
            return;
        }
        publish(app, controller, None);
        let engine = Arc::clone(&self.engine);
        *self = Self::new();
        self.engine = engine;
    }

    async fn ensure_lexicon(
        &mut self,
        db: &PatchDatabase,
        pool: AugmentPool,
        cache_dir: &Path,
        http: &ReqwestHttpClient,
    ) {
        if self
            .lexicon
            .as_ref()
            .is_none_or(|state| state.patch != db.patch || state.pool != pool)
        {
            self.set_lexicon(db, None, pool);
            self.names_task = None;
            self.names_retry_at = None;
        }
        if let Some(task) = self.names_task.take_if(|task| task.inner().is_finished()) {
            match task.await {
                Ok(Ok(names)) => self.set_lexicon(db, Some(&names), pool),
                failed => {
                    warn!(
                        ?failed,
                        "noms d'augments anglais indisponibles, noms français uniquement"
                    );
                    self.names_retry_at = Some(Instant::now() + RETRY_DELAY);
                }
            }
        }
        let complete = self.lexicon.as_ref().is_some_and(|state| state.complete);
        let due = self.names_retry_at.is_none_or(|at| Instant::now() >= at);
        if !complete && due && self.names_task.is_none() {
            let (cache_dir, patch, http) = (cache_dir.to_owned(), db.patch.clone(), http.clone());
            self.names_task = Some(tauri::async_runtime::spawn(async move {
                load_en_names(&cache_dir, &patch, &http).await
            }));
        }
    }

    fn set_lexicon(&mut self, db: &PatchDatabase, names: Option<&EnglishNames>, pool: AugmentPool) {
        let empty = EnglishNames::new();
        self.lexicon = Some(LexiconState {
            patch: db.patch.clone(),
            pool,
            lexicon: Arc::new(AugmentLexicon::new(db, names.unwrap_or(&empty), pool)),
            complete: names.is_some(),
        });
        self.slots = [None, None, None];
    }

    fn record_ocr_error(&mut self, error: Option<String>) {
        let Some(error) = error else {
            if !self.gave_up_reading() && self.engine.lock().is_ok_and(|engine| engine.is_some()) {
                self.note = None;
            }
            return;
        };
        self.engine_retry_at = Some(Instant::now() + RETRY_DELAY);
        self.note = Some(String::from(OCR_UNAVAILABLE_NOTE));
        if !self.warned {
            self.warned = true;
            warn!(%error, "reconnaissance de texte Windows indisponible, augments Mayhem non détectés");
        }
    }

    async fn step(&mut self, app: &AppHandle, controller: &AppController, db: &Arc<PatchDatabase>) {
        let Some(lexicon) = self
            .lexicon
            .as_ref()
            .map(|state| Arc::clone(&state.lexicon))
        else {
            return;
        };
        self.active = true;
        let allow_init = self.engine_retry_at.is_none_or(|at| Instant::now() >= at);
        let (previous, engine) = (self.slots.clone(), Arc::clone(&self.engine));
        let scanned = tauri::async_runtime::spawn_blocking(move || {
            scan_blocking(&previous, &lexicon, &engine, allow_init)
        })
        .await
        .ok()
        .flatten();
        let Some(scanned) = scanned else {
            return;
        };
        self.slots = scanned.slots;
        self.record_ocr_error(scanned.ocr_error);
        let was_open = self.watch.is_open();
        self.watch.observe(scanned.reading);
        if scanned.reading.is_none() && !self.watch.is_open() {
            self.slots = [None, None, None];
        }
        if !was_open && self.watch.is_open() {
            self.log_offer(db);
        }
        let unreadable = scanned.reading.is_some() && self.gave_up_reading();
        if unreadable && self.note.is_none() {
            warn!(lines = ?self.lines(), "cartes Mayhem repérées mais titres illisibles");
            self.note = Some(String::from(UNREADABLE_NOTE));
        }
        let mut detected = self.watch.resolve(db);
        detected.note.clone_from(&self.note);
        if detected != self.published {
            self.published = detected.clone();
            publish(app, controller, Some(detected));
        }
    }

    fn gave_up_reading(&self) -> bool {
        self.slots.iter().all(|slot| {
            slot.as_ref()
                .is_some_and(|slot| slot.id.is_none() && slot.attempts >= MAX_READ_ATTEMPTS)
        })
    }

    fn lines(&self) -> Vec<&[String]> {
        self.slots
            .iter()
            .map(|slot| slot.as_ref().map_or(&[][..], |slot| slot.lines.as_slice()))
            .collect()
    }

    fn log_offer(&self, db: &PatchDatabase) {
        let names: BTreeMap<usize, &str> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let id = slot.as_ref()?.id?;
                Some((index + 1, db.augments.get(&id)?.name.as_str()))
            })
            .collect();
        info!(lines = ?self.lines(), ?names, "offre Mayhem détectée");
    }
}

pub(crate) fn spawn(
    app: AppHandle,
    cache_dir: PathBuf,
    http: ReqwestHttpClient,
    notify: Arc<Notify>,
) {
    drop(tauri::async_runtime::spawn(async move {
        let mut state = WatcherState::new();
        loop {
            let controller = app.state::<AppController>();
            let context = read_context(&controller);
            if let Some(ctx) = &context {
                state
                    .ensure_lexicon(&ctx.db, ctx.pool, &cache_dir, &http)
                    .await;
            }
            if let Some(ctx) = context.filter(|ctx| ctx.in_game) {
                state.step(&app, &controller, &ctx.db).await;
                tokio::time::sleep(if state.watch.is_open() {
                    OPEN_TICK
                } else {
                    IDLE_TICK
                })
                .await;
            } else {
                state.end_game(&app, &controller);
                if state.names_task.is_some() {
                    tokio::select! {
                        () = notify.notified() => {}
                        () = tokio::time::sleep(IDLE_TICK) => {}
                    }
                } else {
                    notify.notified().await;
                }
            }
        }
    }));
}
