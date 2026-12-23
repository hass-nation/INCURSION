//! Presentation-only command deck. Mouse buttons dispatch the same commands as
//! keyboard shortcuts; no simulation state is edited by rendering systems.
use super::Session;
use bevy::{
    input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel},
    prelude::*,
    sprite::Anchor,
};
use incursion::presentation::{pick_map, MapHit, MapNavigation, Point, Rect, MAP_RECT};
use incursion::save_store::{SaveStore, Slot, SlotState};
use incursion::{BalanceProfile, Campaign, Difficulty, Goal, Lesson, MissionState, Scenario};

pub const WIDTH: f32 = 1280.;
pub const HEIGHT: f32 = 800.;
pub const PANEL: Color = Color::srgb(0.037, 0.065, 0.105);
pub const INK: Color = Color::srgb(0.81, 0.88, 0.94);
pub const MUTED: Color = Color::srgb(0.42, 0.57, 0.69);
pub const GOLD: Color = Color::srgb(0.97, 0.75, 0.38);
pub const CYAN: Color = Color::srgb(0.28, 0.83, 0.94);
pub const DANGER: Color = Color::srgb(1., 0.32, 0.43);
pub fn xyz(p: Point, z: f32) -> Vec3 {
    Vec3::new(p.x - WIDTH / 2., HEIGHT / 2. - p.y, z)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Game,
    Menu,
    View(usize),
}
#[derive(Component, Clone, Copy)]
pub(super) struct Widget(Screen);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Key(KeyCode),
    View(usize),
    Menu,
    Start,
    Resume,
    Load,
    Recover,
    Slot,
    Speed,
    Motion,
    Autosave,
    Profile,
    NextScenario,
    Scenario(Scenario),
    Difficulty(Difficulty),
    Warfare,
    Seed(i8),
    Count(i8),
    ResetMap,
    Zoom(i8),
    Mute,
}
#[derive(Component, Clone, Copy)]
pub(super) struct Button {
    rect: Rect,
    screen: Screen,
    action: Action,
}
#[derive(Component)]
pub(super) struct ButtonCaption(Action);
#[derive(Component, Clone, Copy)]
pub(super) enum Dynamic {
    Status,
    Energy,
    Population,
    Entropy,
    Selection,
    Pressure,
    Alert,
    Message,
    MenuDetails,
    MenuError,
    SlotDetails,
    Legend,
}
#[derive(Resource)]
pub struct Deck {
    pub menu: bool,
    pub nav: MapNavigation,
    pub hovered: Option<MapHit>,
    pub muted: bool,
    pub started: bool,
    pub block_game: bool,
    pub virtual_key: Option<KeyCode>,
    pub menu_scenario: Scenario,
    pub menu_profile: BalanceProfile,
    pub menu_difficulty: Difficulty,
    pub menu_warfare: bool,
    pub menu_seed: u64,
    pub menu_count: usize,
    pub menu_error: String,
    pub revision: u64,
    pub store: SaveStore,
    pub slot: Slot,
    pub slot_detail: String,
    pub speed: usize,
    pub reduced_motion: bool,
    pub autosave: bool,
    dragging: bool,
    click_guard: bool,
}
impl Default for Deck {
    fn default() -> Self {
        let store = SaveStore::default();
        let mut deck = Self {
            menu: true,
            nav: MapNavigation::default(),
            hovered: None,
            muted: false,
            started: false,
            block_game: true,
            virtual_key: None,
            menu_scenario: Scenario::Academy,
            menu_profile: BalanceProfile::Exploration,
            menu_difficulty: Difficulty::Story,
            menu_warfare: false,
            menu_seed: 42,
            menu_count: 16,
            menu_error: String::new(),
            revision: 0,
            store,
            slot: Slot::One,
            slot_detail: String::new(),
            speed: 1,
            reduced_motion: false,
            autosave: false,
            dragging: false,
            click_guard: false,
        };
        deck.refresh_slot();
        deck
    }
}
impl Deck {
    pub fn refresh_slot(&mut self) {
        self.slot_detail = match self.store.inspect(self.slot, false) {
            SlotState::Empty => "Empty".into(),
            SlotState::Invalid(_) => "Invalid primary (try previous)".into(),
            SlotState::Valid(s) => format!(
                "{} / {} / {} / seed {} / tick {}",
                s.scenario.name(),
                s.profile.name(),
                s.difficulty.name(),
                s.seed,
                s.tick
            ),
        };
        self.slot_detail
            .push_str(match self.store.inspect(self.slot, true) {
                SlotState::Valid(_) => " | previous available",
                SlotState::Invalid(_) => " | previous invalid",
                SlotState::Empty => "",
            });
    }
    pub fn tick_seconds(&self) -> f32 {
        [1.10, 0.55, 0.275][self.speed]
    }
    pub fn save_selected(&mut self, session: &Session) -> String {
        if self.slot == Slot::Auto {
            return "Auto slot is reserved; select slot 1–3.".into();
        }
        match self.store.save(self.slot, &session.campaign) {
            Ok(()) => {
                self.refresh_slot();
                format!("Saved slot {}.", self.slot.name())
            }
            Err(e) => format!("Save failed: {e}"),
        }
    }
    pub fn restore_selected(&mut self, s: &mut Session, backup: bool) -> Result<(), String> {
        let campaign = self
            .store
            .load(self.slot, backup)
            .map_err(|e| e.to_string())?;
        s.replace_campaign(campaign);
        s.message = format!(
            "Restored slot {}{}.",
            self.slot.name(),
            if backup { " previous" } else { "" }
        );
        self.nav = MapNavigation::default();
        Ok(())
    }

    fn show(&self, screen: Screen, view: usize) -> bool {
        match screen {
            Screen::Menu => self.menu,
            Screen::Game => !self.menu,
            Screen::View(v) => !self.menu && view == v,
        }
    }
    fn choose_scenario(&mut self, s: Scenario) {
        self.menu_scenario = s;
        if !s.valid_mode(self.menu_warfare) {
            self.menu_warfare = !self.menu_warfare;
        }
    }
    fn open(&mut self, s: &mut Session) {
        self.menu = true;
        self.menu_error.clear();
        self.refresh_slot();
        s.running = false;
        self.menu_scenario = s.campaign.scenario();
        self.menu_profile = s.campaign.balance_profile();
        self.menu_difficulty = s.campaign.difficulty();
        self.menu_seed = s.campaign.seed();
        self.menu_count = s.campaign.original_count();
        self.menu_warfare = s.campaign.warfare_enabled();
    }
    fn close(&mut self) {
        self.menu = false;
        self.started = true;
        self.block_game = true;
        self.revision = self.revision.wrapping_add(1);
    }
    fn launch(&mut self, s: &mut Session) {
        match Campaign::with_profile(
            self.menu_seed,
            self.menu_count,
            self.menu_difficulty,
            self.menu_warfare,
            self.menu_scenario,
            self.menu_profile,
        ) {
            Ok(c) => {
                s.replace_campaign(c);
                self.nav = MapNavigation::default();
                self.close();
            }
            Err(e) => self.menu_error = format!("Campaign creation failed: {e}"),
        }
    }
    fn load(&mut self, s: &mut Session, backup: bool) {
        match self.restore_selected(s, backup) {
            Ok(()) => self.close(),
            Err(e) => self.menu_error = format!("Could not load: {e}"),
        }
    }
}
fn sprite(c: &mut Commands, r: Rect, color: Color, z: f32, screen: Screen) {
    c.spawn((
        Widget(screen),
        Sprite::from_color(color, Vec2::new(r.width, r.height)),
        Transform::from_translation(xyz(r.center(), z)),
    ));
}
fn text(
    c: &mut Commands,
    p: Point,
    value: impl Into<String>,
    size: f32,
    color: Color,
    z: f32,
    screen: Screen,
    anchor: Anchor,
) -> Entity {
    c.spawn((
        Widget(screen),
        Text2d::new(value.into()),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
        anchor,
        Transform::from_translation(xyz(p, z)),
    ))
    .id()
}
fn dynamic(
    c: &mut Commands,
    p: Point,
    k: Dynamic,
    size: f32,
    color: Color,
    z: f32,
    screen: Screen,
) {
    let id = text(c, p, "", size, color, z, screen, Anchor::TopLeft);
    c.entity(id).insert(k);
}
fn button(c: &mut Commands, r: Rect, label: &str, action: Action, screen: Screen) {
    let z = if screen == Screen::Menu { 53. } else { 13. };
    c.spawn((
        Widget(screen),
        Button {
            rect: r,
            action,
            screen,
        },
        Sprite::from_color(PANEL, Vec2::new(r.width, r.height)),
        Transform::from_translation(xyz(r.center(), z)),
    ));
    let id = text(
        c,
        r.center(),
        label,
        13.,
        INK,
        z + 1.,
        screen,
        Anchor::Center,
    );
    c.entity(id).insert(ButtonCaption(action));
}
fn axis(c: &mut Commands, r: Rect, labels: &[(&str, Action)], screen: Screen, gap: f32) {
    let w = (r.width - gap * (labels.len().saturating_sub(1) as f32)) / labels.len() as f32;
    for (i, (label, a)) in labels.iter().enumerate() {
        button(
            c,
            Rect::new(r.x + i as f32 * (w + gap), r.y, w, r.height),
            label,
            *a,
            screen,
        );
    }
}
const VIEWS: [&str; 10] = [
    "Network",
    "Civilisation",
    "Research",
    "Timeline",
    "Intelligence",
    "Archive",
    "War room",
    "Campaign",
    "Build",
    "Explore",
];
pub fn setup(mut c: Commands) {
    let game = Screen::Game;
    let menu = Screen::Menu;
    sprite(&mut c, Rect::new(0., 0., 1280., 75.), PANEL, 9., game);
    text(
        &mut c,
        Point::new(20., 13.),
        "INCURSION",
        29.,
        INK,
        11.,
        game,
        Anchor::TopLeft,
    );
    text(
        &mut c,
        Point::new(22., 46.),
        "D I M E N S I O N A L   A U T H O R I T Y",
        10.,
        MUTED,
        11.,
        game,
        Anchor::TopLeft,
    );
    for (x, label, k) in [
        (298., "CAMPAIGN", Dynamic::Status),
        (480., "COMMAND ENERGY", Dynamic::Energy),
        (663., "SURVIVING POPULATION", Dynamic::Population),
        (861., "ENTROPY", Dynamic::Entropy),
    ] {
        sprite(
            &mut c,
            Rect::new(x, 11., 174., 53.),
            Color::srgb(0.06, 0.105, 0.155),
            10.,
            game,
        );
        text(
            &mut c,
            Point::new(x + 10., 17.),
            label,
            10.,
            MUTED,
            11.,
            game,
            Anchor::TopLeft,
        );
        dynamic(&mut c, Point::new(x + 10., 33.), k, 18., CYAN, 11., game);
    }
    button(
        &mut c,
        Rect::new(1050., 19., 100., 36.),
        "Sound",
        Action::Mute,
        game,
    );
    button(
        &mut c,
        Rect::new(1158., 19., 102., 36.),
        "Menu",
        Action::Menu,
        game,
    );
    let tabs: Vec<_> = VIEWS
        .iter()
        .enumerate()
        .map(|(i, &v)| (v, Action::View(i)))
        .collect();
    axis(&mut c, Rect::new(20., 80., 812., 30.), &tabs, game, 4.);
    sprite(
        &mut c,
        Rect::new(18., 114., 816., 480.),
        Color::srgb(0.14, 0.23, 0.34),
        -4.,
        game,
    );
    // The map's stars and atmosphere are generated as a texture by effects.
    sprite(&mut c, Rect::new(846., 80., 414., 704.), PANEL, 9., game);
    dynamic(
        &mut c,
        Point::new(862., 93.),
        Dynamic::Selection,
        19.,
        INK,
        11.,
        game,
    );
    dynamic(
        &mut c,
        Point::new(862., 119.),
        Dynamic::Pressure,
        13.,
        GOLD,
        11.,
        game,
    );
    sprite(
        &mut c,
        Rect::new(862., 143., 382., 1.),
        Color::srgb(0.19, 0.29, 0.4),
        10.,
        game,
    );
    dynamic(
        &mut c,
        Point::new(862., 745.),
        Dynamic::Message,
        12.,
        GOLD,
        11.,
        game,
    );
    sprite(
        &mut c,
        Rect::new(20., 603., 812., 33.),
        Color::srgb(0.06, 0.10, 0.14),
        9.,
        game,
    );
    dynamic(
        &mut c,
        Point::new(30., 610.),
        Dynamic::Legend,
        12.,
        MUTED,
        11.,
        game,
    );
    button(
        &mut c,
        Rect::new(618., 606., 50., 26.),
        "−",
        Action::Zoom(-1),
        game,
    );
    button(
        &mut c,
        Rect::new(674., 606., 50., 26.),
        "+",
        Action::Zoom(1),
        game,
    );
    button(
        &mut c,
        Rect::new(730., 606., 96., 26.),
        "Fit map",
        Action::ResetMap,
        game,
    );
    sprite(&mut c, Rect::new(20., 643., 812., 140.), PANEL, 9., game);
    axis(
        &mut c,
        Rect::new(28., 651., 796., 31.),
        &[
            ("Run / pause", Action::Key(KeyCode::Space)),
            ("Step", Action::Key(KeyCode::KeyN)),
            ("Save", Action::Key(KeyCode::F5)),
            ("Load", Action::Key(KeyCode::F9)),
            ("Replay −5", Action::Key(KeyCode::BracketLeft)),
            ("Replay +5", Action::Key(KeyCode::BracketRight)),
            ("Live", Action::Key(KeyCode::Escape)),
            ("Restart", Action::Key(KeyCode::KeyR)),
        ],
        game,
        5.,
    );
    let actions: [&[(&str, Action)]; 10] = [
        &[
            ("Stabilise • 28", Action::Key(KeyCode::KeyS)),
            ("Separate • 60", Action::Key(KeyCode::KeyD)),
            ("Aid • 20", Action::Key(KeyCode::KeyA)),
            ("Mediate • 15", Action::Key(KeyCode::KeyM)),
        ],
        &[
            ("Aid • 20", Action::Key(KeyCode::KeyA)),
            ("Mediate • 15", Action::Key(KeyCode::KeyM)),
            ("Stabilise • 28", Action::Key(KeyCode::KeyS)),
        ],
        &[
            ("Prev tech", Action::Key(KeyCode::KeyQ)),
            ("Next tech", Action::Key(KeyCode::KeyE)),
            ("Prioritise", Action::Key(KeyCode::KeyP)),
            ("Auto", Action::Key(KeyCode::KeyU)),
            ("Grant • 24", Action::Key(KeyCode::KeyG)),
            ("Survey • 30", Action::Key(KeyCode::KeyX)),
        ],
        &[
            ("Branch • 45", Action::Key(KeyCode::KeyB)),
            ("Merge • 50", Action::Key(KeyCode::KeyJ)),
            ("Purge • 35", Action::Key(KeyCode::KeyH)),
        ],
        &[
            ("Stabilise • 28", Action::Key(KeyCode::KeyS)),
            ("Separate • 60", Action::Key(KeyCode::KeyD)),
            ("Purge • 35", Action::Key(KeyCode::KeyH)),
            ("Apply advice (Z)", Action::Key(KeyCode::KeyZ)),
        ],
        &[
            ("Branch • 45", Action::Key(KeyCode::KeyB)),
            ("Merge • 50", Action::Key(KeyCode::KeyJ)),
            ("Focus incident", Action::Key(KeyCode::KeyI)),
            ("Protect", Action::Key(KeyCode::KeyL)),
            ("Exploit", Action::Key(KeyCode::KeyK)),
        ],
        &[
            ("Recruit • 12", Action::Key(KeyCode::KeyC)),
            ("Deploy • 8", Action::Key(KeyCode::KeyV)),
            ("Peace • 15", Action::Key(KeyCode::Digit1)),
            ("Alliance • 15", Action::Key(KeyCode::Digit2)),
            ("War • 15", Action::Key(KeyCode::Digit3)),
        ],
        &[
            ("Focus", Action::Key(KeyCode::KeyI)),
            ("Stabilise", Action::Key(KeyCode::KeyS)),
            ("Mediate", Action::Key(KeyCode::KeyM)),
            ("Fund", Action::Key(KeyCode::KeyG)),
            ("Protect", Action::Key(KeyCode::KeyL)),
            ("Exploit", Action::Key(KeyCode::KeyK)),
        ],
        &[
            ("Previous", Action::Key(KeyCode::KeyQ)),
            ("Next", Action::Key(KeyCode::KeyE)),
            ("Build", Action::Key(KeyCode::KeyB)),
            ("Upgrade", Action::Key(KeyCode::KeyU)),
            ("Repair", Action::Key(KeyCode::KeyH)),
            ("Cancel", Action::Key(KeyCode::KeyX)),
        ],
        &[
            ("Prev signal", Action::Key(KeyCode::KeyQ)),
            ("Next signal", Action::Key(KeyCode::KeyE)),
            ("Scout 16E", Action::Key(KeyCode::KeyB)),
            ("Colonise 38E", Action::Key(KeyCode::KeyU)),
            ("Excavate 20E", Action::Key(KeyCode::KeyX)),
        ],
    ];
    for (i, row) in actions.iter().enumerate() {
        axis(
            &mut c,
            Rect::new(28., 690., 796., 35.),
            row,
            Screen::View(i),
            5.,
        );
    }
    dynamic(
        &mut c,
        Point::new(30., 735.),
        Dynamic::Alert,
        14.,
        GOLD,
        11.,
        game,
    );
    text(&mut c,Point::new(30.,762.),"Left click reality / link  ·  Right drag map  ·  Scroll zoom  ·  Space pause  ·  F cycle view",11.,MUTED,11.,game,Anchor::TopLeft);

    // Menu overlay is independent of the command deck and deliberately blocks gameplay.
    sprite(
        &mut c,
        Rect::new(0., 0., 1280., 800.),
        Color::srgb(0.018, 0.034, 0.058),
        49.,
        menu,
    );
    sprite(&mut c, Rect::new(0., 0., 1280., 5.), CYAN, 51., menu);
    text(
        &mut c,
        Point::new(48., 32.),
        "INCURSION",
        60.,
        INK,
        52.,
        menu,
        Anchor::TopLeft,
    );
    text(
        &mut c,
        Point::new(52., 112.),
        "SURVIVAL IS A CHOICE.",
        15.,
        GOLD,
        52.,
        menu,
        Anchor::TopLeft,
    );
    text(
        &mut c,
        Point::new(52., 159.),
        "SELECT CAMPAIGN",
        14.,
        MUTED,
        52.,
        menu,
        Anchor::TopLeft,
    );
    for (i, (s, label)) in [
        (Scenario::Academy, "ACADEMY  /  First watch"),
        (Scenario::Fracture, "FRACTURE  /  Resonance storm"),
        (Scenario::Exodus, "EXODUS  /  Living corridor"),
        (Scenario::ColdWar, "COLD WAR  /  Contested frontier"),
        (Scenario::Sandbox, "SANDBOX  /  Free survival"),
    ]
    .into_iter()
    .enumerate()
    {
        button(
            &mut c,
            Rect::new(52., 190. + i as f32 * 65., 456., 52.),
            label,
            Action::Scenario(s),
            menu,
        );
    }
    sprite(
        &mut c,
        Rect::new(538., 160., 690., 555.),
        Color::srgb(0.045, 0.075, 0.12),
        51.,
        menu,
    );
    dynamic(
        &mut c,
        Point::new(562., 183.),
        Dynamic::MenuDetails,
        19.,
        INK,
        52.,
        menu,
    );
    text(
        &mut c,
        Point::new(562., 342.),
        "DIFFICULTY",
        12.,
        MUTED,
        52.,
        menu,
        Anchor::TopLeft,
    );
    axis(
        &mut c,
        Rect::new(562., 365., 640., 38.),
        &[
            ("Story", Action::Difficulty(Difficulty::Story)),
            ("Standard", Action::Difficulty(Difficulty::Standard)),
            ("Expert", Action::Difficulty(Difficulty::Expert)),
        ],
        menu,
        6.,
    );
    text(
        &mut c,
        Point::new(562., 423.),
        "CAMPAIGN CONFIGURATION",
        12.,
        MUTED,
        52.,
        menu,
        Anchor::TopLeft,
    );
    axis(
        &mut c,
        Rect::new(562., 446., 640., 38.),
        &[
            ("Seed −", Action::Seed(-1)),
            ("Seed +", Action::Seed(1)),
            ("Worlds −", Action::Count(-1)),
            ("Worlds +", Action::Count(1)),
            ("Warfare", Action::Warfare),
        ],
        menu,
        6.,
    );
    button(
        &mut c,
        Rect::new(562., 515., 640., 53.),
        "LAUNCH CAMPAIGN",
        Action::Start,
        menu,
    );
    axis(
        &mut c,
        Rect::new(562., 584., 640., 42.),
        &[
            ("Resume session", Action::Resume),
            ("Load selected", Action::Load),
            ("Sound", Action::Mute),
        ],
        menu,
        6.,
    );
    axis(
        &mut c,
        Rect::new(52., 528., 456., 34.),
        &[
            ("Speed", Action::Speed),
            ("Motion", Action::Motion),
            ("Autosave", Action::Autosave),
        ],
        menu,
        5.,
    );
    axis(
        &mut c,
        Rect::new(52., 577., 456., 38.),
        &[
            ("Balance profile", Action::Profile),
            ("Next campaign", Action::NextScenario),
        ],
        menu,
        5.,
    );
    text(&mut c, Point::new(52., 633.), "Start with Academy. Finish its lessons to continue.\nIntelligence offers forecast-based command advice.", 13., MUTED, 52., menu, Anchor::TopLeft);
    axis(
        &mut c,
        Rect::new(562., 634., 640., 32.),
        &[("Slot", Action::Slot), ("Load previous", Action::Recover)],
        menu,
        6.,
    );
    dynamic(
        &mut c,
        Point::new(562., 673.),
        Dynamic::SlotDetails,
        12.,
        INK,
        52.,
        menu,
    );
    dynamic(
        &mut c,
        Point::new(562., 696.),
        Dynamic::MenuError,
        13.,
        DANGER,
        52.,
        menu,
    );
    text(
        &mut c,
        Point::new(52., 750.),
        "v1.2 INFRASTRUCTURE  /  Deterministic campaigns · Original universe simulation",
        13.,
        MUTED,
        52.,
        menu,
        Anchor::TopLeft,
    );
}
fn is_game_command(k: KeyCode) -> bool {
    !matches!(
        k,
        KeyCode::F5
            | KeyCode::F9
            | KeyCode::BracketLeft
            | KeyCode::BracketRight
            | KeyCode::Escape
            | KeyCode::KeyI
            | KeyCode::KeyQ
            | KeyCode::KeyE
            | KeyCode::KeyR
    )
}
fn enabled(a: Action, d: &Deck, s: &Session) -> bool {
    match a {
        Action::Resume => d.started,
        Action::NextScenario => {
            d.started && incursion::progression::next_scenario(&s.campaign).is_some()
        }
        Action::Mute => cfg!(feature = "client-audio"),
        Action::Warfare => d.menu_scenario.valid_mode(!d.menu_warfare),
        Action::Count(n) => {
            if n < 0 {
                d.menu_count > 8
            } else {
                d.menu_count < 48
            }
        }
        Action::Key(k) if is_game_command(k) => {
            if s.replay.is_some() || s.sim().campaign_finished() {
                return false;
            }
            if s.view == 9 && matches!(k, KeyCode::KeyB | KeyCode::KeyU | KeyCode::KeyX) {
                return s.sim().exploration().is_some();
            }
            if s.view == 8
                && matches!(
                    k,
                    KeyCode::KeyB | KeyCode::KeyU | KeyCode::KeyH | KeyCode::KeyX
                )
            {
                return s.sim().infrastructure().is_some();
            }
            if k == KeyCode::KeyZ {
                return !s.running && s.view == 4;
            }
            if matches!(k, KeyCode::KeyL | KeyCode::KeyK) {
                return if s.view == 5 {
                    s.sim().chronicle().and_then(|c| c.pending()).is_some()
                } else {
                    s.sim().story().and_then(|st| st.pending_crisis()).is_some()
                };
            }
            if matches!(
                k,
                KeyCode::KeyC | KeyCode::KeyV | KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3
            ) {
                return s.sim().warfare().is_some();
            }
            true
        }
        Action::Key(KeyCode::Escape) => s.replay.is_some(),
        _ => true,
    }
}
fn activate(a: Action, d: &mut Deck, s: &mut Session) {
    if !enabled(a, d, s) {
        return;
    }
    match a {
        Action::Key(k) => d.virtual_key = Some(k),
        Action::View(v) => s.view = v,
        Action::Menu => {
            d.open(s);
            d.block_game = true;
        }
        Action::Start => d.launch(s),
        Action::Resume => d.close(),
        Action::Load => d.load(s, false),
        Action::Recover => d.load(s, true),
        Action::Slot => {
            d.slot = d.slot.next();
            d.refresh_slot();
        }
        Action::Speed => d.speed = (d.speed + 1) % 3,
        Action::Motion => d.reduced_motion = !d.reduced_motion,
        Action::Autosave => d.autosave = !d.autosave,
        Action::Profile => {
            d.menu_profile = match d.menu_profile {
                BalanceProfile::Infrastructure => BalanceProfile::Exploration,
                BalanceProfile::Exploration => BalanceProfile::Classic,
                BalanceProfile::Chronicles => BalanceProfile::Infrastructure,
                BalanceProfile::Classic => BalanceProfile::Alpha,
                BalanceProfile::Alpha => BalanceProfile::Chronicles,
            }
        }
        Action::NextScenario => {
            if let Some(next) = incursion::progression::next_scenario(&s.campaign) {
                d.choose_scenario(next);
                d.menu_error = "Next campaign selected. Launch when ready.".into();
            }
        }
        Action::Scenario(scenario) => d.choose_scenario(scenario),
        Action::Difficulty(difficulty) => d.menu_difficulty = difficulty,
        Action::Warfare => d.menu_warfare = !d.menu_warfare,
        Action::Seed(n) => {
            if n < 0 {
                d.menu_seed = d.menu_seed.wrapping_sub(1);
            } else {
                d.menu_seed = d.menu_seed.wrapping_add(1);
            }
        }
        Action::Count(n) => {
            d.menu_count = (d.menu_count as i32 + n as i32 * 8).clamp(8, 48) as usize
        }
        Action::ResetMap => d.nav = MapNavigation::default(),
        Action::Zoom(n) => d
            .nav
            .zoom_at(MAP_RECT.center(), if n > 0 { 1.22 } else { 1. / 1.22 }),
        Action::Mute => d.muted = !d.muted,
    }
}
pub fn mouse_input(
    mut d: ResMut<Deck>,
    mut s: ResMut<Session>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    buttons: Query<&Button>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
) {
    d.virtual_key = None;
    d.block_game = d.menu;
    let cursor = windows
        .get_single()
        .ok()
        .and_then(|w| w.cursor_position())
        .map(|v| Point::new(v.x, v.y));
    let delta = motion.read().fold(Vec2::ZERO, |v, e| v + e.delta);
    let scroll = wheel
        .read()
        .map(|e| {
            if e.unit == MouseScrollUnit::Pixel {
                e.y / 80.
            } else {
                e.y
            }
        })
        .sum::<f32>();
    if d.menu {
        if keys.just_pressed(KeyCode::Enter) {
            d.launch(&mut s);
            return;
        }
        if keys.just_pressed(KeyCode::Escape) && d.started {
            d.close();
            return;
        }
    } else if keys.just_pressed(KeyCode::F10)
        || (keys.just_pressed(KeyCode::Escape) && s.replay.is_none())
    {
        d.open(&mut s);
        d.block_game = true;
        return;
    }
    if mouse.just_released(MouseButton::Left) {
        d.click_guard = false;
    }
    if !d.menu {
        if mouse.just_pressed(MouseButton::Right) {
            d.dragging = cursor.is_some_and(|p| MAP_RECT.contains(p));
        }
        if !mouse.pressed(MouseButton::Right) {
            d.dragging = false;
        }
        if d.dragging {
            d.nav.drag(Point::new(delta.x, delta.y));
        }
        if let Some(p) = cursor.filter(|p| MAP_RECT.contains(*p)) {
            if scroll != 0. {
                d.nav.zoom_at(p, 1.15f32.powf(scroll.clamp(-6., 6.)));
            }
        }
        d.hovered = cursor.and_then(|p| pick_map(p, d.nav, s.sim().graph()));
    } else {
        d.hovered = None;
        d.dragging = false;
    }
    if mouse.just_pressed(MouseButton::Left) && !d.click_guard {
        d.click_guard = true;
        if let Some(p) = cursor {
            if let Some(b) = buttons
                .iter()
                .find(|b| d.show(b.screen, s.view) && b.rect.contains(p))
            {
                activate(b.action, &mut d, &mut s);
                return;
            }
            if !d.menu {
                let hit = pick_map(p, d.nav, s.sim().graph());
                match hit {
                    Some(MapHit::World(id)) => {
                        s.selected = id;
                        s.edge_cursor = 0;
                    }
                    Some(MapHit::Link(i)) => {
                        let l = &s.sim().graph().links()[i];
                        let owner = if s.selected == l.a || s.selected == l.b {
                            s.selected
                        } else {
                            l.a
                        };
                        let cursor = s
                            .sim()
                            .graph()
                            .incident_links(owner)
                            .unwrap()
                            .iter()
                            .position(|&j| j == i)
                            .unwrap_or(0);
                        s.selected = owner;
                        s.edge_cursor = cursor;
                    }
                    None => {}
                }
            }
        }
    }
}
pub fn refresh(
    d: Res<Deck>,
    s: Res<Session>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut widgets: Query<(&Widget, &mut Visibility)>,
    mut buttons: Query<(&Button, &mut Sprite)>,
    mut captions: Query<(&ButtonCaption, &mut Text2d), Without<Dynamic>>,
    mut details: Query<(&Dynamic, &mut Text2d), Without<ButtonCaption>>,
) {
    let cursor = windows
        .get_single()
        .ok()
        .and_then(|w| w.cursor_position())
        .map(|p| Point::new(p.x, p.y));
    for (w, mut v) in &mut widgets {
        *v = if d.show(w.0, s.view) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (b, mut sprite) in &mut buttons {
        let active = match b.action {
            Action::View(v) => s.view == v,
            Action::Scenario(v) => d.menu_scenario == v,
            Action::Difficulty(v) => d.menu_difficulty == v,
            Action::Warfare => d.menu_warfare,
            Action::Start => true,
            _ => false,
        };
        sprite.color = if !enabled(b.action, &d, &s) {
            Color::srgb(0.04, 0.055, 0.08)
        } else if cursor.is_some_and(|p| b.rect.contains(p)) {
            Color::srgb(0.19, 0.38, 0.48)
        } else if active {
            Color::srgb(0.09, 0.27, 0.34)
        } else {
            Color::srgb(0.072, 0.12, 0.18)
        };
    }
    for (label, mut t) in &mut captions {
        match label.0 {
            Action::Profile => **t = format!("Rules: {}", d.menu_profile.name()),
            Action::Slot => **t = format!("Slot {}", d.slot.name()),
            Action::Speed => **t = format!("Speed {}", ["0.5×", "1×", "2×"][d.speed]),
            Action::Motion => {
                **t = if d.reduced_motion {
                    "Motion low".into()
                } else {
                    "Motion full".into()
                }
            }
            Action::Autosave => {
                **t = if d.autosave {
                    "Autosave on".into()
                } else {
                    "Autosave off".into()
                }
            }
            Action::Key(KeyCode::F5) => **t = format!("Save {}", d.slot.name()),
            Action::Key(KeyCode::F9) => **t = format!("Load {}", d.slot.name()),
            Action::Mute => {
                **t = if !cfg!(feature = "client-audio") {
                    "No audio".into()
                } else if d.muted {
                    "Sound off".into()
                } else {
                    "Sound on".into()
                }
            }
            Action::Key(KeyCode::Space) => {
                **t = if s.running {
                    "Pause".into()
                } else {
                    "Run".into()
                }
            }
            _ => {}
        }
    }
    let sim = s.sim();
    let u = &sim.graph().universes()[s.selected];
    let link = &sim.graph().links()[s.target_link()];
    let timeline = sim.timeline().expect("campaign");
    for (k, mut t) in &mut details {
        let value = match k {
            Dynamic::Status => format!(
                "{:03}/150  {}",
                sim.tick(),
                if s.replay.is_some() {
                    "REPLAY"
                } else if sim.campaign_finished() {
                    "END"
                } else if s.running {
                    "LIVE"
                } else {
                    "HOLD"
                }
            ),
            Dynamic::Energy => format!("{:03} / 150", sim.energy()),
            Dynamic::Population => format!(
                "{}% / {}% goal",
                timeline.survivor_population(sim.graph()) * 100 / timeline.initial_population(),
                sim.tuning().rules.survival_percent
            ),
            Dynamic::Entropy => format!("{:03}  /  {:?}", timeline.entropy(), timeline.epoch()),
            Dynamic::Selection => format!("#{:02}  {}", u.id, u.name),
            Dynamic::Pressure => format!(
                "Stability {:03}   |   Link {:02} → {:02} : {:03}",
                u.stability, link.a, link.b, link.pressure
            ),
            Dynamic::Alert => {
                if let Some(i) = sim.chronicle().and_then(|c| c.pending()) {
                    format!("ARCHIVE · {} / #{} / {} ticks left", i.kind.name(),i.world,i.deadline.saturating_sub(sim.tick()))
                } else if let Some(story) = sim.story() {
                    if let Some(c) = story.pending_crisis() {
                        format!(
                            "CRISIS  ·  {}  /  reality #{}  /  {} ticks remaining",
                            c.kind.name(),
                            c.world,
                            c.deadline.saturating_sub(sim.tick())
                        )
                    } else if let Some(end) = story.ending() {
                        format!("CAMPAIGN CONCLUDED  ·  {end:?}")
                    } else if let Some(m) = story.active_mission() {
                        match m.goal {
                            Goal::Lesson(Lesson::Stabilise(_)) => {
                                "LESSON 1  ·  Focus, then Stabilise (I, S)".into()
                            }
                            Goal::Lesson(Lesson::Mediate(_)) => {
                                "LESSON 2  ·  Focus, then Mediate (I, M)".into()
                            }
                            Goal::Lesson(Lesson::Fund(_)) => {
                                "LESSON 3  ·  Focus, then Fund (I, G)".into()
                            }
                            Goal::Lesson(Lesson::Advance(_)) => {
                                "LESSON 4  ·  Step or run until the objective is complete".into()
                            }
                            _ => format!("OBJECTIVE  ·  {}  /  due {}", m.goal, m.deadline),
                        }
                    } else if story.scenario() == Scenario::Academy && story.completed() == 4 {
                        "ACADEMY COMPLETE  ·  Menu → Next campaign → Launch".into()
                    } else if story
                        .missions()
                        .last()
                        .is_some_and(|m| matches!(m.state, MissionState::Failed { .. }))
                    {
                        "OBJECTIVE FAILED  ·  Review the campaign log".into()
                    } else {
                        "NETWORK STABLE  ·  Monitor incoming dimensional activity".into()
                    }
                } else {
                    format!(
                        "NETWORK  ·  {} active incursions  /  {} critical links",
                        sim.active_incursions(),
                        timeline.critical_links(sim.graph())
                    )
                }
            }
            Dynamic::Message => s.message.chars().take(58).collect(),
            Dynamic::MenuDetails => {
                let briefing=match d.menu_scenario{
                    Scenario::Academy=>"Learn stabilisation, diplomacy and research.\nFour guided lessons; no rival powers.",
                    Scenario::Fracture=>"A resonance storm fractures the lattice.\nRestore weak realities and contain the surge.",
                    Scenario::Exodus=>"Populations are stranded in fragile realities.\nKeep corridors open and support evacuation.",
                    Scenario::ColdWar=>"Rival powers contest interconnected worlds.\nControl territory without losing continuity.",
                    Scenario::Sandbox=>"The multiverse is yours to manage.\nNo scripted objectives; Chronicles adds emergent incidents.",
                };
                format!(
                    "{} / {} rules\n\n{}\n\nSeed {}    ·    {} universes    ·    Warfare {}",
                    d.menu_scenario.name().to_uppercase(),
                    d.menu_profile.name(),
                    briefing,
                    d.menu_seed,
                    d.menu_count,
                    if d.menu_warfare { "ON" } else { "OFF" }
                )
            }
            Dynamic::SlotDetails => d.slot_detail.clone(),
            Dynamic::MenuError => d.menu_error.chars().take(85).collect(),
            Dynamic::Legend => format!(
                "{} · Zoom {:.0}%  |  {}",
                VIEWS[s.view],
                d.nav.zoom * 100.,
                match s.view {
                    6 if sim.warfare().is_some() => "Cyan Authority · Red / violet rivals",
                    4 => "Red forecast losses · Orange critical links",
                    5 if sim.chronicle().is_some() => "Cyan assembly · Gold exchange · Violet enclave · Green observatory · Pink incident",
                    5 => "Violet ancestry · Gold selected link",
                    8 => "Gold builds · Green online / corridors · Red offline",
                    _ => "Cyan healthy · Amber contact · Red critical",
                }
            ),
        };
        if t.0 != value {
            t.0 = value;
        }
    }
}
