//! Fullscreen online Skin & Cape browser (SkinMC, KLauncher animated/plain capes,
//! Mojang player lookup, and built-in animated/static capes) with live 2D/3D preview.
use super::{
    pages::{Action, button},
    wardrobe::Wardrobe,
};
use crate::skins::{self, Model};
use horizon_client::{
    hud::rgba,
    ui_theme::{Face, Icon, Ui, active_theme},
};
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};

const MAX_REMOTE_PNG: usize = 2 * 1024 * 1024;
const EXCLUSIVES_UNLOCK_FILE: &str = "skin-online-exclusives.json";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Tab {
    Skins,
    Capes,
    Exclusives,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PasswordTarget {
    MasterGate,
    Cape(usize),
}

const EXCLUSIVES_MASTER_PASSWORD: &str = "Capessss";

#[derive(Clone, Copy)]
enum ExclusiveAnim {
    BlackHole,
    EmeraldCyber,
    EclipseFlames,
    ThunderEverywhere,
    WindFromRight,
}

struct ExclusiveCapeSpec {
    title: &'static str,
    password: &'static str,
    anim: ExclusiveAnim,
    base_png: &'static [u8],
}

const EXCLUSIVE_CAPE_SPECS: [ExclusiveCapeSpec; 5] = [
    ExclusiveCapeSpec {
        title: "Ownerz",
        password: "Sahilop",
        anim: ExclusiveAnim::BlackHole,
        base_png: include_bytes!("../../assets/exclusives/ownerz.png"),
    },
    ExclusiveCapeSpec {
        title: "co Ownerz",
        password: "Kushaladhikari0",
        anim: ExclusiveAnim::EmeraldCyber,
        base_png: include_bytes!("../../assets/exclusives/co_ownerz.png"),
    },
    ExclusiveCapeSpec {
        title: "co-Ownerz",
        password: "Faizanmerijaan",
        anim: ExclusiveAnim::EclipseFlames,
        base_png: include_bytes!("../../assets/exclusives/co_ownerz_dash.png"),
    },
    ExclusiveCapeSpec {
        title: "not void..",
        password: "TheVoidx27",
        anim: ExclusiveAnim::WindFromRight,
        base_png: include_bytes!("../../assets/exclusives/not_void.png"),
    },
    ExclusiveCapeSpec {
        title: "Mx inspire",
        password: "MXinspireop",
        anim: ExclusiveAnim::ThunderEverywhere,
        base_png: include_bytes!("../../assets/exclusives/mx_inspire.png"),
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum SkinCategory {
    Trending,
    Popular,
    Latest,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum CapeKindFilter {
    All,
    Animated,
    Plain,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum CapeSourceFilter {
    All,
    KLauncher,
    SkinMc,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct PageCacheKey {
    tab: Tab,
    skin_cat: SkinCategory,
    cape_filter: CapeKindFilter,
    cape_source: CapeSourceFilter,
    page: usize,
    query: String,
}

#[derive(Clone)]
enum CachedPage {
    Skins { items: Vec<SkinItem>, status: String },
    Capes { items: Vec<CapeItem>, status: String },
}

#[derive(Clone)]
pub(super) struct SkinItem {
    pub title: String,
    pub subtitle: String,
    pub source: &'static str,
    pub slim: bool,
    pub png_bytes: Vec<u8>,
    pub runs: Vec<([f32; 4], u32)>,
}

#[derive(Clone)]
pub(super) struct CapeItem {
    pub title: String,
    pub subtitle: String,
    pub source: &'static str,
    pub frames: usize,
    pub is_animated: bool,
    pub content_hash: String,
    pub png_bytes: Vec<u8>,
    pub frame_runs: Vec<Vec<([f32; 4], u32)>>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct DiskCapeEntry {
    title: String,
    subtitle: String,
    source: String,
    png_bytes: Vec<u8>,
}

const CAPES_DISK_CACHE_FILE: &str = "skin-online-capes-p1.json";

fn load_capes_disk_cache() -> Vec<CapeItem> {
    let Ok(raw) = std::fs::read(CAPES_DISK_CACHE_FILE) else {
        return Vec::new();
    };
    let Ok(entries) = serde_json::from_slice::<Vec<DiskCapeEntry>>(&raw) else {
        return Vec::new();
    };
    let mut seen_hashes = HashSet::new();
    let mut anim_idx = 0usize;
    let mut static_idx = 0usize;
    entries
        .into_iter()
        .filter_map(|e| {
            let src: &'static str = match e.source.as_str() {
                "KLauncher" => "KLauncher",
                "SkinMC" => "SkinMC",
                "Player" => "Player",
                _ => "Online",
            };
            let mut item = make_cape_item(e.title, e.subtitle, src, e.png_bytes)?;
            if !seen_hashes.insert(item.content_hash.clone()) {
                return None;
            }
            if is_ui_noise_title(&item.title) {
                if item.is_animated {
                    anim_idx += 1;
                    item.title = format!("{src} Animated #{anim_idx}");
                } else {
                    static_idx += 1;
                    item.title = format!("{src} Cape #{static_idx}");
                }
            }
            Some(item)
        })
        .collect()
}

fn save_capes_disk_cache(items: &[CapeItem]) {
    if items.is_empty() {
        return;
    }
    let entries: Vec<DiskCapeEntry> = items
        .iter()
        .take(24)
        .map(|c| DiskCapeEntry {
            title: c.title.clone(),
            subtitle: c.subtitle.clone(),
            source: c.source.to_owned(),
            png_bytes: c.png_bytes.clone(),
        })
        .collect();
    if let Ok(bytes) = serde_json::to_vec(&entries) {
        let _ = std::fs::write(CAPES_DISK_CACHE_FILE, bytes);
    }
}

enum FetchUpdate {
    SkinItem {
        generation: u64,
        item: SkinItem,
    },
    SkinsDone {
        generation: u64,
        status: String,
    },
    CapeItem {
        generation: u64,
        item: CapeItem,
    },
    CapesDone {
        generation: u64,
        status: String,
    },
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct ExclusivesUnlockStore {
    master_unlocked: bool,
    unlocked_titles: Vec<String>,
}

fn load_exclusives_unlocks(state_dir: &Path) -> (bool, [bool; 5]) {
    let path = state_dir.join(EXCLUSIVES_UNLOCK_FILE);
    let Ok(raw) = std::fs::read(&path) else {
        return (false, [false; 5]);
    };
    let Ok(store) = serde_json::from_slice::<ExclusivesUnlockStore>(&raw) else {
        return (false, [false; 5]);
    };
    let mut capes = [false; 5];
    for (i, spec) in EXCLUSIVE_CAPE_SPECS.iter().enumerate() {
        if store.unlocked_titles.iter().any(|t| t == spec.title) {
            capes[i] = true;
        }
    }
    let master = store.master_unlocked || capes.iter().any(|&u| u);
    (master, capes)
}

pub(super) struct SkinOnlineState {
    state_dir: PathBuf,
    pub tab: Tab,
    pub skin_cat: SkinCategory,
    pub cape_filter: CapeKindFilter,
    pub cape_source: CapeSourceFilter,
    pub page: usize,
    pub scroll: f32,
    pub status: String,
    pub loading: bool,
    pub fetched_skins_once: bool,
    pub fetched_capes_once: bool,
    pub skins: Vec<SkinItem>,
    pub capes: Vec<CapeItem>,
    pub builtin_capes: Vec<CapeItem>,
    pub exclusive_capes: Vec<CapeItem>,
    pub exclusives_unlocked: bool,
    pub unlocked_capes: [bool; 5],
    pub password_modal: Option<PasswordTarget>,
    pub password_input: String,
    pub password_show: bool,
    pub password_error: Option<String>,
    pub active_query: String,
    generation: u64,
    worker: Option<mpsc::Receiver<FetchUpdate>>,
    page_cache: HashMap<PageCacheKey, CachedPage>,
    prefetch_worker: Option<(PageCacheKey, mpsc::Receiver<CachedPage>)>,
    anim_origin: Instant,
    syncing_equip: bool,
    pub last_equip_title: Option<String>,
    pub last_equip_cape_hash: Option<String>,
}

impl SkinOnlineState {
    pub fn new(state_dir: &Path) -> Self {
        let cached_capes = load_capes_disk_cache();
        let has_disk_capes = !cached_capes.is_empty();
        let (exclusives_unlocked, unlocked_capes) = load_exclusives_unlocks(state_dir);
        let mut page_cache = HashMap::new();
        if has_disk_capes {
            page_cache.insert(
                PageCacheKey {
                    tab: Tab::Capes,
                    skin_cat: SkinCategory::Trending,
                    cape_filter: CapeKindFilter::All,
                    cape_source: CapeSourceFilter::All,
                    page: 1,
                    query: String::new(),
                },
                CachedPage::Capes {
                    items: cached_capes.clone(),
                    status: format!(
                        "Loaded {} cached online capes + built-in animated/plain collection",
                        cached_capes.len()
                    ),
                },
            );
        }
        Self {
            state_dir: state_dir.to_path_buf(),
            tab: Tab::Skins,
            skin_cat: SkinCategory::Trending,
            cape_filter: CapeKindFilter::All,
            cape_source: CapeSourceFilter::All,
            page: 1,
            scroll: 0.0,
            status: "Browse SkinMC skins & KLauncher animated/plain capes".into(),
            loading: false,
            fetched_skins_once: false,
            fetched_capes_once: has_disk_capes,
            skins: Vec::new(),
            capes: cached_capes,
            builtin_capes: cached_builtin_capes(),
            exclusive_capes: Vec::new(),
            exclusives_unlocked,
            unlocked_capes,
            password_modal: None,
            password_input: String::new(),
            password_show: false,
            password_error: None,
            active_query: String::new(),
            generation: 0,
            worker: None,
            page_cache,
            prefetch_worker: None,
            anim_origin: Instant::now(),
            syncing_equip: false,
            last_equip_title: None,
            last_equip_cape_hash: None,
        }
    }

    fn save_exclusives_unlocks(&self) {
        let unlocked_titles = EXCLUSIVE_CAPE_SPECS
            .iter()
            .enumerate()
            .filter_map(|(i, spec)| self.unlocked_capes[i].then(|| spec.title.to_owned()))
            .collect();
        let store = ExclusivesUnlockStore {
            master_unlocked: self.exclusives_unlocked,
            unlocked_titles,
        };
        if let Ok(bytes) = serde_json::to_vec(&store) {
            let _ = std::fs::create_dir_all(&self.state_dir);
            let _ = std::fs::write(self.state_dir.join(EXCLUSIVES_UNLOCK_FILE), bytes);
        }
    }

    pub fn open_initial(&mut self) {
        if self.tab == Tab::Skins && !self.fetched_skins_once && !self.loading {
            self.fetch_current(String::new());
            // Silently pre-warm Capes page 1 in the background so switching to Capes is instant!
            let capes_p1 = PageCacheKey {
                tab: Tab::Capes,
                skin_cat: SkinCategory::Trending,
                cape_filter: CapeKindFilter::All,
                cape_source: CapeSourceFilter::All,
                page: 1,
                query: String::new(),
            };
            self.start_prefetch_key(capes_p1);
        } else if self.tab == Tab::Capes && !self.fetched_capes_once && !self.loading {
            self.fetch_current(String::new());
        }
    }

    pub fn open_exclusives(&mut self) -> bool {
        if self.exclusives_unlocked {
            if self.exclusive_capes.is_empty() {
                self.exclusive_capes = cached_exclusive_capes();
            }
            self.tab = Tab::Exclusives;
            self.scroll = 0.0;
            self.status = "Exclusives unlocked · 5 animated capes".into();
            true
        } else {
            self.password_modal = Some(PasswordTarget::MasterGate);
            self.password_input.clear();
            self.password_error = None;
            false
        }
    }

    pub fn open_cape_password_prompt(&mut self, idx: usize) {
        if idx < EXCLUSIVE_CAPE_SPECS.len() {
            self.password_modal = Some(PasswordTarget::Cape(idx));
            self.password_input.clear();
            self.password_error = None;
        }
    }

    pub fn cancel_password_modal(&mut self) {
        self.password_modal = None;
        self.password_input.clear();
        self.password_error = None;
    }

    pub fn submit_password(&mut self) -> bool {
        let entered = self.password_input.trim();
        match self.password_modal {
            Some(PasswordTarget::MasterGate) => {
                if entered == EXCLUSIVES_MASTER_PASSWORD {
                    self.exclusives_unlocked = true;
                    self.save_exclusives_unlocks();
                    if self.exclusive_capes.is_empty() {
                        self.exclusive_capes = cached_exclusive_capes();
                    }
                    self.tab = Tab::Exclusives;
                    self.scroll = 0.0;
                    self.password_modal = None;
                    self.password_input.clear();
                    self.password_error = None;
                    self.status = "Exclusives unlocked · Enter each cape password to equip".into();
                    true
                } else {
                    self.password_error = Some("Incorrect password for Exclusives.".into());
                    false
                }
            }
            Some(PasswordTarget::Cape(idx)) => {
                if let Some(spec) = EXCLUSIVE_CAPE_SPECS.get(idx) {
                    let matches = entered == spec.password
                        || (spec.title == "Mx inspire" && entered == "Mxinspireop");
                    if matches {
                        self.exclusives_unlocked = true;
                        self.unlocked_capes[idx] = true;
                        self.save_exclusives_unlocks();
                        self.password_modal = None;
                        self.password_input.clear();
                        self.password_error = None;
                        self.status = format!("Unlocked exclusive cape '{}'!", spec.title);
                        true
                    } else {
                        self.password_error =
                            Some(format!("Incorrect password for '{}'.", spec.title));
                        false
                    }
                } else {
                    false
                }
            }
            None => false,
        }
    }

    pub fn set_tab(&mut self, tab: Tab, query: &str) {
        if self.tab != tab {
            self.tab = tab;
            self.page = 1;
            self.scroll = 0.0;
            if tab == Tab::Exclusives {
                if self.exclusive_capes.is_empty() {
                    self.exclusive_capes = cached_exclusive_capes();
                }
                self.status = "Exclusives · 5 animated capes".into();
                return;
            }
            if tab == Tab::Capes {
                if let Some(CachedPage::Capes { items, status }) = self
                    .page_cache
                    .get(&PageCacheKey {
                        tab: Tab::Capes,
                        skin_cat: self.skin_cat,
                        cape_filter: self.cape_filter,
                        cape_source: self.cape_source,
                        page: 1,
                        query: query.trim().to_owned(),
                    })
                    .cloned()
                {
                    self.fetched_capes_once = true;
                    self.capes = items;
                    self.status = status;
                    return;
                }
            }
            if (tab == Tab::Skins && !self.fetched_skins_once)
                || (tab == Tab::Capes && !self.fetched_capes_once)
            {
                self.fetch_current(query.to_owned());
            }
        }
    }

    pub fn search(&mut self, query: String) {
        self.page = 1;
        self.scroll = 0.0;
        self.fetch_current(query);
    }

    pub fn next_page(&mut self, delta: isize, query: &str) {
        let next = if delta < 0 {
            self.page.saturating_sub(1).max(1)
        } else {
            self.page.saturating_add(1).min(50)
        };
        if next != self.page {
            self.page = next;
            self.scroll = 0.0;
            self.fetch_current(query.to_owned());
        }
    }

    pub fn fetch_current(&mut self, query: String) {
        if self.tab == Tab::Exclusives {
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.active_query = query.trim().to_owned();
        let tab = self.tab;
        let skin_cat = self.skin_cat;
        let cape_filter = self.cape_filter;
        let cape_source = self.cape_source;
        let page = self.page;
        let q = self.active_query.clone();

        let key = PageCacheKey {
            tab,
            skin_cat,
            cape_filter,
            cape_source,
            page,
            query: q.clone(),
        };
        if let Some(cached) = self.page_cache.get(&key).cloned() {
            self.worker = None;
            self.loading = false;
            match cached {
                CachedPage::Skins { items, status } => {
                    self.fetched_skins_once = true;
                    self.skins = items;
                    self.status = status;
                }
                CachedPage::Capes { items, status } => {
                    self.fetched_capes_once = true;
                    self.capes = items;
                    self.status = status;
                }
            }
            self.start_prefetch(key);
            return;
        }

        self.loading = true;
        match tab {
            Tab::Exclusives => {
                self.loading = false;
                return;
            }
            Tab::Skins => {
                self.skins.clear();
                self.status = if q.is_empty() {
                    format!("Loading SkinMC page {page}...")
                } else {
                    format!("Searching '{q}' on Mojang & SkinMC...")
                };
            }
            Tab::Capes => {
                self.capes.clear();
                self.status = if q.is_empty() {
                    format!("Streaming KLauncher & SkinMC capes (page {page})...")
                } else {
                    format!("Searching capes for '{q}'...")
                };
            }
        }

        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        std::thread::spawn(move || match tab {
            Tab::Skins => {
                let status = fetch_skins_streaming(skin_cat, page, &q, |item| {
                    let _ = tx.send(FetchUpdate::SkinItem { generation, item });
                });
                let _ = tx.send(FetchUpdate::SkinsDone { generation, status });
            }
            Tab::Capes => {
                let status =
                    fetch_capes_streaming(cape_filter, cape_source, page, &q, |item| {
                        let _ = tx.send(FetchUpdate::CapeItem { generation, item });
                    });
                let _ = tx.send(FetchUpdate::CapesDone { generation, status });
            }
            Tab::Exclusives => {}
        });
    }

    fn start_prefetch(&mut self, current: PageCacheKey) {
        if current.page >= 50 {
            return;
        }
        let next = PageCacheKey {
            page: current.page + 1,
            ..current
        };
        self.start_prefetch_key(next);
    }

    fn start_prefetch_key(&mut self, next: PageCacheKey) {
        if next.tab == Tab::Exclusives
            || self.prefetch_worker.is_some()
            || self.page_cache.contains_key(&next)
        {
            return;
        }
        let key_clone = next.clone();
        let (tx, rx) = mpsc::channel();
        self.prefetch_worker = Some((next, rx));
        std::thread::spawn(move || {
            let page = match key_clone.tab {
                Tab::Skins => {
                    let mut items = Vec::new();
                    let status = fetch_skins_streaming(
                        key_clone.skin_cat,
                        key_clone.page,
                        &key_clone.query,
                        |item| items.push(item),
                    );
                    CachedPage::Skins { items, status }
                }
                Tab::Capes | Tab::Exclusives => {
                    let mut items = Vec::new();
                    let status = fetch_capes_streaming(
                        key_clone.cape_filter,
                        key_clone.cape_source,
                        key_clone.page,
                        &key_clone.query,
                        |item| items.push(item),
                    );
                    if key_clone.page == 1 && key_clone.query.is_empty() {
                        save_capes_disk_cache(&items);
                    }
                    CachedPage::Capes { items, status }
                }
            };
            let _ = tx.send(page);
        });
    }

    pub fn poll(&mut self) {
        if let Some((key, rx)) = &self.prefetch_worker {
            match rx.try_recv() {
                Ok(page) => {
                    let key = key.clone();
                    self.prefetch_worker = None;
                    self.page_cache.insert(key, page);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.prefetch_worker = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some(rx) = self.worker.take() else {
            return;
        };
        let mut keep_rx = true;
        loop {
            match rx.try_recv() {
                Ok(FetchUpdate::SkinItem { generation, item }) => {
                    if generation == self.generation {
                        self.fetched_skins_once = true;
                        self.skins.push(item);
                        self.status = format!("Loaded {} skins...", self.skins.len());
                    }
                }
                Ok(FetchUpdate::SkinsDone { generation, status }) => {
                    keep_rx = false;
                    if generation == self.generation {
                        self.loading = false;
                        self.fetched_skins_once = true;
                        self.status = status.clone();
                        let key = PageCacheKey {
                            tab: Tab::Skins,
                            skin_cat: self.skin_cat,
                            cape_filter: self.cape_filter,
                            cape_source: self.cape_source,
                            page: self.page,
                            query: self.active_query.clone(),
                        };
                        self.page_cache.insert(
                            key.clone(),
                            CachedPage::Skins {
                                items: self.skins.clone(),
                                status,
                            },
                        );
                        self.start_prefetch(key);
                    }
                    break;
                }
                Ok(FetchUpdate::CapeItem { generation, mut item }) => {
                    if generation == self.generation
                        && !self.capes.iter().any(|c| c.content_hash == item.content_hash)
                    {
                        if is_ui_noise_title(&item.title) {
                            let n = self.capes.len() + 1;
                            item.title = if item.is_animated {
                                format!("{} Animated #{n}", item.source)
                            } else {
                                format!("{} Cape #{n}", item.source)
                            };
                        }
                        self.fetched_capes_once = true;
                        self.capes.push(item);
                        self.status = format!(
                            "Loaded {} online capes (streaming)...",
                            self.capes.len()
                        );
                    }
                }
                Ok(FetchUpdate::CapesDone { generation, status }) => {
                    keep_rx = false;
                    if generation == self.generation {
                        self.loading = false;
                        self.fetched_capes_once = true;
                        self.status = status.clone();
                        let key = PageCacheKey {
                            tab: Tab::Capes,
                            skin_cat: self.skin_cat,
                            cape_filter: self.cape_filter,
                            cape_source: self.cape_source,
                            page: self.page,
                            query: self.active_query.clone(),
                        };
                        if key.page == 1 && key.query.is_empty() {
                            save_capes_disk_cache(&self.capes);
                        }
                        self.page_cache.insert(
                            key.clone(),
                            CachedPage::Capes {
                                items: self.capes.clone(),
                                status,
                            },
                        );
                        self.start_prefetch(key);
                    }
                    break;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    keep_rx = false;
                    self.loading = false;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if keep_rx {
            self.worker = Some(rx);
        }
    }

    pub fn is_animating(&self) -> bool {
        self.loading
            || self.tab == Tab::Exclusives
            || (self.tab == Tab::Capes && self.visible_capes().iter().any(|(_, c)| c.is_animated))
    }

    pub fn visible_capes(&self) -> Vec<(usize, &CapeItem)> {
        // Combine fetched online capes + built-in animated/plain fallback capes (deduped by title).
        let q = self.active_query.to_lowercase();
        let mut out = Vec::new();
        let total = self.capes.len() + self.builtin_capes.len();
        for idx in 0..total {
            let item = if idx < self.capes.len() {
                &self.capes[idx]
            } else {
                &self.builtin_capes[idx - self.capes.len()]
            };
            let kind_ok = match self.cape_filter {
                CapeKindFilter::All => true,
                CapeKindFilter::Animated => item.is_animated,
                CapeKindFilter::Plain => !item.is_animated,
            };
            let source_ok = match self.cape_source {
                CapeSourceFilter::All => true,
                CapeSourceFilter::KLauncher => item.source == "KLauncher" || item.source == "Built-in",
                CapeSourceFilter::SkinMc => item.source == "SkinMC" || item.source == "Player",
            };
            let query_ok = q.is_empty()
                || item.title.to_lowercase().contains(&q)
                || item.source.to_lowercase().contains(&q);
            if kind_ok && source_ok && query_ok {
                out.push((idx, item));
            }
        }
        out
    }

    pub fn equip_item(&mut self, index: usize, wardrobe: &mut Wardrobe, client_id: &str) {
        match self.tab {
            Tab::Skins => {
                let Some(item) = self.skins.get(index).cloned() else {
                    return;
                };
                match wardrobe.equip_online_skin(&item.title, &item.png_bytes, item.slim, client_id) {
                    Ok(()) => {
                        self.last_equip_title = Some(item.title.clone());
                        self.syncing_equip = wardrobe.is_busy();
                        self.status = wardrobe.status_note().to_owned();
                    }
                    Err(e) => {
                        self.syncing_equip = false;
                        self.status = e;
                    }
                }
            }
            Tab::Capes => {
                let item = if index < self.capes.len() {
                    self.capes.get(index).cloned()
                } else {
                    self.builtin_capes.get(index - self.capes.len()).cloned()
                };
                let Some(item) = item else {
                    return;
                };
                match wardrobe.equip_online_cape(&item.title, &item.png_bytes) {
                    Ok(()) => {
                        self.last_equip_cape_hash = Some(item.content_hash.clone());
                        self.syncing_equip = wardrobe.is_busy();
                        self.status = wardrobe.status_note().to_owned();
                    }
                    Err(e) => {
                        self.syncing_equip = false;
                        self.status = e;
                    }
                }
            }
            Tab::Exclusives => {
                if !self.exclusives_unlocked || self.unlocked_capes.get(index) != Some(&true) {
                    self.open_cape_password_prompt(index);
                    return;
                }
                let Some(item) = self.exclusive_capes.get(index).cloned() else {
                    return;
                };
                match wardrobe.equip_online_cape(&item.title, &item.png_bytes) {
                    Ok(()) => {
                        self.last_equip_cape_hash = Some(item.content_hash.clone());
                        self.syncing_equip = wardrobe.is_busy();
                        self.status = wardrobe.status_note().to_owned();
                    }
                    Err(e) => {
                        self.syncing_equip = false;
                        self.status = e;
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        targets: &mut Vec<([f32; 4], Action)>,
        wardrobe: &mut Wardrobe,
        query: &str,
        editing: Option<&'static str>,
        w: f32,
        full_h: f32,
        ime_top_dp: Option<f32>,
    ) {
        self.poll();
        if self.syncing_equip {
            self.status = wardrobe.status_note().to_owned();
            if !wardrobe.is_busy() {
                self.syncing_equip = false;
            }
        }
        let theme = active_theme();
        let pad = 16.0;
        let inner_w = (w - pad * 2.0).max(260.0);

        // Fullscreen Material You 3 panel backdrop
        ui.rounded(8.0, 8.0, w - 16.0, full_h - 16.0, 20.0, theme.surface);
        ui.stroke_rounded(
            8.0,
            8.0,
            w - 16.0,
            full_h - 16.0,
            20.0,
            1.0,
            theme.border,
        );

        // Top Header Bar
        button(
            ui,
            targets,
            [pad + 4.0, 16.0, 74.0, 32.0],
            "Back",
            Action::CloseSkinOnline,
            false,
        );
        ui.rounded(pad + 86.0, 18.0, 28.0, 28.0, 8.0, theme.accent_soft);
        ui.icon(Icon::Installed, pad + 92.0, 24.0, 16.0, theme.accent);
        ui.text(
            Face::SemiBold,
            17.0,
            pad + 122.0,
            15.0,
            theme.text_primary,
            "Skin Online",
        );

        let compact_header = inner_w < 640.0;
        if inner_w >= 680.0 {
            let status_fit =
                ui.fit_text(Face::Regular, 10.0, &self.status, (inner_w - 690.0).max(80.0));
            ui.text(
                Face::Regular,
                10.0,
                pad + 122.0,
                35.0,
                if self.loading {
                    theme.accent
                } else {
                    theme.text_muted
                },
                &status_fit,
            );
        }

        // Top-right Controls (or Row 2 when compact): Exclusives | Skins | Capes | Wavey Capes | FPS (when Capes/Exclusives)
        let show_fps = matches!(self.tab, Tab::Capes | Tab::Exclusives);
        let ctrl_row_y = if compact_header { 54.0 } else { 16.0 };
        let ctrl_h = if compact_header { 28.0 } else { 32.0 };
        if compact_header {
            let mut lx = pad + 4.0;
            let count_btns = if show_fps { 5.0 } else { 4.0 };
            let gap = 5.0;
            let unit_w = ((inner_w - 8.0 - gap * (count_btns - 1.0)) / count_btns).max(48.0);
            let excl_w = unit_w * 1.08;
            let skins_w = unit_w * 0.80;
            let capes_w = unit_w * 0.82;
            let wavey_w = if show_fps {
                unit_w * 1.25
            } else {
                inner_w - 8.0 - excl_w - skins_w - capes_w - gap * 3.0
            };
            button(
                ui,
                targets,
                [lx, ctrl_row_y, excl_w, ctrl_h],
                "Exclusives",
                Action::SkinOnlineExclusivesOpen,
                self.tab == Tab::Exclusives,
            );
            lx += excl_w + gap;
            button(
                ui,
                targets,
                [lx, ctrl_row_y, skins_w, ctrl_h],
                "Skins",
                Action::SkinOnlineTab(false),
                self.tab == Tab::Skins,
            );
            lx += skins_w + gap;
            button(
                ui,
                targets,
                [lx, ctrl_row_y, capes_w, ctrl_h],
                "Capes",
                Action::SkinOnlineTab(true),
                self.tab == Tab::Capes,
            );
            lx += capes_w + gap;
            button(
                ui,
                targets,
                [lx, ctrl_row_y, wavey_w, ctrl_h],
                if wardrobe.wavey_capes() {
                    "Wavey: ON"
                } else {
                    "Wavey: OFF"
                },
                Action::SkinOnlineToggleWavey,
                wardrobe.wavey_capes(),
            );
            if show_fps {
                lx += wavey_w + gap;
                let fps_w = (w - pad - 4.0 - lx).max(48.0);
                button(
                    ui,
                    targets,
                    [lx, ctrl_row_y, fps_w, ctrl_h],
                    &format!("{} FPS", wardrobe.cape_fps()),
                    Action::SkinOnlineCycleFps,
                    false,
                );
            }
        } else {
            let mut rx = w - pad - 4.0;
            if show_fps {
                let fps_w = 72.0;
                rx -= fps_w;
                button(
                    ui,
                    targets,
                    [rx, ctrl_row_y, fps_w, ctrl_h],
                    &format!("{} FPS", wardrobe.cape_fps()),
                    Action::SkinOnlineCycleFps,
                    false,
                );
                rx -= 8.0;
            }
            let wavey_w = 122.0;
            rx -= wavey_w;
            button(
                ui,
                targets,
                [rx, ctrl_row_y, wavey_w, ctrl_h],
                if wardrobe.wavey_capes() {
                    "Wavey: ON"
                } else {
                    "Wavey: OFF"
                },
                Action::SkinOnlineToggleWavey,
                wardrobe.wavey_capes(),
            );
            rx -= 8.0;

            let capes_w = 88.0;
            rx -= capes_w;
            button(
                ui,
                targets,
                [rx, ctrl_row_y, capes_w, ctrl_h],
                "Capes",
                Action::SkinOnlineTab(true),
                self.tab == Tab::Capes,
            );
            rx -= 6.0;

            let skins_w = 88.0;
            rx -= skins_w;
            button(
                ui,
                targets,
                [rx, ctrl_row_y, skins_w, ctrl_h],
                "Skins",
                Action::SkinOnlineTab(false),
                self.tab == Tab::Skins,
            );
            rx -= 8.0;

            let excl_w = 104.0;
            rx -= excl_w;
            button(
                ui,
                targets,
                [rx, ctrl_row_y, excl_w, ctrl_h],
                "Exclusives",
                Action::SkinOnlineExclusivesOpen,
                self.tab == Tab::Exclusives,
            );
        }

        let div_y = if compact_header { 88.0 } else { 56.0 };
        ui.rounded(pad, div_y, inner_w, 1.0, 0.5, theme.border);

        let body_top = div_y + 8.0;
        let body_bottom = ime_top_dp.unwrap_or(full_h - 14.0).min(full_h - 14.0);
        let body_h = (body_bottom - body_top).max(150.0);

        // Left Column: Live 3D Character Preview + Model / Rotate / Cape Visibility
        let left_w = (inner_w * 0.27).clamp(112.0, 235.0);
        let left_x = pad;
        ui.rounded(left_x, body_top, left_w, body_h, 14.0, theme.surface_dim);
        ui.border(left_x, body_top, left_w, body_h, 14.0, theme.border);

        let controls_h = 72.0;
        let scene_h = (body_h - controls_h - 16.0).max(90.0);
        let scene_rect = [left_x + 8.0, body_top + 6.0, left_w - 16.0, scene_h];
        wardrobe.draw_scene(ui, scene_rect);

        let ctrl_y = body_top + body_h - controls_h;
        let half_btn = (left_w - 22.0) * 0.5;
        button(
            ui,
            targets,
            [left_x + 8.0, ctrl_y, half_btn, 28.0],
            "< Turn",
            Action::WardrobeRotate(-1),
            false,
        );
        button(
            ui,
            targets,
            [left_x + 14.0 + half_btn, ctrl_y, half_btn, 28.0],
            "Turn >",
            Action::WardrobeRotate(1),
            false,
        );
        if matches!(self.tab, Tab::Capes | Tab::Exclusives) {
            button(
                ui,
                targets,
                [left_x + 8.0, ctrl_y + 34.0, left_w - 16.0, 30.0],
                if wardrobe.is_cape_hidden() {
                    "Cape: Hidden"
                } else {
                    "Cape: Visible"
                },
                Action::WardrobeHideCape,
                false,
            );
        } else {
            button(
                ui,
                targets,
                [left_x + 8.0, ctrl_y + 34.0, left_w - 16.0, 30.0],
                if wardrobe.is_slim() {
                    "Model: Slim (3px)"
                } else {
                    "Model: Classic (4px)"
                },
                Action::WardrobeModel,
                false,
            );
        }

        // Right Column: Search/Filter (Skins & Capes) OR Exclusives Banner + Scrollable Grid
        let right_x = left_x + left_w + 12.0;
        let right_w = (inner_w - left_w - 12.0).max(200.0);

        let (grid_top, footer_h) = if self.tab == Tab::Exclusives {
            let unlocked_n = self.unlocked_capes.iter().filter(|u| **u).count();
            ui.rounded(right_x, body_top, right_w, 42.0, 12.0, theme.surface_dim);
            ui.border(right_x, body_top, right_w, 42.0, 12.0, theme.border);
            ui.text(
                Face::SemiBold,
                13.5,
                right_x + 12.0,
                body_top + 6.0,
                theme.text_primary,
                "Exclusives Collection · 5 Animated Capes",
            );
            ui.text_clipped(
                Face::Regular,
                10.5,
                right_x + 12.0,
                body_top + 23.0,
                (right_w - 130.0).max(80.0),
                theme.accent,
                "Tap Unlock on any cape and enter its secret password to equip.",
            );
            let badge_w = 96.0;
            ui.rounded(
                right_x + right_w - badge_w - 8.0,
                body_top + 9.0,
                badge_w,
                24.0,
                12.0,
                theme.accent_soft,
            );
            ui.centered_fit(
                Face::SemiBold,
                10.5,
                [right_x + right_w - badge_w - 8.0, body_top + 9.0, badge_w, 24.0],
                theme.accent,
                &format!("{unlocked_n} / 5 Unlocked"),
            );
            (body_top + 48.0, 0.0)
        } else {
            // Search row
            let search_btn_w = 72.0;
            let refresh_btn_w = 78.0;
            let field_w = (right_w - search_btn_w - refresh_btn_w - 14.0).max(90.0);
            ui.text_field(
                right_x,
                body_top,
                field_w,
                38.0,
                if self.tab == Tab::Skins {
                    "Search SkinMC or Minecraft username"
                } else {
                    "Search cape name or player username"
                },
                query,
                if self.tab == Tab::Skins {
                    "e.g. Dream, Knight, Cyberpunk..."
                } else {
                    "e.g. Flame, Migrator, Notching..."
                },
                editing == Some("skin_online_search"),
            );
            targets.push((
                [right_x, body_top, field_w, 38.0],
                Action::Field("skin_online_search"),
            ));
            button(
                ui,
                targets,
                [right_x + field_w + 6.0, body_top, search_btn_w, 38.0],
                "Search",
                Action::SkinOnlineSearch,
                true,
            );
            button(
                ui,
                targets,
                [
                    right_x + field_w + search_btn_w + 12.0,
                    body_top,
                    refresh_btn_w,
                    38.0,
                ],
                "Refresh",
                Action::SkinOnlineRefresh,
                false,
            );

            // Filter row
            let filter_y = body_top + 44.0;
            let mut fx = right_x;
            match self.tab {
                Tab::Skins => {
                    for (label, cat) in [
                        ("Trending", SkinCategory::Trending),
                        ("Popular", SkinCategory::Popular),
                        ("Latest", SkinCategory::Latest),
                    ] {
                        let bw = 86.0;
                        button(
                            ui,
                            targets,
                            [fx, filter_y, bw, 28.0],
                            label,
                            Action::SkinOnlineSkinCategory(cat),
                            self.skin_cat == cat,
                        );
                        fx += bw + 6.0;
                    }
                }
                Tab::Capes => {
                    for (label, kf) in [
                        ("All", CapeKindFilter::All),
                        ("Animated", CapeKindFilter::Animated),
                        ("Plain", CapeKindFilter::Plain),
                    ] {
                        let bw = 78.0;
                        button(
                            ui,
                            targets,
                            [fx, filter_y, bw, 28.0],
                            label,
                            Action::SkinOnlineCapeFilter(kf),
                            self.cape_filter == kf,
                        );
                        fx += bw + 6.0;
                    }
                    fx += 6.0;
                    for (label, sf) in [
                        ("All Sites", CapeSourceFilter::All),
                        ("KLauncher", CapeSourceFilter::KLauncher),
                        ("SkinMC", CapeSourceFilter::SkinMc),
                    ] {
                        let bw = 82.0;
                        if fx + bw <= right_x + right_w {
                            button(
                                ui,
                                targets,
                               [fx, filter_y, bw, 28.0],
                                label,
                                Action::SkinOnlineCapeSource(sf),
                                self.cape_source == sf,
                            );
                            fx += bw + 6.0;
                        }
                    }
                }
                Tab::Exclusives => {}
            }
            (filter_y + 34.0, 34.0)
        };

        // Scrollable Grid Area
        let grid_bottom = if footer_h > 0.0 {
            (body_bottom - footer_h - 6.0).max(grid_top + 60.0)
        } else {
            (body_bottom - 4.0).max(grid_top + 60.0)
        };
        let grid_h = grid_bottom - grid_top;

        let cols = if self.tab == Tab::Exclusives {
            if right_w >= 540.0 { 3usize } else { 2usize }
        } else if right_w >= 660.0 {
            4usize
        } else if right_w >= 430.0 {
            3
        } else {
            2
        };
        let col_gap = 10.0;
        let row_gap = 10.0;
        let card_w = (right_w - col_gap * (cols as f32 - 1.0)) / cols as f32;
        let card_h = 136.0;

        let item_count = match self.tab {
            Tab::Skins => self.skins.len(),
            Tab::Capes => self.visible_capes().len(),
            Tab::Exclusives => self.exclusive_capes.len(),
        };

        let total_rows = item_count.div_ceil(cols);
        let content_h = total_rows as f32 * (card_h + row_gap);
        let max_scroll = (content_h - grid_h).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max_scroll);

        if item_count == 0 {
            ui.rounded(
                right_x,
                grid_top,
                right_w,
                grid_h.min(130.0),
                12.0,
                theme.surface_dim,
            );
            let msg = if self.loading {
                "Fetching skins & capes from online catalogs..."
            } else {
                "No matches found. Try clearing search or changing filter."
            };
            ui.centered_fit(
                Face::Medium,
                13.0,
                [right_x + 12.0, grid_top + 20.0, right_w - 24.0, 80.0],
                theme.text_muted,
                msg,
            );
        } else {
            let skins_snapshot = &self.skins;
            let last_equip = self.last_equip_title.as_deref();
            let last_equip_cape_hash = self.last_equip_cape_hash.as_deref();
            let anim_elapsed = self.anim_origin.elapsed().as_secs_f32();
            let cape_fps = f32::from(wardrobe.cape_fps().max(1));
            let visible_capes = if self.tab == Tab::Capes {
                self.visible_capes()
            } else {
                Vec::new()
            };
            let exclusive_capes = &self.exclusive_capes;
            let unlocked_capes = self.unlocked_capes;
            let push_clipped_button =
                |ui: &mut Ui,
                 targets: &mut Vec<([f32; 4], Action)>,
                 btn_rect: [f32; 4],
                 label: &str,
                 action: Action,
                 accent: bool| {
                    let before = targets.len();
                    button(ui, targets, btn_rect, label, action, accent);
                    for (r, _) in &mut targets[before..] {
                        let y0 = r[1].max(grid_top);
                        let y1 = (r[1] + r[3]).min(grid_bottom);
                        r[1] = y0;
                        r[3] = (y1 - y0).max(0.0);
                    }
                    targets.retain(|(r, _)| r[3] > 2.0);
                };
            ui.clipped([right_x, grid_top, right_w, grid_h], |ui| match self.tab {
                Tab::Skins => {
                    for (i, item) in skins_snapshot.iter().enumerate() {
                        let col = i % cols;
                        let r = i / cols;
                        let cx = right_x + col as f32 * (card_w + col_gap);
                        let cy = grid_top + r as f32 * (card_h + row_gap) - self.scroll;
                        if cy + card_h <= grid_top || cy >= grid_bottom {
                            continue;
                        }
                        let is_equipped = last_equip.is_some_and(|t| t == item.title);
                        ui.rounded(
                            cx,
                            cy,
                            card_w,
                            card_h,
                            12.0,
                            if is_equipped {
                                theme.surface_selected
                            } else {
                                theme.surface_dim
                            },
                        );
                        ui.stroke_rounded(
                            cx,
                            cy,
                            card_w,
                            card_h,
                            12.0,
                            if is_equipped { 1.6 } else { 1.0 },
                            if is_equipped {
                                theme.accent
                            } else {
                                theme.border
                            },
                        );

                        // Skin miniature (16x32 aspect -> 44x88)
                        let thumb_x = cx + 10.0;
                        let thumb_y = cy + 12.0;
                        let thumb_w = 44.0;
                        let thumb_h = 88.0;
                        ui.rounded(
                            thumb_x - 3.0,
                            thumb_y - 3.0,
                            thumb_w + 6.0,
                            thumb_h + 6.0,
                            8.0,
                            theme.surface,
                        );
                        draw_runs(ui, &item.runs, thumb_x, thumb_y, thumb_w, thumb_h);

                        let tx = thumb_x + thumb_w + 10.0;
                        let tw = (cx + card_w - tx - 10.0).max(50.0);
                        let title_fit = ui.fit_text(Face::SemiBold, 12.0, &item.title, tw);
                        ui.text(
                            Face::SemiBold,
                            12.0,
                            tx,
                            cy + 12.0,
                            theme.text_primary,
                            &title_fit,
                        );
                        let sub = format!(
                            "{} · {}",
                            item.source,
                            if item.slim { "Slim" } else { "Classic" }
                        );
                        let sub_fit = ui.fit_text(Face::Regular, 9.5, &sub, tw);
                        ui.text(Face::Regular, 9.5, tx, cy + 32.0, theme.text_muted, &sub_fit);

                        let note_fit = ui.fit_text(Face::Regular, 9.0, &item.subtitle, tw);
                        ui.text(Face::Regular, 9.0, tx, cy + 48.0, theme.accent, &note_fit);

                        let btn_rect = [tx, cy + card_h - 38.0, tw, 28.0];
                        push_clipped_button(
                            ui,
                            targets,
                            btn_rect,
                            if is_equipped { "Equipped" } else { "Equip" },
                            Action::SkinOnlineEquip(i),
                            true,
                        );
                    }
                }
                Tab::Capes => {
                    for (slot_i, (real_idx, item)) in visible_capes.iter().enumerate() {
                        let col = slot_i % cols;
                        let r = slot_i / cols;
                        let cx = right_x + col as f32 * (card_w + col_gap);
                        let cy = grid_top + r as f32 * (card_h + row_gap) - self.scroll;
                        if cy + card_h <= grid_top || cy >= grid_bottom {
                            continue;
                        }
                        let is_equipped =
                            last_equip_cape_hash.is_some_and(|h| h == item.content_hash);
                        ui.rounded(
                            cx,
                            cy,
                            card_w,
                            card_h,
                            12.0,
                            if is_equipped {
                                theme.surface_selected
                            } else {
                                theme.surface_dim
                            },
                        );
                        ui.stroke_rounded(
                            cx,
                            cy,
                            card_w,
                            card_h,
                            12.0,
                            if is_equipped { 1.6 } else { 1.0 },
                            if is_equipped {
                                theme.accent
                            } else {
                                theme.border
                            },
                        );

                        // Cape miniature (10x16 aspect -> 50x80)
                        let thumb_x = cx + 10.0;
                        let thumb_y = cy + 14.0;
                        let thumb_w = 50.0;
                        let thumb_h = 80.0;
                        ui.rounded(
                            thumb_x - 3.0,
                            thumb_y - 3.0,
                            thumb_w + 6.0,
                            thumb_h + 6.0,
                            8.0,
                            theme.surface,
                        );
                        if !item.frame_runs.is_empty() {
                            let f_idx = ((anim_elapsed * cape_fps) as usize) % item.frame_runs.len();
                            draw_runs(
                                ui,
                                &item.frame_runs[f_idx],
                                thumb_x,
                                thumb_y,
                                thumb_w,
                                thumb_h,
                            );
                        }

                        let tx = thumb_x + thumb_w + 10.0;
                        let tw = (cx + card_w - tx - 10.0).max(50.0);
                        let title_fit = ui.fit_text(Face::SemiBold, 12.0, &item.title, tw);
                        ui.text(
                            Face::SemiBold,
                            12.0,
                            tx,
                            cy + 12.0,
                            theme.text_primary,
                            &title_fit,
                        );
                        let kind_tag = if item.is_animated {
                            format!("{} · Animated ({}f)", item.source, item.frames)
                        } else {
                            format!("{} · Plain", item.source)
                        };
                        let sub_fit = ui.fit_text(Face::Regular, 9.5, &kind_tag, tw);
                        ui.text(
                            Face::Regular,
                            9.5,
                            tx,
                            cy + 32.0,
                            if item.is_animated {
                                theme.accent
                            } else {
                                theme.text_muted
                            },
                            &sub_fit,
                        );
                        let note_fit = ui.fit_text(Face::Regular, 9.0, &item.subtitle, tw);
                        ui.text(
                            Face::Regular,
                            9.0,
                            tx,
                            cy + 48.0,
                            theme.text_muted,
                            &note_fit,
                        );

                        let btn_rect = [tx, cy + card_h - 38.0, tw, 28.0];
                        push_clipped_button(
                            ui,
                            targets,
                            btn_rect,
                            if is_equipped { "Equipped" } else { "Equip" },
                            Action::SkinOnlineEquip(*real_idx),
                            true,
                        );
                    }
                }
                Tab::Exclusives => {
                    for (i, item) in exclusive_capes.iter().enumerate() {
                        let col = i % cols;
                        let r = i / cols;
                        let cx = right_x + col as f32 * (card_w + col_gap);
                        let cy = grid_top + r as f32 * (card_h + row_gap) - self.scroll;
                        if cy + card_h <= grid_top || cy >= grid_bottom {
                            continue;
                        }
                        let is_unlocked = unlocked_capes.get(i).copied().unwrap_or(false);
                        let is_equipped = is_unlocked
                            && last_equip_cape_hash.is_some_and(|h| h == item.content_hash);
                        ui.rounded(
                            cx,
                            cy,
                            card_w,
                            card_h,
                            12.0,
                            if is_equipped {
                                theme.surface_selected
                            } else {
                                theme.surface_dim
                            },
                        );
                        ui.stroke_rounded(
                            cx,
                            cy,
                            card_w,
                            card_h,
                            12.0,
                            if is_equipped || is_unlocked { 1.6 } else { 1.0 },
                            if is_equipped || is_unlocked {
                                theme.accent
                            } else {
                                theme.border
                            },
                        );

                        // Animated HD cape miniature (40x64 -> 50x80)
                        let thumb_x = cx + 10.0;
                        let thumb_y = cy + 14.0;
                        let thumb_w = 50.0;
                        let thumb_h = 80.0;
                        ui.rounded(
                            thumb_x - 3.0,
                            thumb_y - 3.0,
                            thumb_w + 6.0,
                            thumb_h + 6.0,
                            8.0,
                            theme.surface,
                        );
                        if !item.frame_runs.is_empty() {
                            let f_idx = ((anim_elapsed * cape_fps) as usize) % item.frame_runs.len();
                            draw_runs(
                                ui,
                                &item.frame_runs[f_idx],
                                thumb_x,
                                thumb_y,
                                thumb_w,
                                thumb_h,
                            );
                        }

                        let tx = thumb_x + thumb_w + 10.0;
                        let tw = (cx + card_w - tx - 10.0).max(50.0);
                        let title_fit = ui.fit_text(Face::SemiBold, 12.5, &item.title, tw);
                        ui.text(
                            Face::SemiBold,
                            12.5,
                            tx,
                            cy + 12.0,
                            theme.text_primary,
                            &title_fit,
                        );
                        let kind_tag = format!("Exclusive · {}f", item.frames);
                        let sub_fit = ui.fit_text(Face::Regular, 9.5, &kind_tag, tw);
                        ui.text(Face::Regular, 9.5, tx, cy + 32.0, theme.accent, &sub_fit);

                        let lock_note = if is_unlocked {
                            "Unlocked · Ready"
                        } else {
                            "Password Locked"
                        };
                        let note_fit = ui.fit_text(Face::Regular, 9.5, lock_note, tw);
                        ui.text(
                            Face::Regular,
                            9.5,
                            tx,
                            cy + 49.0,
                            if is_unlocked {
                                theme.accent
                            } else {
                                theme.text_muted
                            },
                            &note_fit,
                        );

                        let btn_rect = [tx, cy + card_h - 38.0, tw, 28.0];
                        if is_unlocked {
                            push_clipped_button(
                                ui,
                                targets,
                                btn_rect,
                                if is_equipped { "Equipped" } else { "Equip" },
                                Action::SkinOnlineEquip(i),
                                true,
                            );
                        } else {
                            push_clipped_button(
                                ui,
                                targets,
                                btn_rect,
                                "Unlock",
                                Action::SkinOnlineExclusivesUnlockPrompt(i),
                                false,
                            );
                        }
                    }
                }
            });
        }

        // Pagination footer (Skins & Capes only)
        if footer_h > 0.0 {
            let foot_y = body_bottom - footer_h;
            button(
                ui,
                targets,
                [right_x, foot_y, 88.0, 30.0],
                "Prev Page",
                Action::SkinOnlinePage(-1),
                false,
            );
            ui.centered_fit(
                Face::Medium,
                11.5,
                [right_x + 94.0, foot_y, 120.0, 30.0],
                theme.text_muted,
                &format!("Page {}", self.page),
            );
            button(
                ui,
                targets,
                [right_x + 220.0, foot_y, 88.0, 30.0],
                "Next Page",
                Action::SkinOnlinePage(1),
                false,
            );
        }

        // Password modal for Exclusives gate or individual exclusive capes
        if let Some(target) = self.password_modal {
            targets.clear();
            ui.fill(0.0, 0.0, w, full_h, 0xC607_0B10);
            let mw = (w - 44.0).clamp(280.0, 400.0);
            let mh = if self.password_error.is_some() { 216.0 } else { 196.0 };
            let mx = (w - mw) * 0.5;
            let my = ime_top_dp
                .map(|top| (top - mh - 12.0).max(12.0))
                .unwrap_or_else(|| (full_h - mh) * 0.5);
            ui.rounded(mx, my, mw, mh, 18.0, theme.surface);
            ui.stroke_rounded(mx, my, mw, mh, 18.0, 1.6, theme.accent);

            let (modal_title, modal_sub) = match target {
                PasswordTarget::MasterGate => (
                    "Exclusives Access".to_owned(),
                    "Enter the master password to unlock Exclusives.".to_owned(),
                ),
                PasswordTarget::Cape(idx) => {
                    let name = EXCLUSIVE_CAPE_SPECS
                        .get(idx)
                        .map_or("Exclusive Cape", |s| s.title);
                    (
                        format!("Unlock {name}"),
                        format!("Enter the exclusive password for {name}."),
                    )
                }
            };
            ui.text_clipped(
                Face::SemiBold,
                18.0,
                mx + 20.0,
                my + 18.0,
                mw - 40.0,
                theme.text_primary,
                &modal_title,
            );
            ui.text_clipped(
                Face::Regular,
                12.0,
                mx + 20.0,
                my + 44.0,
                mw - 40.0,
                theme.text_muted,
                &modal_sub,
            );

            let show_btn_w = 58.0;
            let field_w = (mw - 40.0 - show_btn_w - 8.0).max(140.0);
            let shown_pw = if self.password_show {
                self.password_input.clone()
            } else {
                "•".repeat(self.password_input.chars().count())
            };
            ui.text_field(
                mx + 20.0,
                my + 74.0,
                field_w,
                40.0,
                "Password",
                &shown_pw,
                "Tap to enter password...",
                editing == Some("exclusives_pw"),
            );
            targets.push((
                [mx + 20.0, my + 74.0, field_w, 40.0],
                Action::Field("exclusives_pw"),
            ));
            button(
                ui,
                targets,
                [mx + 20.0 + field_w + 8.0, my + 74.0, show_btn_w, 40.0],
                if self.password_show { "Hide" } else { "Show" },
                Action::SkinOnlineExclusivesToggleShowPassword,
                false,
            );

            if let Some(err) = &self.password_error {
                ui.text_clipped(
                    Face::Medium,
                    11.5,
                    mx + 20.0,
                    my + 122.0,
                    mw - 40.0,
                    0xFFFF_6B6B,
                    err,
                );
            }

            let btn_w = (mw - 40.0 - 10.0) * 0.5;
            let btn_y = my + mh - 50.0;
            button(
                ui,
                targets,
                [mx + 20.0, btn_y, btn_w, 34.0],
                "Cancel",
                Action::SkinOnlineExclusivesCancelPassword,
                false,
            );
            button(
                ui,
                targets,
                [mx + 20.0 + btn_w + 10.0, btn_y, btn_w, 34.0],
                "Unlock",
                Action::SkinOnlineExclusivesSubmitPassword,
                true,
            );
        }
    }
}

fn draw_runs(
    ui: &mut Ui,
    runs: &[([f32; 4], u32)],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    for ([nx, ny, nw, nh], color) in runs {
        ui.rounded(x + nx * w, y + ny * h, nw * w, nh * h, 0.0, *color);
    }
}

fn pack_runs(pixels: &[[u8; 4]], width: usize, height: usize) -> Vec<([f32; 4], u32)> {
    let mut runs = Vec::new();
    let fw = width as f32;
    let fh = height as f32;
    for y in 0..height {
        let mut x = 0;
        while x < width {
            let c = pixels[y * width + x];
            let start = x;
            x += 1;
            while x < width && pixels[y * width + x] == c {
                x += 1;
            }
            if c[3] > 0 {
                runs.push((
                    [
                        start as f32 / fw,
                        y as f32 / fh,
                        (x - start) as f32 / fw,
                        1.0 / fh,
                    ],
                    rgba(c[0], c[1], c[2], c[3]),
                ));
            }
        }
    }
    runs
}

fn make_skin_item(
    title: String,
    subtitle: String,
    source: &'static str,
    slim: bool,
    png_bytes: Vec<u8>,
) -> Option<SkinItem> {
    let img = skins::read_skin(&png_bytes).ok()?;
    let model = if slim { Model::Slim } else { Model::Classic };
    let front = skins::front(&img, model);
    let runs = pack_runs(&front, 16, 32);
    Some(SkinItem {
        title,
        subtitle,
        source,
        slim,
        png_bytes,
        runs,
    })
}

fn extract_cape_front_runs(sheet: &image::RgbaImage, frames: usize, frame_idx: usize) -> Vec<([f32; 4], u32)> {
    let w = sheet.width().max(1);
    let h = sheet.height().max(1);
    let frame_h = (h / frames.max(1) as u32).max(1);
    let y0 = frame_idx as u32 * frame_h;
    let mut pixels = [[0u8; 4]; 160];
    for py in 0..16u32 {
        let sy = (y0 + ((1 + py) * frame_h) / 32).min(h - 1);
        for px in 0..10u32 {
            let sx = (((1 + px) * w) / 64).min(w - 1);
            pixels[py as usize * 10 + px as usize] = sheet.get_pixel(sx, sy).0;
        }
    }
    pack_runs(&pixels, 10, 16)
}

fn extract_cape_front_runs_hd(
    sheet: &image::RgbaImage,
    frames: usize,
    frame_idx: usize,
    out_w: usize,
    out_h: usize,
) -> Vec<([f32; 4], u32)> {
    let w = sheet.width().max(1);
    let h = sheet.height().max(1);
    let frame_h = (h / frames.max(1) as u32).max(1);
    let y0 = frame_idx as u32 * frame_h;
    let mut pixels = vec![[0u8; 4]; out_w * out_h];
    for py in 0..out_h {
        let sy = (y0 + ((1 + py as u32 * 16 / out_h as u32) * frame_h) / 32
            + (py as u32 * 16 % out_h as u32) * frame_h / (32 * out_h as u32))
            .min(h - 1);
        for px in 0..out_w {
            let sx = (((1 + px as u32 * 10 / out_w as u32) * w) / 64
                + (px as u32 * 10 % out_w as u32) * w / (64 * out_w as u32))
                .min(w - 1);
            pixels[py * out_w + px] = sheet.get_pixel(sx, sy).0;
        }
    }
    pack_runs(&pixels, out_w, out_h)
}

fn make_cape_item(
    title: String,
    subtitle: String,
    source: &'static str,
    png_bytes: Vec<u8>,
) -> Option<CapeItem> {
    let (sheet, frames) = skins::read_cape_sheet(&png_bytes).ok()?;
    let preview_count = if source == "Exclusive" {
        frames.clamp(1, 64)
    } else {
        frames.clamp(1, 16)
    };
    let mut frame_runs = Vec::with_capacity(preview_count);
    for i in 0..preview_count {
        let f_idx = if frames <= preview_count {
            i
        } else {
            (i * frames) / preview_count
        };
        if source == "Exclusive" && sheet.width() >= 256 {
            frame_runs.push(extract_cape_front_runs_hd(&sheet, frames, f_idx, 40, 64));
        } else {
            frame_runs.push(extract_cape_front_runs(&sheet, frames, f_idx));
        }
    }
    use sha2::{Digest, Sha256};
    let content_hash = format!("{:x}", Sha256::digest(&png_bytes));
    Some(CapeItem {
        title,
        subtitle,
        source,
        frames,
        is_animated: frames > 1,
        content_hash,
        png_bytes,
        frame_runs,
    })
}

fn shared_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        crate::proxy::agent(
            ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(2))
                .timeout_read(Duration::from_secs(4)),
            "https://skinmc.net",
        )
        .build()
    })
}

fn http_agent(url: &str) -> ureq::Agent {
    if crate::proxy::spec_for(url).is_some() {
        crate::proxy::agent(
            ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(2))
                .timeout_read(Duration::from_secs(4)),
            url,
        )
        .build()
    } else {
        shared_http_agent().clone()
    }
}

fn fetch_text(url: &str) -> Result<String, String> {
    let resp = http_agent(url)
        .get(url)
        .set("User-Agent", "VoltLauncherPlus/1.0 (+https://skinmc.net)")
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    let mut body = String::new();
    resp.into_reader()
        .take(2 * 1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|e| format!("{url}: {e}"))?;
    Ok(body)
}

fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let resp = http_agent(url)
        .get(url)
        .set("User-Agent", "VoltLauncherPlus/1.0")
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take((MAX_REMOTE_PNG + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("{url}: {e}"))?;
    if buf.len() > MAX_REMOTE_PNG {
        return Err("Remote PNG exceeds 2 MiB.".into());
    }
    Ok(buf)
}

fn url_encode_query(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn fetch_player_skin(username: &str) -> Option<SkinItem> {
    let clean = username.trim();
    if clean.is_empty() || clean.len() > 16 || clean.contains(' ') {
        return None;
    }
    let profile_url = format!(
        "https://api.mojang.com/users/profiles/minecraft/{}",
        url_encode_query(clean)
    );
    let profile_json: serde_json::Value =
        serde_json::from_str(&fetch_text(&profile_url).ok()?).ok()?;
    let uuid = profile_json["id"].as_str()?;
    let exact_name = profile_json["name"].as_str().unwrap_or(clean);
    let sess_url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{uuid}");
    let sess_json: serde_json::Value =
        serde_json::from_str(&fetch_text(&sess_url).ok()?).ok()?;
    let props = sess_json["properties"].as_array()?;
    let tex_val = props
        .iter()
        .find(|p| p["name"].as_str() == Some("textures"))?["value"]
        .as_str()?;
    let textures = horizon_client::skins::unpack(
        tex_val,
        horizon_client::skins::Signature::Unsigned,
        &horizon_client::skins::TEXTURE_URIS,
    );
    let skin_url = textures.skin?;
    let bytes = fetch_bytes(&skin_url).ok()?;
    make_skin_item(
        exact_name.to_owned(),
        "Mojang Player Profile".into(),
        "Player",
        textures.slim,
        bytes,
    )
}

fn fetch_skins_streaming(
    cat: SkinCategory,
    page: usize,
    query: &str,
    mut on_item: impl FnMut(SkinItem) + Send,
) -> String {
    let mut count = 0usize;
    let mut seen_urls = HashSet::new();

    if !query.is_empty()
        && let Some(player_skin) = fetch_player_skin(query)
    {
        count += 1;
        on_item(player_skin);
    }

    let list_url = if !query.is_empty() {
        let eq = url_encode_query(query);
        match cat {
            SkinCategory::Trending => {
                format!("https://skinmc.net/skins/creations?search={eq}&page={page}")
            }
            SkinCategory::Popular | SkinCategory::Latest => {
                format!("https://skinmc.net/skins?search={eq}&page={page}")
            }
        }
    } else {
        match cat {
            SkinCategory::Trending => {
                format!("https://skinmc.net/skins/creations?sort=trending&page={page}")
            }
            SkinCategory::Popular => format!("https://skinmc.net/skins?profiles=1&page={page}"),
            SkinCategory::Latest => format!("https://skinmc.net/skins?latest=1&page={page}"),
        }
    };

    let html = match fetch_text(&list_url) {
        Ok(h) => h,
        Err(e) => {
            return if count == 0 {
                format!("Could not reach SkinMC: {e}")
            } else {
                format!("Found {count} player skin (SkinMC offline)")
            };
        }
    };

    let mut candidates: Vec<(String, String, &'static str)> = Vec::new();
    let re_creation = Regex::new(
        r#"skinmc\.net/(?:skins/creations|api/v1/renders/skin-creations)/([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})"#,
    )
    .unwrap();
    for cap in re_creation.captures_iter(&html) {
        let uuid = &cap[1];
        let png_url = format!("https://skinmc.net/api/v1/renders/skin-creations/{uuid}/skin");
        if seen_urls.insert(png_url.clone()) {
            let title = extract_nearby_title(&html, cap.get(0).unwrap().start())
                .unwrap_or_else(|| format!("Creation {}", &uuid[..8]));
            candidates.push((title, png_url, "SkinMC"));
        }
        if candidates.len() >= 12 {
            break;
        }
    }

    if candidates.len() < 12 {
        let re_profile = Regex::new(
            r#"(?:skinmc\.net/api/v1/renders/skins/|/skin/)([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})"#,
        )
        .unwrap();
        for cap in re_profile.captures_iter(&html) {
            let uuid = &cap[1];
            let png_url = format!("https://skinmc.net/api/v1/renders/skins/{uuid}/skin");
            if seen_urls.insert(png_url.clone()) {
                let title = extract_nearby_title(&html, cap.get(0).unwrap().start())
                    .unwrap_or_else(|| format!("Skin {}", &uuid[..8]));
                candidates.push((title, png_url, "SkinMC"));
            }
            if candidates.len() >= 12 {
                break;
            }
        }
    }

    let emit = Mutex::new(&mut on_item);
    let streamed = download_parallel_streaming(
        candidates,
        |(title, url, src)| {
            let bytes = fetch_bytes(&url).ok()?;
            make_skin_item(title, "SkinMC Community".into(), src, false, bytes)
        },
        |item| {
            if let Ok(mut cb) = emit.lock() {
                (*cb)(item);
            }
        },
    );
    count += streamed;

    if count == 0 {
        "No skins returned from SkinMC for this query.".into()
    } else {
        format!("Loaded {count} skins from SkinMC (page {page})")
    }
}

fn fetch_capes_streaming(
    filter: CapeKindFilter,
    source: CapeSourceFilter,
    page: usize,
    query: &str,
    mut on_item: impl FnMut(CapeItem) + Send,
) -> String {
    let need_player = !query.is_empty() && !query.contains(' ') && query.len() <= 16;
    let need_kl_anim = filter != CapeKindFilter::Plain && source != CapeSourceFilter::SkinMc;
    let need_kl_plain = filter != CapeKindFilter::Animated && source != CapeSourceFilter::SkinMc;
    let need_smc = source != CapeSourceFilter::KLauncher && page == 1;

    let seen_urls = Arc::new(Mutex::new(HashSet::<String>::new()));
    let emit = Arc::new(Mutex::new(&mut on_item));
    let total_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    let emit_cape = |item: CapeItem| {
        total_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut cb) = emit.lock() {
            (*cb)(item);
        }
    };

    std::thread::scope(|s| {
        if need_player {
            let seen = Arc::clone(&seen_urls);
            let emit_fn = &emit_cape;
            s.spawn(move || {
                let api_url = format!("https://api.capes.dev/load/{}", url_encode_query(query));
                let mut jobs = Vec::new();
                if let Ok(text) = fetch_text(&api_url)
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
                    && let Some(obj) = val.as_object()
                {
                    for (provider, entry) in obj {
                        if let Some(img_url) = entry["imageUrl"].as_str()
                            && entry["exists"].as_bool().unwrap_or(false)
                            && seen.lock().is_ok_and(|mut g| g.insert(img_url.to_owned()))
                        {
                            jobs.push((
                                format!("{query} ({provider})"),
                                img_url.to_owned(),
                                "Player",
                            ));
                        }
                    }
                }
                download_parallel_streaming(
                    jobs,
                    |(title, url, src)| {
                        let bytes = fetch_bytes(&url).ok()?;
                        make_cape_item(title, "Online Cape".into(), src, bytes)
                    },
                    |item| emit_fn(item),
                );
            });
        }

        if need_kl_anim {
            let seen = Arc::clone(&seen_urls);
            let emit_fn = &emit_cape;
            s.spawn(move || {
                let Ok(html) =
                    fetch_text(&format!("https://klauncher.gg/en/capes?category=4&page={page}"))
                else {
                    return;
                };
                let re_anim = Regex::new(
                    r#"https://skin\.klaun\.ch/storage/capes/(?:anim_flat/)?([a-f0-9]{16,64})\.png"#,
                )
                .unwrap();
                let mut jobs = Vec::new();
                for cap in re_anim.captures_iter(&html) {
                    let hash = &cap[1];
                    let full_url = format!("https://skin.klaun.ch/storage/capes/{hash}.png");
                    if seen.lock().is_ok_and(|mut g| g.insert(full_url.clone())) {
                        let title = extract_nearby_title(&html, cap.get(0).unwrap().start())
                            .unwrap_or_else(|| format!("KL Animated #{}", jobs.len() + 1));
                        jobs.push((title, full_url, "KLauncher"));
                        if jobs.len() >= 8 {
                            break;
                        }
                    }
                }
                download_parallel_streaming(
                    jobs,
                    |(title, url, src)| {
                        let bytes = fetch_bytes(&url).ok()?;
                        make_cape_item(title, "klauncher.gg".into(), src, bytes)
                    },
                    |item| emit_fn(item),
                );
            });
        }

        if need_kl_plain {
            let seen = Arc::clone(&seen_urls);
            let emit_fn = &emit_cape;
            s.spawn(move || {
                let Ok(html) = fetch_text(&format!("https://klauncher.gg/en/capes?page={page}"))
                else {
                    return;
                };
                let re_plain = Regex::new(
                    r#"https://skin\.klaun\.ch/storage/capes/([a-f0-9]{16,64})\.png"#,
                )
                .unwrap();
                let mut jobs = Vec::new();
                for cap in re_plain.captures_iter(&html) {
                    let hash = &cap[1];
                    let full_url = format!("https://skin.klaun.ch/storage/capes/{hash}.png");
                    if seen.lock().is_ok_and(|mut g| g.insert(full_url.clone())) {
                        let title = extract_nearby_title(&html, cap.get(0).unwrap().start())
                            .unwrap_or_else(|| format!("KL Cape #{}", jobs.len() + 1));
                        jobs.push((title, full_url, "KLauncher"));
                        if jobs.len() >= 6 {
                            break;
                        }
                    }
                }
                if jobs.is_empty() {
                    let re_detail = Regex::new(r#"/en/capes/(\d+)"#).unwrap();
                    let mut detail_ids = HashSet::new();
                    let mut detail_jobs = Vec::new();
                    for cap in re_detail.captures_iter(&html) {
                        let id = cap[1].to_owned();
                        if detail_ids.insert(id.clone()) {
                            detail_jobs.push(id);
                            if detail_jobs.len() >= 2 {
                                break;
                            }
                        }
                    }
                    for id in detail_jobs {
                        if let Ok(detail_html) =
                            fetch_text(&format!("https://klauncher.gg/en/capes/{id}"))
                            && let Some(m) = re_plain.captures(&detail_html)
                        {
                            let full_url = m[0].to_owned();
                            if seen.lock().is_ok_and(|mut g| g.insert(full_url.clone())) {
                                let title = extract_nearby_title(&detail_html, 0)
                                    .unwrap_or_else(|| format!("KL Cape #{id}"));
                                jobs.push((title, full_url, "KLauncher"));
                            }
                        }
                    }
                }
                download_parallel_streaming(
                    jobs,
                    |(title, url, src)| {
                        let bytes = fetch_bytes(&url).ok()?;
                        make_cape_item(title, "klauncher.gg".into(), src, bytes)
                    },
                    |item| emit_fn(item),
                );
            });
        }

        if need_smc {
            let seen = Arc::clone(&seen_urls);
            let emit_fn = &emit_cape;
            s.spawn(move || {
                let Ok(html) = fetch_text("https://skinmc.net/capes") else {
                    return;
                };
                let re_smc = Regex::new(r#"/capes/(\d+)"#).unwrap();
                let mut smc_ids = HashSet::new();
                let mut jobs = Vec::new();
                for cap in re_smc.captures_iter(&html) {
                    let id = cap[1].to_owned();
                    if smc_ids.insert(id.clone()) {
                        let dl_url = format!("https://skinmc.net/capes/{id}/download");
                        if seen.lock().is_ok_and(|mut g| g.insert(dl_url.clone())) {
                            let title = extract_nearby_title(&html, cap.get(0).unwrap().start())
                                .unwrap_or_else(|| format!("SkinMC Cape #{id}"));
                            jobs.push((title, dl_url, "SkinMC"));
                        }
                        if smc_ids.len() >= 8 {
                            break;
                        }
                    }
                }
                download_parallel_streaming(
                    jobs,
                    |(title, url, src)| {
                        let bytes = fetch_bytes(&url).ok()?;
                        make_cape_item(title, "skinmc.net".into(), src, bytes)
                    },
                    |item| emit_fn(item),
                );
            });
        }
    });

    let total = total_count.load(std::sync::atomic::Ordering::Relaxed);
    if total == 0 {
        "Showing built-in animated & plain capes (online catalog unavailable)".into()
    } else {
        format!("Loaded {total} online capes + built-in animated/plain collection")
    }
}

fn download_parallel_streaming<T: Send>(
    jobs: Vec<(String, String, &'static str)>,
    worker: impl Fn((String, String, &'static str)) -> Option<T> + Send + Sync,
    on_item: impl Fn(T) + Send + Sync,
) -> usize {
    if jobs.is_empty() {
        return 0;
    }
    let count = jobs.len();
    let queue = Mutex::new(jobs.into_iter());
    let emitted = std::sync::atomic::AtomicUsize::new(0);
    let threads = 16usize.min(count).max(1);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let next = queue.lock().ok().and_then(|mut g| g.next());
                let Some(job) = next else {
                    break;
                };
                if let Some(item) = worker(job) {
                    emitted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    on_item(item);
                }
            });
        }
    });
    emitted.load(std::sync::atomic::Ordering::Relaxed)
}

fn is_ui_noise_title(s: &str) -> bool {
    let lower = s.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "cape"
            | "skin"
            | "pin to stage"
            | "pin"
            | "unpin"
            | "download"
            | "equip"
            | "apply"
            | "preview"
            | "share"
            | "like"
            | "favorite"
            | "favourite"
            | "copy"
            | "close"
            | "open"
            | "toggle"
            | "3d"
            | "2d"
            | "view"
            | "next"
            | "previous"
            | "search"
            | "loading"
            | "klauncher"
            | "skinmc"
            | "stage"
            | "open in rewards"
            | "rewards"
            | "reward"
            | "learn more"
            | "get reward"
            | "claim"
            | "claim reward"
            | "unlock"
            | "sign in"
            | "log in"
            | "login"
            | "register"
            | "premium"
            | "vip"
            | "animated"
            | "capes"
            | "all capes"
            | "new"
            | "popular"
            | "free"
            | "hot"
            | "featured"
    ) || lower.starts_with("pin to ")
        || lower.starts_with("download ")
        || lower.starts_with("click to ")
        || lower.starts_with("open in ")
        || lower.starts_with("go to ")
        || lower.starts_with("view in ")
        || lower.starts_with("buy ")
}

fn clean_html_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_nearby_title(html: &str, offset: usize) -> Option<String> {
    let start = offset.saturating_sub(320);
    let end = (offset + 420).min(html.len());
    let slice = html.get(start..end)?;
    // 1. Prefer visible card heading / name / title element near the asset.
    for (open, close) in [
        ("<h3", "</h3>"),
        ("<h4", "</h4>"),
        ("<h2", "</h2>"),
        ("<h1", "</h1>"),
    ] {
        if let Some(p) = slice.find(open)
            && let Some(gt) = slice[p..].find('>')
            && let Some(e) = slice[p + gt + 1..].find(close)
        {
            let text = clean_html_text(&slice[p + gt + 1..p + gt + 1 + e]);
            if (2..=40).contains(&text.len()) && !is_ui_noise_title(&text) {
                return Some(text);
            }
        }
    }
    // 2. Scan attribute occurrences (alt / title / aria-label), skipping UI action tooltips like "Pin to stage".
    for pat in ["alt=\"", "data-name=\"", "title=\"", "aria-label=\""] {
        let mut cursor = 0;
        while let Some(pos) = slice[cursor..].find(pat) {
            let rest = &slice[cursor + pos + pat.len()..];
            if let Some(q) = rest.find('"') {
                let candidate = rest[..q]
                    .trim()
                    .replace("&amp;", "&")
                    .replace("&#039;", "'")
                    .replace("&#39;", "'");
                if (2..=40).contains(&candidate.len())
                    && !candidate.starts_with("http")
                    && !is_ui_noise_title(&candidate)
                {
                    return Some(candidate);
                }
                cursor += pos + pat.len() + q + 1;
            } else {
                break;
            }
        }
    }
    None
}

fn encode_rgba_png(img: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    img.write_to(&mut cursor, image::ImageFormat::Png).ok()?;
    Some(cursor.into_inner())
}

fn cached_builtin_capes() -> Vec<CapeItem> {
    static BUILTIN: OnceLock<Vec<CapeItem>> = OnceLock::new();
    BUILTIN.get_or_init(build_builtin_capes).clone()
}

fn build_builtin_capes() -> Vec<CapeItem> {
    let mut out = Vec::new();
    // 4 animated multi-frame procedural capes (64x384 -> 12 frames of 64x32)
    let anim_specs: [(&str, [u8; 3], [u8; 3]); 4] = [
        ("Crimson Ember", [195, 36, 48], [255, 186, 66]),
        ("Neon Matrix", [18, 128, 72], [92, 255, 168]),
        ("Cyber Aurora", [44, 62, 184], [120, 232, 255]),
        ("Void Rift", [72, 26, 134], [218, 96, 255]),
    ];
    for (title, base, glow) in anim_specs {
        let frames = 12u32;
        let mut sheet = image::RgbaImage::new(64, 32 * frames);
        for f in 0..frames {
            let phase = (f as f32 / frames as f32) * std::f32::consts::TAU;
            for y in 0..32u32 {
                for x in 0..64u32 {
                    let is_border = (x == 1 || x == 10 || y == 1 || y == 16) && x <= 11 && y <= 17;
                    let wave = ((y as f32 * 0.45 - phase).sin() + (x as f32 * 0.6).cos()) * 0.5;
                    let mix = ((wave + 0.5).clamp(0.0, 1.0) * 0.78)
                        + if is_border { 0.22 } else { 0.0 };
                    let r = (base[0] as f32 * (1.0 - mix) + glow[0] as f32 * mix) as u8;
                    let g = (base[1] as f32 * (1.0 - mix) + glow[1] as f32 * mix) as u8;
                    let b = (base[2] as f32 * (1.0 - mix) + glow[2] as f32 * mix) as u8;
                    sheet.put_pixel(x, f * 32 + y, image::Rgba([r, g, b, 255]));
                }
            }
        }
        if let Some(bytes) = encode_rgba_png(&sheet)
            && let Some(item) = make_cape_item(
                title.into(),
                "Built-in Animated".into(),
                "Built-in",
                bytes,
            )
        {
            out.push(item);
        }
    }

    // 4 clean static plain capes (64x32)
    let plain_specs: [(&str, [u8; 3], [u8; 3]); 4] = [
        ("Obsidian Crest", [26, 24, 38], [164, 112, 255]),
        ("Royal Gold", [36, 44, 92], [248, 202, 74]),
        ("Volt Emerald", [16, 68, 56], [78, 242, 178]),
        ("Glacier Wing", [42, 96, 148], [216, 242, 255]),
    ];
    for (title, bg, accent) in plain_specs {
        let img = image::RgbaImage::from_fn(64, 32, |x, y| {
            let cx = x as i32 - 5;
            let cy = y as i32 - 8;
            let diamond = cx.abs() + cy.abs() <= 3 && (1..=10).contains(&x) && (1..=16).contains(&y);
            let trim = (x == 1 || x == 10 || y == 1 || y == 16) && (1..=10).contains(&x) && (1..=16).contains(&y);
            let rgb = if diamond || trim { accent } else { bg };
            image::Rgba([rgb[0], rgb[1], rgb[2], 255])
        });
        if let Some(bytes) = encode_rgba_png(&img)
            && let Some(item) =
                make_cape_item(title.into(), "Built-in Static".into(), "Built-in", bytes)
        {
            out.push(item);
        }
    }
    out
}

fn cached_exclusive_capes() -> Vec<CapeItem> {
    static EXCLUSIVES: OnceLock<Vec<CapeItem>> = OnceLock::new();
    EXCLUSIVES.get_or_init(build_exclusive_capes).clone()
}

fn clamp_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

fn blend_rgb(dst: [u8; 3], src: [u8; 3], t: f32) -> [u8; 3] {
    let a = t.clamp(0.0, 1.0);
    [
        clamp_u8(dst[0] as f32 * (1.0 - a) + src[0] as f32 * a),
        clamp_u8(dst[1] as f32 * (1.0 - a) + src[1] as f32 * a),
        clamp_u8(dst[2] as f32 * (1.0 - a) + src[2] as f32 * a),
    ]
}

fn add_glow(dst: [u8; 3], add: [u8; 3], amount: f32) -> [u8; 3] {
    let a = amount.max(0.0);
    [
        clamp_u8(dst[0] as f32 + add[0] as f32 * a),
        clamp_u8(dst[1] as f32 + add[1] as f32 * a),
        clamp_u8(dst[2] as f32 + add[2] as f32 * a),
    ]
}

fn sample_rgba_bilinear(img: &image::RgbaImage, fx: f32, fy: f32) -> [u8; 3] {
    let w = img.width().max(1) as f32;
    let h = img.height().max(1) as f32;
    let x = fx.clamp(0.0, w - 1.001);
    let y = fy.clamp(0.0, h - 1.001);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(img.width() - 1);
    let y1 = (y0 + 1).min(img.height() - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let p00 = img.get_pixel(x0, y0).0;
    let p10 = img.get_pixel(x1, y0).0;
    let p01 = img.get_pixel(x0, y1).0;
    let p11 = img.get_pixel(x1, y1).0;
    let mut out = [0u8; 3];
    for c in 0..3 {
        let top = p00[c] as f32 * (1.0 - tx) + p10[c] as f32 * tx;
        let bot = p01[c] as f32 * (1.0 - tx) + p11[c] as f32 * tx;
        out[c] = clamp_u8(top * (1.0 - ty) + bot * ty);
    }
    out
}

fn draw_thunder_bolt(
    buf: &mut [[u8; 3]],
    w: usize,
    h: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    seed: u32,
    core: [u8; 3],
    halo: [u8; 3],
    intensity: f32,
) {
    let steps = 18usize;
    let mut prev_x = x0;
    let mut prev_y = y0;
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let hval = (seed.wrapping_mul(1_103_515_245).wrapping_add(s as u32 * 12_345)) & 0xFFFF;
        let jitter = ((hval as f32 / 65535.0) - 0.5) * 6.5 * (1.0 - (t - 0.5).abs() * 1.4);
        let nx = x0 + (x1 - x0) * t + jitter;
        let ny = y0 + (y1 - y0) * t;
        for p in 0..=4 {
            let pt = p as f32 / 4.0;
            let px = prev_x + (nx - prev_x) * pt;
            let py = prev_y + (ny - prev_y) * pt;
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let ix = px.round() as i32 + dx;
                    let iy = py.round() as i32 + dy;
                    if ix >= 0 && ix < w as i32 && iy >= 0 && iy < h as i32 {
                        let d2 = (dx * dx + dy * dy) as f32;
                        let idx = iy as usize * w + ix as usize;
                        if d2 <= 0.5 {
                            buf[idx] = add_glow(buf[idx], core, intensity);
                        } else if d2 <= 4.5 {
                            buf[idx] = add_glow(buf[idx], halo, intensity * (0.65 / (1.0 + d2)));
                        }
                    }
                }
            }
        }
        prev_x = nx;
        prev_y = ny;
    }
}

fn build_exclusive_capes() -> Vec<CapeItem> {
    let mut out = Vec::with_capacity(EXCLUSIVE_CAPE_SPECS.len());
    let frame_w = 256u32;
    let frame_h = 128u32;
    let fw = 40usize;
    let fh = 64usize;

    for spec in &EXCLUSIVE_CAPE_SPECS {
        let frames = match spec.anim {
            ExclusiveAnim::ThunderEverywhere => 48u32,
            _ => 12u32,
        };
        let Ok(decoded) = image::load_from_memory(spec.base_png) else {
            continue;
        };
        let base_img = decoded.to_rgba8();
        let bw = base_img.width() as f32;
        let bh = base_img.height() as f32;
        let mut sheet = image::RgbaImage::new(frame_w, frame_h * frames);

        for f in 0..frames {
            let t = f as f32 / frames as f32;
            let phase = t * std::f32::consts::TAU;
            let thunder_cycle_f = f % 16;
            let thunder_strike_idx = f / 16;
            let thunder_intensity = if thunder_cycle_f == 0 {
                1.15
            } else if thunder_cycle_f < 10 {
                if thunder_cycle_f % 2 == 0 { 0.98 } else { 0.88 }
            } else if thunder_cycle_f == 10 {
                0.55
            } else if thunder_cycle_f == 11 {
                0.22
            } else {
                0.0
            };
            let mut front = vec![[0u8; 3]; fw * fh];

            // 1. Sample & animate the 40x64 front face
            for py in 0..fh {
                let fy_norm = py as f32 / fh as f32;
                for px in 0..fw {
                    let fx_norm = px as f32 / fw as f32;
                    let mut rgb = match spec.anim {
                        ExclusiveAnim::WindFromRight => {
                            // Wind blowing from right side: gently sway the crowned character & scene left-right
                            let gust = 0.5 + 0.5 * (phase - fy_norm * 3.8).sin();
                            let push_x = (0.7 + 1.2 * gust) * (1.0 - fy_norm * 0.25);
                            let sway_y = 0.35 * (phase * 2.0 + fx_norm * 3.0).cos();
                            let shifted = sample_rgba_bilinear(
                                &base_img,
                                (fx_norm * bw) + push_x * (bw / fw as f32),
                                (fy_norm * bh) + sway_y * (bh / fh as f32),
                            );
                            // Shimmer on the golden crown and hoodie lightning bolt when wind catches light
                            let gold_highlight = (shifted[0] > 150 && shifted[1] > 105 && shifted[2] < 85)
                                .then_some(0.24 * (0.5 + 0.5 * (phase + fy_norm * 5.0).sin()))
                                .unwrap_or(0.0);
                            add_glow(shifted, [255, 220, 120], gold_highlight)
                        }
                        _ => sample_rgba_bilinear(&base_img, fx_norm * bw, fy_norm * bh),
                    };

                    // 2. Per-cape overlays & glow effects
                    match spec.anim {
                        ExclusiveAnim::BlackHole => {
                            let dx = fx_norm - 0.5;
                            let dy = (fy_norm - 0.43) * 1.65;
                            let dist = (dx * dx + dy * dy).sqrt();
                            let angle = dy.atan2(dx);
                            let lum = rgb[0].max(rgb[1]).max(rgb[2]);
                            // Swirling relativistic plasma vortex along purple/cyan accretion ring
                            let is_ring = rgb[2] > 70 && lum > 55 && fy_norm < 0.72;
                            if is_ring {
                                let swirl = (0.5 + 0.5 * (angle * 3.0 - phase * 2.0 + dist * 16.0).sin()).powf(2.0);
                                let tint = if rgb[2] > rgb[0].saturating_add(15) {
                                    [140, 225, 255]
                                } else {
                                    [205, 115, 255]
                                };
                                rgb = add_glow(rgb, tint, 0.34 * swirl);
                            } else if lum < 14 && dist > 0.27 && fy_norm < 0.72 {
                                // Twinkling starfield across the deep-black space around the black hole
                                let h = (px as u32)
                                    .wrapping_mul(374_761_393)
                                    .wrapping_add((py as u32).wrapping_mul(668_265_263));
                                if (h % 29) == 0 {
                                    let star_phase = ((h >> 8) % 360) as f32 * 0.017_45;
                                    let twinkle = 0.25 + 0.75 * (0.5 + 0.5 * (phase + star_phase).sin());
                                    let star_col = if (h & 1) == 0 {
                                        [245, 248, 255]
                                    } else {
                                        [195, 220, 255]
                                    };
                                    rgb = add_glow(rgb, star_col, 0.72 * twinkle);
                                }
                            } else if lum < 14 && fy_norm > 0.87 {
                                // Subtle sparse stars below the AERIX STUDIO text
                                let h = (px as u32)
                                    .wrapping_mul(374_761_393)
                                    .wrapping_add((py as u32).wrapping_mul(668_265_263));
                                if (h % 31) == 0 {
                                    let star_phase = ((h >> 8) % 360) as f32 * 0.017_45;
                                    let twinkle = 0.25 + 0.75 * (0.5 + 0.5 * (phase + star_phase).sin());
                                    rgb = add_glow(rgb, [230, 240, 255], 0.65 * twinkle);
                                }
                            }
                        }
                        ExclusiveAnim::EmeraldCyber => {
                            let wave = (0.5 + 0.5 * (fy_norm * 8.0 + fx_norm * 3.0 - phase).sin()).powf(3.0);
                            let is_emerald = rgb[1] > rgb[0].saturating_add(15) && rgb[2] > 80;
                            if is_emerald {
                                rgb = add_glow(rgb, [70, 255, 215], 0.35 * wave);
                            }
                            // Iridescent wing sparkle sweep
                            if fy_norm > 0.55 {
                                let prism = (0.5 + 0.5 * (fx_norm * 10.0 - phase * 2.0).cos()).powf(4.0);
                                rgb = add_glow(rgb, [160, 120, 255], 0.25 * prism);
                            }
                        }
                        ExclusiveAnim::EclipseFlames => {
                            let dx = fx_norm - 0.5;
                            let dy = fy_norm - 0.42;
                            let ring_dist = (dx * dx + dy * dy).sqrt();
                            if (ring_dist - 0.24).abs() < 0.08 {
                                let rot = 0.5 + 0.5 * (dy.atan2(dx) * 3.0 - phase).sin();
                                rgb = add_glow(rgb, [255, 45, 120], 0.40 * rot);
                            }
                            if fy_norm > 0.56 {
                                let flame = (0.5 + 0.5 * (fy_norm * 12.0 + phase - fx_norm * 6.0).sin()).powf(3.0);
                                rgb = add_glow(rgb, [185, 80, 255], 0.35 * flame);
                            }
                        }
                        ExclusiveAnim::ThunderEverywhere => {
                            // Whole-cape ambient storm glow while the strike holds for 1s
                            if thunder_intensity > 0.0
                                && rgb[0] < 35
                                && rgb[1] < 35
                                && rgb[2] < 35
                            {
                                let ambient = match thunder_strike_idx {
                                    0 => [75, 165, 255],
                                    1 => [215, 55, 85],
                                    _ => [115, 150, 255],
                                };
                                rgb = add_glow(rgb, ambient, 0.22 * thunder_intensity);
                            }
                        }
                        ExclusiveAnim::WindFromRight => {
                            // Crisp diagonal wind streaks blowing right-to-left
                            for s in 0..5 {
                                let streak_y = (s as f32 * 13.0 + 6.0) % fh as f32;
                                let head_x = fw as f32 - ((t * fw as f32 * 1.4 + s as f32 * 9.0) % (fw as f32 + 12.0));
                                let dy_s = py as f32 - (streak_y + (px as f32 - head_x) * 0.16);
                                if dy_s.abs() < 0.7 && px as f32 >= head_x && px as f32 <= head_x + 9.0 {
                                    let fade = 1.0 - (px as f32 - head_x) / 9.0;
                                    rgb = blend_rgb(rgb, [225, 250, 255], 0.55 * fade);
                                }
                            }
                        }
                    }

                    front[py * fw + px] = rgb;
                }
            }

            // 3. Draw directional 1-second-hold whole-cape lightning bolts for `Mx inspire`
            if matches!(spec.anim, ExclusiveAnim::ThunderEverywhere) && thunder_intensity > 0.0 {
                let jitter_step = thunder_cycle_f / 3;
                let (core, halo, branches): ([u8; 3], [u8; 3], [(f32, f32, f32, f32, u32); 4]) =
                    match thunder_strike_idx {
                        // Strike 1: Top-Right -> Bottom-Left across whole cape
                        0 => (
                            [255, 255, 255],
                            [95, 205, 255],
                            [
                                (38.0, 1.0, 2.0, 62.0, 101 + jitter_step),
                                (27.0, 19.0, 5.0, 10.0, 137 + jitter_step),
                                (21.0, 30.0, 37.0, 44.0, 173 + jitter_step),
                                (12.0, 45.0, 31.0, 62.0, 211 + jitter_step),
                            ],
                        ),
                        // Strike 2: Top-Left -> Bottom-Right opposite diagonal
                        1 => (
                            [255, 240, 245],
                            [255, 60, 85],
                            [
                                (2.0, 2.0, 37.0, 61.0, 307 + jitter_step),
                                (13.0, 20.0, 36.0, 11.0, 349 + jitter_step),
                                (19.0, 31.0, 3.0, 46.0, 389 + jitter_step),
                                (28.0, 46.0, 10.0, 62.0, 431 + jitter_step),
                            ],
                        ),
                        // Strike 3: Bottom-Left -> Top-Right cross-cape storm arc
                        _ => (
                            [255, 255, 255],
                            [130, 175, 255],
                            [
                                (1.0, 48.0, 38.0, 8.0, 509 + jitter_step),
                                (15.0, 33.0, 5.0, 4.0, 547 + jitter_step),
                                (22.0, 25.0, 37.0, 59.0, 593 + jitter_step),
                                (26.0, 20.0, 38.0, 34.0, 641 + jitter_step),
                            ],
                        ),
                    };
                for (bi, &(x0, y0, x1, y1, seed)) in branches.iter().enumerate() {
                    let b_int = if bi == 0 {
                        thunder_intensity
                    } else {
                        thunder_intensity * 0.85
                    };
                    draw_thunder_bolt(&mut front, fw, fh, x0, y0, x1, y1, seed, core, halo, b_int);
                }
            }

            // 4. Write 40x64 front face, back face & trim into 256x128 frame slot
            let y_off = f * frame_h;
            for py in 0..fh {
                for px in 0..fw {
                    let c = front[py * fw + px];
                    let rgba = image::Rgba([c[0], c[1], c[2], 255]);
                    // Front face: x = 4..44, y = 4..68
                    sheet.put_pixel(4 + px as u32, y_off + 4 + py as u32, rgba);
                    // Back face: darkened cohesive inner cape (x = 48..88, y = 4..68)
                    let back = image::Rgba([c[0] / 2, c[1] / 2, c[2] / 2, 255]);
                    sheet.put_pixel(48 + (fw - 1 - px) as u32, y_off + 4 + py as u32, back);
                }
            }
            // Top / bottom / side edges so 3D cape borders look seamless
            for py in 0..fh {
                let left = front[py * fw];
                let right = front[py * fw + (fw - 1)];
                for d in 0..4u32 {
                    sheet.put_pixel(d, y_off + 4 + py as u32, image::Rgba([left[0], left[1], left[2], 255]));
                    sheet.put_pixel(44 + d, y_off + 4 + py as u32, image::Rgba([right[0], right[1], right[2], 255]));
                }
            }
            for px in 0..fw {
                let top = front[px];
                let bot = front[(fh - 1) * fw + px];
                for d in 0..4u32 {
                    sheet.put_pixel(4 + px as u32, y_off + d, image::Rgba([top[0], top[1], top[2], 255]));
                    sheet.put_pixel(44 + px as u32, y_off + d, image::Rgba([bot[0], bot[1], bot[2], 255]));
                    sheet.put_pixel(4 + px as u32, y_off + 68 + d, image::Rgba([bot[0], bot[1], bot[2], 255]));
                }
            }
        }

        if let Some(bytes) = encode_rgba_png(&sheet)
            && let Some(item) = make_cape_item(
                spec.title.into(),
                "Exclusive Animated".into(),
                "Exclusive",
                bytes,
            )
        {
            out.push(item);
        }
    }
    out
}
