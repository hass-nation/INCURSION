use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::WindowResolution;
#[cfg(feature = "client-audio")]
#[path = "client/audio.rs"]
mod audio;
#[path = "client/deck.rs"]
mod deck;
#[path = "client/effects.rs"]
mod effects;
use incursion::{
    BalanceProfile, Campaign, CivilEvent, CrisisChoice, Difficulty, ExpeditionOutcome, Fate, Goal,
    IntelReport, Intervention, Lesson, ResearchEvent, Scenario, Simulation, Stage, Stance,
    Technology, TimelineEvent, AUTHORITY,
};

const SEED: u64 = 42;
const COUNT: usize = 16;

#[derive(Resource)]
struct Session {
    campaign: Campaign,
    replay: Option<Simulation>,
    revision: u64,
    selected: usize,
    edge_cursor: usize,
    running: bool,
    timer: Timer,
    message: String,
    view: usize,
    tech_cursor: usize,
    installation_cursor: usize,
    signal_cursor: usize,
}

impl Session {
    fn new() -> Self {
        Self {
            campaign: Campaign::with_profile(
                SEED,
                COUNT,
                Difficulty::Story,
                false,
                Scenario::Academy,
                BalanceProfile::Exploration,
            )
            .expect("valid campaign settings"),
            replay: None,
            revision: 0,
            selected: 0,
            edge_cursor: 0,
            running: false,
            timer: Timer::from_seconds(0.55, TimerMode::Repeating),
            message: "Campaign ready. Press Space to run.".into(),
            view: 7,
            tech_cursor: 0,
            installation_cursor: 0,
            signal_cursor: 0,
        }
    }
    fn replace_campaign(&mut self, campaign: Campaign) {
        let revision = self.revision.wrapping_add(1);
        *self = Self::new();
        self.campaign = campaign;
        self.revision = revision;
        self.message = "Campaign ready.".into();
    }
    fn sim(&self) -> &Simulation {
        self.replay
            .as_ref()
            .unwrap_or_else(|| self.campaign.simulation())
    }
    fn target_link(&self) -> usize {
        let links = self.sim().graph().incident_links(self.selected).unwrap();
        links[self.edge_cursor % links.len()]
    }
}
#[derive(Component)]
struct Reality(usize);
#[derive(Component)]
struct RealityLabel(usize);
#[derive(Component)]
struct Connection(usize);
#[derive(Component)]
struct FleetMarker(u64);
#[derive(Component)]
struct Hud;
#[derive(Resource, Default)]
struct MapShape {
    nodes: usize,
    links: usize,
    revision: u64,
}

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb(0.028, 0.043, 0.075)))
        .insert_resource(Session::new())
        .init_resource::<MapShape>()
        .init_resource::<deck::Deck>()
        .init_resource::<effects::Animation>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "INCURSION // Dimensional Authority".into(),
                resolution: WindowResolution::new(1280.0, 800.0).with_scale_factor_override(1.0),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, (setup, deck::setup, effects::setup).chain())
        .add_systems(
            Update,
            (
                deck::mouse_input,
                input,
                advance,
                autosave,
                sync_map,
                sync_fleet_markers,
                redraw,
                effects::animate_state,
                effects::layout,
                deck::refresh,
            )
                .chain(),
        );
    #[cfg(feature = "client-audio")]
    {
        app.add_systems(Startup, audio::setup)
            .add_systems(Update, audio::update.after(deck::refresh));
    }
    app.run();
}

fn location(u: &incursion::Universe) -> Vec2 {
    Vec2::new(
        u.position[0] as f32 * 0.42 - 190.0,
        u.position[1] as f32 * 0.29 + 10.0,
    )
}
fn sync_map(
    mut commands: Commands,
    session: Res<Session>,
    mut shape: ResMut<MapShape>,
    assets: Res<effects::VisualAssets>,
    entities: Query<
        Entity,
        Or<(
            With<Reality>,
            With<Connection>,
            With<RealityLabel>,
            With<effects::Halo>,
        )>,
    >,
) {
    let graph = session.sim().graph();
    let nodes = graph.universes().len();
    let links = graph.links().len();
    if shape.nodes == nodes && shape.links == links && shape.revision == session.revision {
        return;
    }
    for entity in &entities {
        commands.entity(entity).despawn();
    }
    shape.nodes = nodes;
    shape.links = links;
    shape.revision = session.revision;
    for (idx, edge) in graph.links().iter().enumerate() {
        let a = location(&graph.universes()[edge.a]);
        let b = location(&graph.universes()[edge.b]);
        let offset = b - a;
        let center = (a + b) / 2.0;
        commands.spawn((
            Connection(idx),
            Sprite::from_color(
                Color::srgb(0.15, 0.26, 0.35),
                Vec2::new(offset.length(), 2.0),
            ),
            Transform::from_xyz(center.x, center.y, 0.0)
                .with_rotation(Quat::from_rotation_z(offset.y.atan2(offset.x))),
        ));
    }
    for u in graph.universes() {
        let p = location(u);
        commands.spawn((
            Reality(u.id),
            Sprite {
                image: assets.planet.clone(),
                custom_size: Some(Vec2::splat(28.)),
                ..default()
            },
            Transform::from_xyz(p.x, p.y, 2.0)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
        commands.spawn((
            effects::Halo(u.id),
            Sprite {
                image: assets.ring.clone(),
                custom_size: Some(Vec2::splat(42.)),
                ..default()
            },
            Transform::from_xyz(p.x, p.y, 1.),
        ));
        commands.spawn((
            RealityLabel(u.id),
            Text2d::new(format!("{:02} · {}", u.id, u.name)),
            TextFont {
                font_size: 11.0,
                ..default()
            },
            TextColor(Color::srgb(0.85, 0.93, 1.0)),
            Transform::from_xyz(p.x, p.y - 24.0, 3.0),
        ));
    }
}
fn faction_color(f: usize) -> Color {
    match f {
        0 => Color::srgb(0.22, 0.75, 0.87),
        1 => Color::srgb(0.93, 0.34, 0.25),
        _ => Color::srgb(0.74, 0.45, 0.95),
    }
}
fn sync_fleet_markers(
    mut commands: Commands,
    session: Res<Session>,
    mut last: Local<Option<(u64, u64, usize, usize)>>,
    mut markers: Query<(Entity, &FleetMarker, &mut Transform, &mut Sprite)>,
) {
    let key = (
        session.revision,
        session.sim().tick(),
        session.campaign.decisions().len(),
        session.view,
    );
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    let sim = session.sim();
    let fleets = if session.view == 6 {
        sim.warfare().map_or(&[][..], |w| w.fleets())
    } else {
        &[]
    };
    let mut existing = std::collections::BTreeSet::new();
    let pose = |f: &incursion::Fleet| {
        let from = location(&sim.graph().universes()[f.from]);
        let to = location(&sim.graph().universes()[f.to]);
        let delta = to - from;
        let progress = (sim.tick().saturating_sub(f.launched) as f32
            / (f.arrives - f.launched) as f32)
            .clamp(0.08, 0.92);
        let pos = from.lerp(to, progress);
        Transform::from_xyz(pos.x, pos.y, 4.0)
            .with_rotation(Quat::from_rotation_z(delta.y.atan2(delta.x)))
    };
    for (entity, marker, mut transform, mut sprite) in &mut markers {
        if let Some(f) = fleets.iter().find(|f| f.id == marker.0) {
            *transform = pose(f);
            sprite.color = faction_color(f.faction);
            existing.insert(f.id);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for f in fleets.iter().filter(|f| !existing.contains(&f.id)) {
        commands.spawn((
            FleetMarker(f.id),
            Sprite::from_color(faction_color(f.faction), Vec2::new(15., 7.)),
            pose(f),
        ));
    }
}
fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        Hud,
        Text2d::new(""),
        TextFont {
            font_size: 14.,
            ..default()
        },
        TextColor(deck::INK),
        Anchor::TopLeft,
        bevy::text::TextBounds::new(382., 580.),
        Transform::from_translation(deck::xyz(
            incursion::presentation::Point::new(862., 154.),
            11.,
        )),
    ));
}

fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    mut deck: ResMut<deck::Deck>,
) {
    if deck.block_game {
        return;
    }
    let virtual_key = deck.virtual_key;
    let pressed = |key| keys.just_pressed(key) || virtual_key == Some(key);
    if pressed(KeyCode::KeyR) {
        let campaign = Campaign::with_profile(
            session.campaign.seed(),
            session.campaign.original_count(),
            session.campaign.difficulty(),
            session.campaign.warfare_enabled(),
            session.campaign.scenario(),
            session.campaign.balance_profile(),
        )
        .expect("valid settings");
        let revision = session.revision.wrapping_add(1);
        *session = Session::new();
        session.campaign = campaign;
        session.revision = revision;
        return;
    }
    if pressed(KeyCode::F5) {
        session.message = deck.save_selected(&session);
    }
    if pressed(KeyCode::F9) {
        if let Err(e) = deck.restore_selected(&mut session, false) {
            session.message = format!("Load: {e}");
        }
        return;
    }
    if pressed(KeyCode::KeyY)
        && session.replay.is_none()
        && session.campaign.simulation().tick() == 0
        && session.campaign.decisions().is_empty()
    {
        session.campaign = Campaign::with_profile(
            session.campaign.seed(),
            session.campaign.original_count(),
            session.campaign.difficulty().next(),
            session.campaign.warfare_enabled(),
            session.campaign.scenario(),
            session.campaign.balance_profile(),
        )
        .expect("valid settings");
        session.message = format!("Difficulty: {}", session.campaign.difficulty().name());
        session.running = false;
        session.revision = session.revision.wrapping_add(1);
    }
    if pressed(KeyCode::KeyT)
        && session.replay.is_none()
        && session.campaign.simulation().tick() == 0
        && session.campaign.decisions().is_empty()
    {
        let enabled = !session.campaign.warfare_enabled();
        if !session.campaign.scenario().valid_mode(enabled) {
            session.message = "Scenario requires its current warfare mode.".into();
            return;
        }
        session.campaign = Campaign::with_profile(
            session.campaign.seed(),
            session.campaign.original_count(),
            session.campaign.difficulty(),
            enabled,
            session.campaign.scenario(),
            session.campaign.balance_profile(),
        )
        .expect("valid settings");
        session.running = false;
        session.revision = session.revision.wrapping_add(1);
        session.message = format!("Warfare: {}", if enabled { "enabled" } else { "disabled" });
    }
    if pressed(KeyCode::KeyO)
        && session.replay.is_none()
        && session.campaign.simulation().tick() == 0
        && session.campaign.decisions().is_empty()
    {
        let scenario = session.campaign.scenario().next();
        let warfare = match scenario {
            Scenario::Academy => false,
            Scenario::ColdWar => true,
            _ => session.campaign.warfare_enabled(),
        };
        session.campaign = Campaign::with_profile(
            session.campaign.seed(),
            session.campaign.original_count(),
            session.campaign.difficulty(),
            warfare,
            scenario,
            session.campaign.balance_profile(),
        )
        .expect("valid scenario");
        session.running = false;
        session.revision = session.revision.wrapping_add(1);
        session.selected = 0;
        session.edge_cursor = 0;
        session.view = 7;
        session.message = format!("Scenario: {}", scenario.name());
    }
    if pressed(KeyCode::Escape) && session.replay.take().is_some() {
        session.revision = session.revision.wrapping_add(1);
        session.selected = 0;
        session.edge_cursor = 0;
        session.message = "Returned to live campaign.".into();
    }
    if pressed(KeyCode::BracketLeft) || pressed(KeyCode::BracketRight) {
        let tick = session.sim().tick();
        let target = if pressed(KeyCode::BracketLeft) {
            tick.saturating_sub(5)
        } else {
            (tick + 5).min(session.campaign.simulation().tick())
        };
        match session.campaign.snapshot_at(target) {
            Ok(snapshot) => {
                session.running = false;
                session.replay = Some(snapshot);
                session.revision = session.revision.wrapping_add(1);
                session.selected = 0;
                session.edge_cursor = 0;
                session.message = format!("Replay tick {target}. Esc for live.");
            }
            Err(e) => session.message = format!("Replay: {e}"),
        }
    }
    if pressed(KeyCode::Space) && session.replay.is_none() {
        session.running = !session.running && !session.sim().campaign_finished();
    }
    let count = session.sim().graph().universes().len();
    if pressed(KeyCode::ArrowRight) {
        session.selected = (session.selected + 1) % count;
        session.edge_cursor = 0;
    }
    if pressed(KeyCode::ArrowLeft) {
        session.selected = (session.selected + count - 1) % count;
        session.edge_cursor = 0;
    }
    if pressed(KeyCode::Tab) {
        let len = session
            .sim()
            .graph()
            .incident_links(session.selected)
            .unwrap()
            .len();
        session.edge_cursor = (session.edge_cursor + 1) % len;
    }
    if pressed(KeyCode::KeyF) {
        session.view = (session.view + 1) % 10;
    }
    if session.view == 9 && (pressed(KeyCode::KeyQ) || pressed(KeyCode::KeyE)) {
        let n = session.sim().exploration().map_or(1, |e| e.signals().len());
        session.signal_cursor =
            (session.signal_cursor + if pressed(KeyCode::KeyQ) { n - 1 } else { 1 }) % n;
    } else if session.view == 8 && pressed(KeyCode::KeyQ) {
        session.installation_cursor = (session.installation_cursor + 3) % 4;
    } else if pressed(KeyCode::KeyQ) {
        session.tech_cursor =
            (session.tech_cursor + Technology::ALL.len() - 1) % Technology::ALL.len();
    }
    if session.view == 9 { /* signal cursor handled above */
    } else if session.view == 8 && pressed(KeyCode::KeyE) {
        session.installation_cursor = (session.installation_cursor + 1) % 4;
    } else if pressed(KeyCode::KeyE) {
        session.tech_cursor = (session.tech_cursor + 1) % Technology::ALL.len();
    }
    if pressed(KeyCode::KeyI) {
        let archive = session.view == 5;
        let focus = if archive {
            session
                .sim()
                .chronicle()
                .and_then(|c| c.pending())
                .map(|i| (i.world, Some(i.link)))
        } else {
            session.sim().story().and_then(|s| {
                let mission = s.active_mission().and_then(|m| match m.goal {
                    Goal::Lesson(Lesson::Stabilise(id) | Lesson::Fund(id))
                    | Goal::Restore { world: id, .. } => Some((id, None)),
                    Goal::Lesson(Lesson::Mediate(link)) | Goal::Relieve { link, .. } => {
                        Some((session.sim().graph().links()[link].a, Some(link)))
                    }
                    _ => None,
                });
                s.pending_crisis()
                    .map(|c| (c.world, Some(c.link)))
                    .or(mission)
            })
        };
        if let Some((id, link)) = focus {
            let cursor = link
                .and_then(|link| {
                    session
                        .sim()
                        .graph()
                        .incident_links(id)
                        .unwrap()
                        .iter()
                        .position(|&i| i == link)
                })
                .unwrap_or(0);
            session.selected = id;
            session.edge_cursor = cursor;
            session.view = if archive { 5 } else { 7 };
            deck.nav
                .focus(session.sim().graph().universes()[id].position);
        }
    }
    if session.replay.is_some() {
        return;
    }
    let selected_kind = incursion::InstallationKind::ALL[session.installation_cursor];
    let action = if session.view == 9
        && (pressed(KeyCode::KeyB) || pressed(KeyCode::KeyU) || pressed(KeyCode::KeyX))
    {
        let mission = if pressed(KeyCode::KeyB) {
            incursion::ExplorationMission::Scout
        } else if pressed(KeyCode::KeyU) {
            incursion::ExplorationMission::Colonise
        } else {
            incursion::ExplorationMission::Excavate
        };
        Some(Intervention::Explore(
            session.selected,
            session.signal_cursor % session.sim().exploration().map_or(1, |e| e.signals().len()),
            mission,
        ))
    } else if session.view == 8 && pressed(KeyCode::KeyB) {
        Some(Intervention::Build(session.selected, selected_kind))
    } else if session.view == 8 && pressed(KeyCode::KeyU) {
        Some(Intervention::Upgrade(session.selected, selected_kind))
    } else if session.view == 8 && pressed(KeyCode::KeyH) {
        Some(Intervention::RepairInstallation(
            session.selected,
            selected_kind,
        ))
    } else if session.view == 8 && pressed(KeyCode::KeyX) {
        Some(Intervention::CancelConstruction(
            session.selected,
            selected_kind,
        ))
    } else if pressed(KeyCode::KeyZ) {
        if session.running || session.view != 4 {
            session.message = "Pause and open Intelligence to apply advice.".into();
            return;
        }
        match incursion::advisor::advise(session.sim()) {
            Some(r) => Some(r.action),
            None => {
                session.message = "No beneficial eligible intervention predicted.".into();
                None
            }
        }
    } else if pressed(KeyCode::KeyL) || pressed(KeyCode::KeyK) {
        let choice = if pressed(KeyCode::KeyL) {
            CrisisChoice::Protect
        } else {
            CrisisChoice::Exploit
        };
        if session.view == 5 {
            session
                .sim()
                .chronicle()
                .and_then(|c| c.pending())
                .map(|i| Intervention::ResolveIncident(i.id, choice))
        } else {
            session
                .sim()
                .story()
                .and_then(|s| s.pending_crisis())
                .map(|c| Intervention::ResolveCrisis(c.id, choice))
        }
    } else if pressed(KeyCode::KeyC) {
        Some(Intervention::Recruit(session.selected))
    } else if pressed(KeyCode::KeyV) {
        let units = session
            .sim()
            .warfare()
            .map_or(0, |w| w.territories()[session.selected].garrison / 2);
        Some(Intervention::Deploy(
            session.selected,
            session.target_link(),
            units,
        ))
    } else if pressed(KeyCode::Digit1) || pressed(KeyCode::Digit2) || pressed(KeyCode::Digit3) {
        let stance = if pressed(KeyCode::Digit1) {
            Stance::Peace
        } else if pressed(KeyCode::Digit2) {
            Stance::Alliance
        } else {
            Stance::War
        };
        session
            .sim()
            .warfare()
            .and_then(|w| w.territories()[session.selected].owner)
            .map(|f| Intervention::Diplomacy(f, stance))
    } else if pressed(KeyCode::KeyB) {
        Some(Intervention::Branch(session.selected))
    } else if pressed(KeyCode::KeyJ) {
        Some(Intervention::Merge(session.selected, session.target_link()))
    } else if pressed(KeyCode::KeyH) {
        Some(Intervention::PurgeEntropy(session.selected))
    } else if pressed(KeyCode::KeyU) {
        Some(Intervention::AutoResearch(session.selected))
    } else if pressed(KeyCode::KeyP) {
        Some(Intervention::DirectResearch(
            session.selected,
            Technology::ALL[session.tech_cursor],
        ))
    } else if pressed(KeyCode::KeyG) {
        Some(Intervention::FundResearch(session.selected))
    } else if pressed(KeyCode::KeyX) {
        Some(Intervention::LaunchExpedition(
            session.selected,
            session.target_link(),
        ))
    } else if pressed(KeyCode::KeyA) {
        Some(Intervention::Aid(session.selected))
    } else if pressed(KeyCode::KeyM) {
        Some(Intervention::Mediate(session.target_link()))
    } else if pressed(KeyCode::KeyS) {
        Some(Intervention::Stabilise(session.selected))
    } else if pressed(KeyCode::KeyD) {
        Some(Intervention::Separate(session.target_link()))
    } else {
        None
    };
    if let Some(action) = action {
        session.message = match session.campaign.intervene(action) {
            Ok(()) => "Intervention successful.".into(),
            Err(error) => format!("Rejected: {error:?}"),
        };
    }
    if pressed(KeyCode::KeyN) && !session.running {
        session.campaign.step();
    }
}

fn advance(time: Res<Time>, mut session: ResMut<Session>, deck: Res<deck::Deck>) {
    if deck.menu || !session.running {
        return;
    }
    let duration = std::time::Duration::from_secs_f32(deck.tick_seconds());
    if session.timer.duration() != duration {
        session.timer.set_duration(duration);
    }
    session.timer.tick(time.delta());
    let elapsed = session.timer.times_finished_this_tick();
    for _ in 0..elapsed {
        session.campaign.step();
    }
    if session.sim().living() == 0 || session.sim().campaign_finished() {
        session.running = false;
        session.message = "Campaign concluded. Press R to restart.".into();
    }
}
// Automatic saves never touch manual slots and never serialize a replay.
fn autosave(
    mut session: ResMut<Session>,
    deck: Res<deck::Deck>,
    mut last: Local<Option<(u64, u64, bool)>>,
) {
    if !deck.autosave || deck.menu || session.replay.is_some() {
        return;
    }
    let tick = session.campaign.simulation().tick();
    let finished = session.sim().campaign_finished();
    let key = (session.revision, tick / 10, finished);
    if tick == 0 || (tick < 10 && !finished) || *last == Some(key) {
        return;
    }
    *last = Some(key);
    if let Err(e) = deck
        .store
        .save(incursion::save_store::Slot::Auto, &session.campaign)
    {
        session.message = format!("Autosave failed: {e}");
    }
}
#[derive(PartialEq, Eq)]
struct RedrawKey {
    revision: u64,
    tick: u64,
    decisions: usize,
    selected: usize,
    link: usize,
    view: usize,
    tech: usize,
    running: bool,
    hovered: Option<incursion::presentation::MapHit>,
    message: String,
}
fn redraw(
    session: Res<Session>,
    mut intel_cache: Local<Option<((u64, u64, usize), IntelReport)>>,
    mut advice_cache: Local<
        Option<(
            (u64, u64, usize),
            Option<incursion::advisor::Recommendation>,
        )>,
    >,
    mut last: Local<Option<RedrawKey>>,
    mut nodes: Query<(&Reality, &mut Sprite), Without<Connection>>,
    mut connections: Query<(&Connection, &mut Sprite), Without<Reality>>,
    deck: Res<deck::Deck>,
    mut labels: Query<(&RealityLabel, &mut TextColor, &mut Text2d)>,
    mut hud: Query<&mut Text2d, (With<Hud>, Without<RealityLabel>)>,
) {
    let graph = session.sim().graph();
    let edge_idx = session.target_link();
    let key = (
        session.revision,
        session.sim().tick(),
        session.campaign.decisions().len(),
    );
    let redraw_key = RedrawKey {
        revision: key.0,
        tick: key.1,
        decisions: key.2,
        selected: session.selected,
        link: edge_idx,
        view: session.view,
        tech: session.tech_cursor,
        running: session.running,
        hovered: deck.hovered,
        message: session.message.clone(),
    };
    if last.as_ref() == Some(&redraw_key) {
        return;
    }
    *last = Some(redraw_key);
    if session.view == 4 && intel_cache.as_ref().is_none_or(|(old, _)| *old != key) {
        *intel_cache = Some((key, IntelReport::forecast(session.sim(), 8)));
    }
    if session.view == 4
        && !session.running
        && session.replay.is_none()
        && advice_cache.as_ref().is_none_or(|(old, _)| *old != key)
    {
        *advice_cache = Some((key, incursion::advisor::advise(session.sim())));
    }
    let ancestry = if session.view == 5 {
        session
            .sim()
            .timeline()
            .unwrap()
            .ancestry(session.selected)
            .unwrap()
    } else {
        Vec::new()
    };
    for (node, mut sprite) in &mut nodes {
        let u = &graph.universes()[node.0];
        let ratio = f32::from(u.stability) / 1000.0;
        let merged = session
            .sim()
            .timeline()
            .is_some_and(|t| matches!(t.records()[u.id].fate, Fate::Merged { .. }));
        sprite.color = if merged {
            Color::srgb(0.35, 0.24, 0.48)
        } else if u.collapsed {
            Color::srgb(0.21, 0.22, 0.26)
        } else {
            Color::srgb(1.0 - ratio * 0.7, 0.23 + ratio * 0.6, 0.3 + ratio * 0.6)
        };
        if session.view == 4
            && intel_cache
                .as_ref()
                .unwrap()
                .1
                .realities
                .iter()
                .any(|r| r.id == node.0 && r.collapse_tick.is_some())
        {
            sprite.color = Color::srgb(1.0, 0.12, 0.26);
        }
        if session.view == 6 {
            if let Some(w) = session.sim().warfare() {
                sprite.color = match w.territories()[node.0].owner {
                    Some(f) => faction_color(f),
                    None => Color::srgb(0.22, 0.24, 0.29),
                };
            }
        }
        if session.view == 7
            && session
                .sim()
                .story()
                .and_then(|s| s.pending_crisis())
                .is_some_and(|c| c.world == node.0)
        {
            sprite.color = Color::srgb(1.0, 0.24, 0.6);
        }
        if session.view == 5 && !u.collapsed {
            if let Some(c) = session.sim().chronicle() {
                use incursion::Culture::*;
                sprite.color = match c.identities()[node.0].culture {
                    Assembly => Color::srgb(0.3, 0.85, 0.9),
                    Exchange => Color::srgb(0.95, 0.7, 0.25),
                    Enclave => Color::srgb(0.72, 0.46, 0.95),
                    Observatory => Color::srgb(0.38, 0.9, 0.51),
                };
            }
        }
        if session.view == 5 && ancestry.contains(&node.0) && !u.collapsed {
            sprite.color = Color::srgb(0.65, 0.45, 1.0);
        }
        if session.view == 8 && !u.collapsed {
            if let Some(i) = session.sim().infrastructure() {
                let site = &i.sites()[u.id];
                sprite.color = if !site.queue().is_empty() {
                    Color::srgb(1., 0.75, 0.25)
                } else if incursion::InstallationKind::ALL
                    .iter()
                    .any(|&k| i.level(u.id, k) > 0)
                {
                    Color::srgb(0.25, 0.9, 0.7)
                } else if incursion::InstallationKind::ALL
                    .iter()
                    .any(|&k| site.installation(k).is_some())
                {
                    Color::srgb(0.8, 0.35, 0.4)
                } else {
                    Color::srgb(0.35, 0.48, 0.65)
                };
            }
        }
        sprite.custom_size = Some(Vec2::splat(if node.0 == session.selected {
            37.0
        } else {
            28.0
        }));
    }
    for (label, mut color, mut text) in &mut labels {
        let name = if label.0 == session.selected
            || deck.hovered == Some(incursion::presentation::MapHit::World(label.0))
        {
            format!("{:02} · {}", label.0, graph.universes()[label.0].name)
        } else {
            format!("{:02}", label.0)
        };
        if text.0 != name {
            text.0 = name;
        }

        color.0 = if label.0 == session.selected {
            Color::srgb(1.0, 0.9, 0.45)
        } else {
            Color::srgb(0.78, 0.88, 0.96)
        };
    }
    for (connection, mut sprite) in &mut connections {
        let l = &graph.links()[connection.0];
        sprite.color = if l.separated
            || graph.universes()[l.a].collapsed
            || graph.universes()[l.b].collapsed
        {
            Color::srgb(0.10, 0.13, 0.17)
        } else if connection.0 == edge_idx {
            Color::srgb(0.99, 0.85, 0.4)
        } else {
            match l.stage() {
                Stage::Quiet => Color::srgb(0.12, 0.24, 0.34),
                Stage::Anomaly => Color::srgb(0.23, 0.65, 0.75),
                Stage::Contact => Color::srgb(0.9, 0.65, 0.25),
                Stage::Convergence => Color::srgb(1.0, 0.35, 0.2),
                Stage::Critical => Color::srgb(1.0, 0.13, 0.27),
            }
        };
        let transit = session.view == 6
            && session
                .sim()
                .warfare()
                .is_some_and(|w| w.fleets().iter().any(|f| f.link == connection.0));
        if transit && connection.0 != edge_idx {
            sprite.color = Color::srgb(0.8, 0.9, 1.0);
        }
        let corridor = session.view == 8
            && session.sim().infrastructure().is_some_and(|i| {
                i.route_capacity(
                    graph,
                    session.sim().civilisations().unwrap(),
                    session.sim().warfare(),
                    connection.0,
                ) > 0
            });
        if corridor && connection.0 != edge_idx {
            sprite.color = Color::srgb(0.2, 0.95, 0.75);
        }
        let incident = session.view == 5
            && session
                .sim()
                .chronicle()
                .and_then(|c| c.pending())
                .is_some_and(|i| i.link == connection.0);
        if incident {
            sprite.color = Color::srgb(1., 0.3, 0.75);
        }
        if let Some(size) = &mut sprite.custom_size {
            size.y = if connection.0 == edge_idx || transit || incident || corridor {
                4.0
            } else {
                2.0
            };
        }
    }
    let u = &graph.universes()[session.selected];
    let l = &graph.links()[edge_idx];
    let status = if session.replay.is_some() {
        "REPLAY"
    } else if session.sim().campaign_finished() {
        "CONCLUDED"
    } else if session.running {
        "RUNNING"
    } else {
        "PAUSED"
    };
    let latest = session
        .sim()
        .events()
        .back()
        .map(|e| match e {
            incursion::Event::Story(e) => format!("{e:?}"),
            incursion::Event::Chronicle(e) => format!("{e:?}"),
            incursion::Event::Infrastructure(e) => format!("{e:?}"),
            incursion::Event::Exploration(e) => format!("{e:?}"),
            incursion::Event::War(e) => match e {
                incursion::WarEvent::Battle {
                    universe, winner, ..
                } => format!("Battle #{universe}: faction {winner}"),
                incursion::WarEvent::Treaty { a, b, stance } => {
                    format!("Treaty {a}-{b}: {stance:?}")
                }
                incursion::WarEvent::Launched {
                    fleet, from, to, ..
                } => format!("Fleet {fleet}: {from} -> {to}"),
                incursion::WarEvent::FleetEnded { fleet, result, .. } => {
                    format!("Fleet {fleet}: {result:?}")
                }
                incursion::WarEvent::Recruited {
                    universe, units, ..
                } => format!("#{universe}: {units} units commissioned"),
                incursion::WarEvent::Inherited { universe, .. } => {
                    format!("#{universe}: faction inherited")
                }
                incursion::WarEvent::Retired { universe, .. } => {
                    format!("#{universe}: garrison retired")
                }
            },
            incursion::Event::Collapsed { universe, wave } => {
                format!("Reality {universe} lost / wave {wave}")
            }
            incursion::Event::Shock { from, to, damage } => {
                format!("Shock {from}->{to}: -{damage}")
            }
            incursion::Event::StageChanged { link, to, .. } => format!("Link {link}: {to:?}"),
            incursion::Event::Stabilised { universe } => format!("Reality {universe} stabilised"),
            incursion::Event::Separated { link } => format!("Link {link} separated"),
            incursion::Event::Timeline(e) => match e {
                TimelineEvent::Branched { parent, child, .. } => {
                    format!("Branch {parent} -> {child}")
                }
                TimelineEvent::Merged { source, into, .. } => format!("Merge {source} -> {into}"),
                TimelineEvent::Crisis {
                    link,
                    pressure_added,
                    ..
                } => format!("Crisis {link}: +{pressure_added}"),
                TimelineEvent::EpochChanged { to, .. } => format!("Epoch: {to:?}"),
                TimelineEvent::Scarred { universe, scar } => format!("{universe}: scar {scar}"),
                TimelineEvent::Purged {
                    entropy_removed, ..
                } => format!("Entropy -{entropy_removed}"),
                TimelineEvent::Finished { result, .. } => format!("{result:?}"),
            },
            incursion::Event::Research(e) => match e {
                ResearchEvent::Discovered {
                    universe,
                    technology,
                } => format!("{universe}: {}", technology.name()),
                ResearchEvent::Directed {
                    universe,
                    technology,
                } => format!("{universe}: plan {}", technology.name()),
                ResearchEvent::Automatic { universe } => format!("{universe}: autonomous research"),
                ResearchEvent::Grant { universe, points } => {
                    format!("{universe}: +{points} insight")
                }
                ResearchEvent::Launched { universe, link, .. } => {
                    format!("{universe}: survey link {link}")
                }
                ResearchEvent::Returned { link, outcome, .. } => {
                    format!("Survey {link}: {outcome:?}")
                }
            },
            incursion::Event::Civil(e) => match e {
                CivilEvent::Shortage { universe, missing } => {
                    format!("{universe}: shortage {missing}")
                }
                CivilEvent::LocalRepair { universe, restored } => {
                    format!("{universe}: repair +{restored}")
                }
                CivilEvent::RelationChanged { link, relation } => {
                    format!("Link {link}: {relation:?}")
                }
                CivilEvent::Trade {
                    from, to, supplies, ..
                } => format!("Trade {from}->{to}: {supplies}"),
                CivilEvent::JointRepair { link, reduced } => {
                    format!("Joint repair {link}: -{reduced}")
                }
                CivilEvent::Evacuation { from, to, millions } => {
                    format!("{from}->{to}: {millions}M moved")
                }
                CivilEvent::Aid { universe, supplies } => format!("Aid {universe}: +{supplies}"),
                CivilEvent::Mediation { link, trust } => format!("Link {link}: trust {trust}"),
            },
        })
        .unwrap_or_else(|| "No events recorded".into());
    for mut text in &mut hud {
        if session.view == 9 {
            if let Some(e) = session.sim().exploration() {
                let signal = &e.signals()[session.signal_cursor % e.signals().len()];
                let survey = signal
                    .survey()
                    .map(|s| {
                        format!(
                            "Coordinates {:?} / phase {}\nHazard {} / {:?} cache",
                            s.position, s.phase, s.hazard, s.cache
                        )
                    })
                    .unwrap_or("Uncharted: scout to reveal".into());
                let ledger = e.ledger();
                let list = e
                    .signals()
                    .iter()
                    .map(|s| {
                        format!(
                            "{} #{} / {}",
                            if s.id == signal.id { ">" } else { " " },
                            s.id,
                            match s.state {
                                incursion::SignalState::Fleet {
                                    mission,
                                    origin,
                                    due,
                                } => format!("{mission:?} #{origin} T{due}"),
                                incursion::SignalState::Integrated { world } =>
                                    format!("Settled #{world}"),
                                incursion::SignalState::Recovered { world } =>
                                    format!("Recovered #{world}"),
                                state => format!("{state:?}"),
                            }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                **text = format!("EXPLORATION / {status}\nOrigin #{} / Energy {} / Supplies {}\n\nSIGNAL #{} / sector {} / strength {}\n{}\n\nScout 16E / Colonise 38E / Excavate 20E\nEach consumes 90 supplies\n\n{}\n\nSurveyed {} / Settled {} / Recovered {}\nLost fleets {} / {}\n\n{}",session.selected,session.sim().energy(),session.sim().civilisations().unwrap().societies()[session.selected].supplies,signal.id,signal.bearing,signal.strength,survey,list,ledger.surveyed,ledger.integrated,ledger.recovered,ledger.lost,ledger.launched,session.message);
            } else {
                **text = "EXPLORATION\n\nStart a campaign using the Exploration ruleset.".into();
            }
            continue;
        }
        if session.view == 8 {
            if let Some(i) = session.sim().infrastructure() {
                let site = &i.sites()[u.id];
                let society = &session.sim().civilisations().unwrap().societies()[u.id];
                let kind = incursion::InstallationKind::ALL[session.installation_cursor];
                let mut slots = String::new();
                for k in incursion::InstallationKind::ALL {
                    let state = site.installation(k).map_or("Empty".into(), |p| {
                        format!(
                            "L{} / {}HP / {}",
                            p.level,
                            p.integrity,
                            if p.integrity == 0 {
                                "Destroyed"
                            } else if p.powered {
                                "Online"
                            } else {
                                "Offline"
                            }
                        )
                    });
                    slots.push_str(&format!(
                        "{} {}: {}\n",
                        if k == kind { ">" } else { " " },
                        k.name(),
                        state
                    ));
                }
                let queue = site
                    .queue()
                    .iter()
                    .map(|p| {
                        format!(
                            "{} L{} / {} ticks",
                            p.kind.name(),
                            p.target_level,
                            p.remaining
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let upgrade = site.installation(kind).is_some_and(|p| p.integrity > 0);
                let research = session.sim().research().unwrap();
                let quote = match i.quote(graph, research, u.id, kind, upgrade) {
                    Ok((level, c)) => format!(
                        "L{level}: {}E / {} supplies / {} credits\n{} construction ticks",
                        c.energy, c.supplies, c.credits, c.ticks
                    ),
                    Err(e) => format!("Unavailable: {e:?}"),
                };
                let repair = incursion::Infrastructure::repair_cost();
                **text=format!("INFRASTRUCTURE / {status}\n\n{} / #{}\nEnergy {} / Supplies {} / Credits {}\n\nINSTALLATIONS\n{}\nSELECTED / {}\n{}\n{}\nUpgrade requires {}\nRepair: {}E / {}S / {}C\n\nCONSTRUCTION QUEUE ({}/2)\n{}\n\nDelivered {} supplies / Built {}\nDestroyed {} / Upkeep {} credits\nRoute {} max throughput: {} / tick\n\n{}",u.name,u.id,session.sim().energy(),society.supplies,society.credits,slots,kind.name(),kind.description(),quote,kind.prerequisite().name(),repair.energy,repair.supplies,repair.credits,site.queue().len(),if queue.is_empty() {"Empty"} else {&queue},i.ledger().delivered,i.ledger().completed,i.ledger().destroyed,i.ledger().upkeep_credits,edge_idx,i.route_capacity(graph,session.sim().civilisations().unwrap(),session.sim().warfare(),edge_idx),session.message);
            } else {
                **text = "INFRASTRUCTURE\n\nSelect the Infrastructure ruleset for a new campaign."
                    .into();
            }
            continue;
        }
        if session.view == 7 && session.sim().campaign_finished() && session.replay.is_none() {
            let summary = incursion::audit::CampaignSummary::from_campaign(&session.campaign);
            let achievements = summary.achievements();
            **text = format!("CAMPAIGN SUMMARY / {}\n\n{:?} / TICK {}\n\nPOPULATION\n{} / {} million ({:.2}%)\nLost: {} million\n\nRealities: {}\nEntropy: {}\nCritical links: {}\nMissions: {}\nBattles: {}\nCommands: {}\n\nACCOMPLISHMENTS\n{}\n\n{}",
                session.campaign.scenario().name(), summary.status, summary.tick, summary.survivors, summary.initial_population, summary.survival_basis_points() as f64 / 100., summary.lost, summary.living, summary.entropy, summary.critical, summary.missions, summary.battles, summary.commands,
                if achievements.is_empty() {"None this campaign".into()} else {achievements.join("\n")}, session.message);
            continue;
        }
        if session.view == 7 {
            if let Some(s) = session.sim().story() {
                let mission = s
                    .active_mission()
                    .map(|m| {
                        format!(
                            "#{} {}\n{}\n{} / Due {} / I focus",
                            m.id,
                            s.scenario().chapter(m.id),
                            m.goal,
                            m.goal.progress(session.sim()),
                            m.deadline
                        )
                    })
                    .unwrap_or_else(|| "No active mission".into());
                let crisis=s.pending_crisis().map(|c|{let (relief,repair,surge,harm)=c.kind.effects();format!("{}\nReality #{} / link #{} / due {}\nL Protect: {} energy\nP -{} / Stability +{}\nK Exploit: +20 energy\nP +{} / Stability -{}",c.kind.name(),c.world,c.link,c.deadline,c.kind.cost(),relief,repair,surge,harm)}).unwrap_or_else(||"No pending crisis".into());
                let history = s
                    .missions()
                    .iter()
                    .map(|m| format!("#{} {:?}", m.id, m.state))
                    .collect::<Vec<_>>()
                    .join("\n");
                **text=format!("CAMPAIGN / {}\n\n{status} / TICK {} / ENERGY {}\n\nOBJECTIVE / {}/4\n{}\n\nCRISIS\n{}\n\nSolidarity: {:+}\nEnding: {:?}\n\n{}\n\n{}",s.scenario().name(),session.sim().tick(),session.sim().energy(),s.completed(),mission,crisis,s.solidarity(),s.ending(),history,session.message);
            } else {
                **text=format!("CAMPAIGN / SANDBOX\n\n{status} / TICK {}\nNo scripted campaign objectives.\nO cycles scenarios at tick zero.\n{}",session.sim().tick(),session.message);
            }
            continue;
        }
        if session.view == 6 {
            if let Some(w) = session.sim().warfare() {
                let mut summary = String::new();
                for (id, f) in w.factions().iter().enumerate() {
                    summary.push_str(&format!(
                        "#{} {}{}\nTerritory {} | Fleet {} | Funds {}\n",
                        id,
                        f.name,
                        if session.sim().chronicle().is_some() {
                            format!(" / {}", incursion::FactionPersonality::for_id(id).name())
                        } else {
                            String::new()
                        },
                        w.controlled(id),
                        w.strength(id),
                        f.treasury
                    ));
                }
                let world = w.territories()[u.id];
                let owner = world.owner.map_or("Archived", |f| w.factions()[f].name);
                let relation = world
                    .owner
                    .filter(|&f| f != AUTHORITY)
                    .map(|f| format!("{:?}", w.pact(AUTHORITY, f).unwrap().stance))
                    .unwrap_or_else(|| "—".into());
                let incoming = w.fleets().iter().filter(|v| v.to == u.id).count();
                let link_fleet = w
                    .fleets()
                    .iter()
                    .find(|v| v.link == edge_idx)
                    .map(|v| {
                        format!(
                            "Fleet {}: {} -> {} / {} units\nETA {} ticks",
                            v.id,
                            v.from,
                            v.to,
                            v.units,
                            v.arrives.saturating_sub(session.sim().tick())
                        )
                    })
                    .unwrap_or_else(|| "No fleet in transit".into());
                **text=format!("WAR ROOM\n\n{status} / TICK {} / ENERGY {}\nBattles {} | Captures {}\n\n{}\nREALITY #{} / {}\nOwner: {}\nGarrison: {} | Incoming: {}\nAuthority treaty: {}\n\nLINK {} <-> {}\n{}\n\n{}",session.sim().tick(),session.sim().energy(),w.battles(),w.captures(),summary,u.id,u.name,owner,world.garrison,incoming,relation,l.a,l.b,link_fleet,session.message);
            } else {
                **text = "WAR ROOM\n\nWarfare disabled in this campaign.".into();
            }
            continue;
        }
        if session.view == 4 {
            let r = &intel_cache.as_ref().unwrap().1;
            let mut risks = String::new();
            for risk in r.realities.iter().take(4) {
                risks.push_str(&format!(
                    "#{:02} {} -> {} | P{}\n",
                    risk.id, risk.stability, risk.minimum_stability, risk.max_pressure
                ));
                if let Some(tick) = risk.collapse_tick {
                    risks.push_str(&format!("    Collapse at tick {tick}\n"));
                }
            }
            if let Some(w) = &r.warfare {
                risks.push_str(&format!(
                    "\nWar: {} battles / {} captures / territory {:+}\n",
                    w.additional_battles, w.additional_captures, w.authority_territory_delta
                ));
            }
            let advice = if session.replay.is_some() {
                "Replay is read-only.".into()
            } else if session.running {
                "Pause to calculate command advice.".into()
            } else if let Some(suggestion) = advice_cache.as_ref().and_then(|(_, r)| r.as_ref()) {
                format!("{}\n{} / net energy {:+}\nLoss forecast: {}M -> {}M\nEntropy: {} -> {} / Critical: {} -> {}\nZ / Apply advice to commit",suggestion.label,suggestion.reason,-suggestion.energy_delta,suggestion.baseline.losses,suggestion.projected.losses,suggestion.baseline.entropy,suggestion.projected.entropy,suggestion.baseline.critical_links,suggestion.projected.critical_links)
            } else {
                "No eligible beneficial command predicted.\nAdvance or choose your own intervention.".into()
            };
            **text = format!("INTELLIGENCE / {}\n\n{status} / TICK {}\nForecast through tick {} (no action)\nProjected losses: {}M\nProjected entropy: {:?}\n\nRISKS / Stability -> minimum | pressure\n{}\nCOMMAND ADVICE (8 ticks)\n{}\n\n{}",session.campaign.difficulty().name(),r.tick,r.projected_tick,r.projected_loss,r.projected_entropy,risks,advice,session.message);
            continue;
        }
        if session.view == 5 {
            let t = session.sim().timeline().unwrap();
            let chain = |ids: Vec<usize>| {
                ids.iter()
                    .map(|id| format!("#{id:02}"))
                    .collect::<Vec<_>>()
                    .chunks(5)
                    .map(|chunk| chunk.join(" > "))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let lineage = &t.records()[u.id];
            if let Some(c) = session.sim().chronicle() {
                let identity = &c.identities()[u.id];
                let brief_chain = |ids: Vec<usize>| {
                    if ids.is_empty() {
                        return "—".into();
                    }
                    let len = ids.len();
                    let summary = ids
                        .into_iter()
                        .take(5)
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(" > ");
                    if len > 5 {
                        format!("{summary} +{} more", len - 5)
                    } else {
                        summary
                    }
                };
                let affinity = identity
                    .culture
                    .affinity()
                    .iter()
                    .map(|t| t.name())
                    .collect::<Vec<_>>()
                    .join(" / ");
                let pending = c.pending().map_or("No open incident.".into(), |i| {
                    let (relief,surge,down,up) = i.kind.effects();
                    format!("#{} {} / link #{} / due {}\n{}\nProtect {}E: -{} / -{}/tick\nExploit +20E: +{} / +{}/tick\n8 ticks of aftermath (I to focus)\n{}", i.id,i.kind.name(),i.link,i.deadline,i.kind.dilemma(),i.kind.cost(),relief,down,surge,up,i.kind.extra_effects())
                });
                let history = c
                    .incidents()
                    .iter()
                    .rev()
                    .take(3)
                    .map(|i| {
                        format!(
                            "#{} {}: {}",
                            i.id,
                            i.kind.name(),
                            match i.state {
                                incursion::IncidentState::Pending => "Pending",
                                incursion::IncidentState::Protected { .. } => "Protected",
                                incursion::IncidentState::Exploited { .. } => "Exploited",
                                incursion::IncidentState::Expired { .. } => "Expired",
                                incursion::IncidentState::LostRoute { .. } => "Route lost",
                                incursion::IncidentState::CampaignEnded { .. } => "Campaign ended",
                            }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                **text = format!("UNIVERSE ARCHIVE / {status}\n\n{} / #{}\n{} / Cycle {}\n{}\nAffinity (+2 research/tick): {}\n{} {}/36\n{}\nBorn {} / {:?}\nAncestry: {}\nChildren: {}\nSuccessors: {}\n\nINCIDENT\n{}\n\nRECENT CHRONICLE\n{}\n\n{}", identity.name,u.id,identity.culture.name(),identity.founding_cycle,identity.culture.history(),affinity,identity.culture.specialisation(),identity.specialisation_progress,identity.culture.specialisation_effect(),lineage.born,lineage.fate,brief_chain(t.ancestry(u.id).unwrap()),brief_chain(t.children(u.id).unwrap()),brief_chain(t.successor_chain(u.id).unwrap()),pending,history,session.message);
                continue;
            }
            **text = format!("REALITY GENEALOGY\n\n{status} / TICK {}\n{} / #{}\nBorn tick {}\nFate: {:?}\n\nOrigin ancestry\n{}\n\nDirect branches\n{}\n\nMerge successors\n{}\n\n{}\n{}",session.sim().tick(),u.name,u.id,lineage.born,lineage.fate,chain(t.ancestry(u.id).unwrap()),chain(t.children(u.id).unwrap()),chain(t.successor_chain(u.id).unwrap()),latest,session.message);
            continue;
        }
        if session.view == 3 {
            let t = session.sim().timeline().expect("campaign");
            let lineage = &t.records()[u.id];
            let fate = match lineage.fate {
                Fate::Active => "Active".into(),
                Fate::Collapsed { tick } => format!("Collapsed at {tick}"),
                Fate::Merged { into, tick } => format!("Merged into {into} at {tick}"),
            };
            let survivors = t.survivor_population(graph);
            let percent = survivors * 100 / t.initial_population();
            let branch = t
                .branch_eligibility(graph, u.id, session.sim().tick())
                .map(|_| "Available".to_string())
                .unwrap_or_else(|e| format!("{e:?}"));
            let merge = t
                .merge_eligibility(
                    graph,
                    session.sim().civilisations().unwrap(),
                    session.sim().research().unwrap(),
                    u.id,
                    edge_idx,
                )
                .map(|id| format!("Absorb {id}"))
                .unwrap_or_else(|e| format!("{e:?}"));
            **text=format!("TIMELINE COMMAND\n\n{status} / TICK {} / {}\nEnergy: {} / 150\n{:?} / Entropy {} / 1000\n\nCAMPAIGN OBJECTIVES\nPopulation: {percent}% / {}% minimum\nCritical links: {} / {} max\nEntropy: {} / {} max\nOutcome: {:?}\n\nBranches: {} / 12\nMergers: {}\nCrises: {}\n\n{} / {}\nBorn: {} | Parent: {}\nScar: {} / 200\nPopulation: {}M\n\nBranch: {}\nMerge: {}\n\n{}\n{}",
            session.sim().tick(),incursion::CAMPAIGN_TICKS,session.sim().energy(),t.epoch(),t.entropy(),session.sim().tuning().rules.survival_percent,t.critical_links(graph),session.sim().tuning().rules.critical_limit,t.entropy(),session.sim().tuning().rules.entropy_limit,t.status(),t.branches(),t.mergers(),t.crises(),u.name,fate,lineage.born,lineage.parent.map_or("Original".into(),|id|id.to_string()),lineage.scar,u.population_millions,branch,merge,latest,session.message);
            continue;
        }
        if session.view == 2 {
            let r = session.sim().research().expect("research mode");
            let lab = &r.labs()[session.selected];
            let tech = Technology::ALL[session.tech_cursor];
            let mut tree = String::new();
            for t in Technology::ALL {
                let status = if lab.knows(t) {
                    "DONE"
                } else if lab.eligibility(t).is_ok() {
                    "OPEN"
                } else {
                    "LOCK"
                };
                tree.push_str(&format!(
                    "{} {} | {}/{} {status}\n",
                    if t == tech { ">" } else { " " },
                    t.name(),
                    lab.progress(t),
                    t.cost()
                ));
            }
            let survey = &r.surveys()[edge_idx];
            let mission = if let Some(m) = &survey.active {
                format!(
                    "In flight: {} ticks / from {}",
                    m.arrives.saturating_sub(session.sim().tick()),
                    m.origin
                )
            } else if survey.discovered_relic {
                "Relic recovered".into()
            } else if survey.surveyed {
                "Survey complete".into()
            } else if survey.last_outcome == Some(ExpeditionOutcome::Cancelled) {
                "Survey cancelled".into()
            } else {
                format!(
                    "Attempts: {} / cooldown {}",
                    survey.attempts,
                    survey.cooldown_until.saturating_sub(session.sim().tick())
                )
            };
            let eligibility = lab
                .eligibility(tech)
                .map(|_| "Available".to_string())
                .unwrap_or_else(|e| format!("{e:?}"));
            **text=format!("RESEARCH COMMAND\n\n{status} / TICK {:04}\nEnergy: {} / 150\n{} / {} technologies\nInsight: {} | Relics: {}\nCurrent: {}\n\n{}\nSelected: {}\n{}\n\nLINK {} <-> {}\n{}\nCompleted surveys: {}\nFailed / cancelled: {} / {}\n\n{}\n{}",
                session.sim().tick(),session.sim().energy(),u.name,lab.completed(),lab.insight,lab.relics,
                lab.current.map_or("Auto / idle",Technology::name),tree,tech.name(),eligibility,l.a,l.b,mission,
                r.successful_expeditions(),r.failed_expeditions(),r.cancelled_expeditions(),latest,session.message);
            continue;
        }
        if session.view == 1 {
            let c = session.sim().civilisations().expect("civic mode");
            let society = &c.societies()[session.selected];
            let diplomacy = &c.diplomacy()[edge_idx];
            **text = format!(
                "CIVILISATION TELEMETRY\n\n{status} / TICK {:04}\nEnergy: {} / 150\nAll migrations: {} million\nTotal supplies traded: {}\n\n{} / {:?}\nSupplies: {} / 5000\nCredits: {} / 5000\nCohesion: {} / 1000\nPopulation: {} / {}M\nEvacuated: {}M\nReceived: {}M\nLocal repairs: {}\nShortages: {}\n\nLINK {} <-> {}\n{:?} | Trust: {}\nSupplies traded: {}\nMigrated: {}M\nJoint repairs: {}\n\nLATEST EVENT\n{}\n{}",
                session.sim().tick(), session.sim().energy(), c.total_migrated(), c.total_traded(),
                u.name, society.doctrine, society.supplies, society.credits, society.cohesion,
                u.population_millions, society.capacity_millions, society.evacuated_millions,
                society.received_millions, society.repairs, society.shortages,
                l.a, l.b, diplomacy.relation, diplomacy.trust, diplomacy.traded, diplomacy.migrated,
                diplomacy.joint_repairs, latest, session.message
            );
            continue;
        }
        **text = format!(
            "COMMAND TELEMETRY\n\n{} / TICK {:04}\nEnergy: {} / 150\nRealities: {} / {}\nIncursions: {}\nLost: {} million\n\nSELECTED REALITY\n{}\nStability: {} / 1000\nPhase: {}  Drift: {:+}\nPopulation: {} million\n{}\n\nSELECTED CONNECTION\n{} <-> {}\nCoupling: {} / 1000\nPressure: {} / 1000\n{}\n\nLATEST EVENT\n{}\n\n{}",
            status, session.sim().tick(), session.sim().energy(), session.sim().living(), graph.universes().len(),
            session.sim().active_incursions(), session.sim().lost_millions(), u.name, u.stability,
            u.phase, u.drift, u.population_millions, if session.sim().timeline().is_some_and(|t| matches!(t.records()[u.id].fate,Fate::Merged{..})){"MERGED"}else if u.collapsed {"COLLAPSED"}else{"LIVE"},
            l.a, l.b, l.weight, l.pressure, if l.separated { "SEPARATED".into() } else { format!("{:?}", l.stage()) },
            latest, &session.message
        );
    }
}

#[cfg(test)]
mod client_tests {
    use super::*;
    use bevy::{
        input::mouse::{MouseMotion, MouseWheel},
        window::PrimaryWindow,
    };

    // Exercise the actual update chain without a display or GPU. Rendering and
    // audio device plugins are deliberately absent.
    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Session::new())
            .init_resource::<MapShape>()
            .init_resource::<deck::Deck>()
            .init_resource::<effects::Animation>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_event::<MouseMotion>()
            .add_event::<MouseWheel>()
            .add_systems(Startup, (setup, deck::setup, effects::setup).chain())
            .add_systems(
                Update,
                (
                    deck::mouse_input,
                    input,
                    advance,
                    autosave,
                    sync_map,
                    sync_fleet_markers,
                    redraw,
                    effects::animate_state,
                    effects::layout,
                    deck::refresh,
                )
                    .chain(),
            );
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(1280., 800.).with_scale_factor_override(1.),
                ..default()
            },
            PrimaryWindow,
        ));
        app.update();
        app
    }

    fn click(app: &mut App, x: f32, y: f32) {
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
        windows
            .single_mut(world)
            .set_cursor_position(Some(Vec2::new(x, y)));
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        mouse.release(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
    }

    #[test]
    fn mouse_campaign_launch_actions_replay_and_resume() {
        let mut app = test_app();
        assert!(app.world().resource::<deck::Deck>().menu);
        click(&mut app, 280., 216.); // Academy
        click(&mut app, 660., 384.); // Story
        click(&mut app, 860., 541.); // Launch
        assert!(!app.world().resource::<deck::Deck>().menu);
        assert_eq!(
            app.world().resource::<Session>().campaign.scenario(),
            Scenario::Academy
        );
        assert!(!app.world().resource::<Session>().campaign.warfare_enabled());
        click(&mut app, 90., 708.); // Focus
        click(&mut app, 225., 708.); // Stabilise
        assert_eq!(
            app.world().resource::<Session>().campaign.decisions().len(),
            1
        );
        click(&mut app, 90., 708.); // Focus
        click(&mut app, 355., 708.); // Mediate
        assert_eq!(
            app.world().resource::<Session>().campaign.decisions().len(),
            2
        );
        click(&mut app, 175., 667.); // Step
        assert_eq!(app.world().resource::<Session>().sim().tick(), 1);
        click(&mut app, 475., 667.); // Replay
        assert!(app.world().resource::<Session>().replay.is_some());
        click(&mut app, 225., 708.); // Disabled intervention
        assert_eq!(
            app.world().resource::<Session>().campaign.decisions().len(),
            2
        );
        click(&mut app, 674., 667.); // Live
        assert!(app.world().resource::<Session>().replay.is_none());
        click(&mut app, 1208., 37.); // Menu
        click(&mut app, 280., 281.); // Select another draft
        click(&mut app, 665., 602.); // Resume existing
        let session = app.world().resource::<Session>();
        assert_eq!(session.campaign.scenario(), Scenario::Academy);
        assert_eq!(session.sim().tick(), 1);
        assert!(!session.running);
        let nav = app.world().resource::<deck::Deck>().nav;
        let (world_id, p) = {
            let graph = app.world().resource::<Session>().sim().graph();
            graph
                .universes()
                .iter()
                .filter(|u| u.id != session.selected)
                .find_map(|u| {
                    let p = nav.project(u.position);
                    (incursion::presentation::pick_map(p, nav, graph)
                        == Some(incursion::presentation::MapHit::World(u.id)))
                    .then_some((u.id, p))
                })
                .expect("at least one other visible reality")
        };
        click(&mut app, p.x, p.y);
        assert_eq!(app.world().resource::<Session>().selected, world_id);
        click(&mut app, 700., 619.); // zoom in
        assert!(app.world().resource::<deck::Deck>().nav.zoom > nav.zoom);
        click(&mut app, 778., 619.); // fit map
        assert_eq!(
            app.world().resource::<deck::Deck>().nav,
            incursion::presentation::MapNavigation::default()
        );
    }
    #[test]
    fn managed_slots_settings_autosave_and_explicit_recovery() {
        use incursion::save_store::{SaveStore, Slot, SlotState};
        let mut app = test_app();
        let root =
            std::env::temp_dir().join(format!("incursion-client-v09-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        let store = SaveStore::new(root);
        app.world_mut().resource_mut::<deck::Deck>().store = store.clone();

        click(&mut app, 130., 545.); // speed
        click(&mut app, 280., 545.); // reduced motion
        click(&mut app, 430., 545.); // auto-save
        click(&mut app, 700., 650.); // slot 2
        let deck = app.world().resource::<deck::Deck>();
        assert_eq!(deck.speed, 2);
        assert!(deck.reduced_motion && deck.autosave);
        assert_eq!(deck.slot, Slot::Two);
        click(&mut app, 280., 216.); // Academy
        click(&mut app, 660., 384.); // Story
        click(&mut app, 860., 541.); // launch
        click(&mut app, 275., 667.); // save tick 0
        assert_eq!(store.load(Slot::Two, false).unwrap().simulation().tick(), 0);
        click(&mut app, 175., 667.); // step
        click(&mut app, 275., 667.); // save tick 1, retains previous
        assert_eq!(store.load(Slot::Two, false).unwrap().simulation().tick(), 1);
        assert_eq!(store.load(Slot::Two, true).unwrap().simulation().tick(), 0);
        for _ in 0..9 {
            click(&mut app, 175., 667.);
        }
        assert_eq!(
            store.load(Slot::Auto, false).unwrap().simulation().tick(),
            10
        );
        assert_eq!(store.inspect(Slot::One, false), SlotState::Empty);
        assert_eq!(store.load(Slot::Two, false).unwrap().simulation().tick(), 1);
        click(&mut app, 475., 667.); // replay
        assert!(app.world().resource::<Session>().replay.is_some());
        assert_eq!(
            store.load(Slot::Auto, false).unwrap().simulation().tick(),
            10
        );
        click(&mut app, 1208., 37.); // menu from replay
        click(&mut app, 1040., 650.); // previous
        assert_eq!(app.world().resource::<Session>().sim().tick(), 0);
        assert!(app.world().resource::<Session>().replay.is_none());
        assert!(!app.world().resource::<deck::Deck>().menu);
        assert_eq!(store.load(Slot::Two, false).unwrap().simulation().tick(), 1);
    }
    #[test]
    fn archive_focus_choices_and_replay_are_journalled() {
        let mut app = test_app();
        click(&mut app, 860., 541.);
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.replace_campaign(
                Campaign::with_profile(
                    42,
                    16,
                    Difficulty::Story,
                    false,
                    Scenario::Sandbox,
                    BalanceProfile::Chronicles,
                )
                .unwrap(),
            );
        }
        for _ in 0..12 {
            click(&mut app, 175., 667.);
        }
        let incident = app
            .world()
            .resource::<Session>()
            .sim()
            .chronicle()
            .unwrap()
            .pending()
            .unwrap()
            .clone();
        click(&mut app, 467., 95.); // Archive
        assert_eq!(app.world().resource::<Session>().view, 5);
        click(&mut app, 425., 708.); // Focus incident
        assert_eq!(app.world().resource::<Session>().selected, incident.world);
        assert_eq!(
            app.world().resource::<Session>().target_link(),
            incident.link
        );
        click(&mut app, 585., 708.); // Protect
        let s = app.world().resource::<Session>();
        assert!(matches!(
            s.sim().chronicle().unwrap().incidents()[0].state,
            incursion::IncidentState::Protected { .. }
        ));
        assert_eq!(s.campaign.decisions().len(), 1);
        click(&mut app, 475., 667.); // Replay
        click(&mut app, 745., 708.); // Exploit disabled in replay
        let s = app.world().resource::<Session>();
        assert!(s.replay.is_some());
        assert_eq!(s.campaign.decisions().len(), 1);
    }
    #[test]
    fn infrastructure_build_queue_mouse_and_replay() {
        let mut app = test_app();
        click(&mut app, 860., 541.);
        let id;
        {
            let mut s = app.world_mut().resource_mut::<Session>();
            s.replace_campaign(
                Campaign::with_profile(
                    42,
                    16,
                    Difficulty::Story,
                    false,
                    Scenario::Sandbox,
                    BalanceProfile::Exploration,
                )
                .unwrap(),
            );
            id = s
                .sim()
                .graph()
                .universes()
                .iter()
                .filter(|u| u.stability >= 700 && u.population_millions >= 2000)
                .max_by_key(|u| (u.stability, u.population_millions))
                .unwrap()
                .id;
            s.selected = id;
        }
        click(&mut app, 712., 95.); // Build tab
        assert_eq!(app.world().resource::<Session>().view, 8);
        click(&mut app, 359., 708.); // Build anchor
        assert_eq!(
            app.world()
                .resource::<Session>()
                .sim()
                .infrastructure()
                .unwrap()
                .sites()[id]
                .queue()
                .len(),
            1
        );
        click(&mut app, 226., 708.); // Next installation
        click(&mut app, 359., 708.); // Queue bastion
        assert_eq!(
            app.world()
                .resource::<Session>()
                .sim()
                .infrastructure()
                .unwrap()
                .sites()[id]
                .queue()
                .len(),
            2
        );
        click(&mut app, 755., 708.); // Cancel bastion
        for _ in 0..4 {
            click(&mut app, 175., 667.);
        }
        let s = app.world().resource::<Session>();
        assert_eq!(
            s.sim().infrastructure().unwrap().sites()[id]
                .installation(incursion::InstallationKind::Anchor)
                .unwrap()
                .level,
            1
        );
        assert_eq!(s.campaign.decisions().len(), 3);
        click(&mut app, 475., 667.); // Replay
        click(&mut app, 359., 708.);
        let s = app.world().resource::<Session>();
        assert!(s.replay.is_some());
        assert_eq!(s.campaign.decisions().len(), 3);
    }
    #[test]
    fn exploration_tab_scout_mouse_keyboard_and_replay() {
        let mut app = test_app();
        click(&mut app, 860., 541.);
        {
            let mut s = app.world_mut().resource_mut::<Session>();
            s.replace_campaign(
                Campaign::with_profile(
                    42,
                    16,
                    Difficulty::Story,
                    false,
                    Scenario::Sandbox,
                    BalanceProfile::Exploration,
                )
                .unwrap(),
            );
            s.selected = s
                .sim()
                .graph()
                .universes()
                .iter()
                .filter(|u| {
                    u.stability >= 700
                        && s.sim().civilisations().unwrap().societies()[u.id].supplies >= 90
                })
                .max_by_key(|u| (u.stability, u.population_millions))
                .unwrap()
                .id;
        }
        click(&mut app, 792., 95.);
        assert_eq!(app.world().resource::<Session>().view, 9);
        click(&mut app, 226., 708.);
        assert_eq!(app.world().resource::<Session>().signal_cursor, 1);
        click(&mut app, 67., 708.);
        assert_eq!(app.world().resource::<Session>().signal_cursor, 0);
        click(&mut app, 359., 708.);
        let due = match app
            .world()
            .resource::<Session>()
            .sim()
            .exploration()
            .unwrap()
            .signals()[0]
            .state
        {
            incursion::SignalState::Fleet { due, .. } => due,
            state => panic!("expected fleet, got {state:?}"),
        };
        for _ in 0..due {
            click(&mut app, 175., 667.);
        }
        assert_eq!(
            app.world()
                .resource::<Session>()
                .sim()
                .exploration()
                .unwrap()
                .signals()[0]
                .state,
            incursion::SignalState::Surveyed
        );
        click(&mut app, 520., 708.);
        assert_eq!(
            app.world().resource::<Session>().campaign.decisions().len(),
            2
        );
        click(&mut app, 475., 667.);
        click(&mut app, 359., 708.);
        assert!(app.world().resource::<Session>().replay.is_some());
        assert_eq!(
            app.world().resource::<Session>().campaign.decisions().len(),
            2
        );
    }
    #[test]
    fn alpha_onboarding_advice_and_next_campaign_are_explicit() {
        let mut app = test_app();
        assert_eq!(
            app.world().resource::<deck::Deck>().menu_profile,
            BalanceProfile::Exploration
        );
        click(&mut app, 860., 541.); // launch default Academy
        assert_eq!(
            app.world().resource::<Session>().campaign.balance_profile(),
            BalanceProfile::Exploration
        );
        click(&mut app, 386., 95.); // Intelligence tab
        assert_eq!(app.world().resource::<Session>().view, 4);
        assert_eq!(
            app.world().resource::<Session>().campaign.decisions().len(),
            0
        );
        for _ in 0..3 {
            click(&mut app, 724., 708.);
        } // apply advice
        assert_eq!(
            app.world()
                .resource::<Session>()
                .sim()
                .story()
                .unwrap()
                .completed(),
            3
        );
        for _ in 0..5 {
            click(&mut app, 175., 667.);
        }
        assert_eq!(
            app.world()
                .resource::<Session>()
                .sim()
                .story()
                .unwrap()
                .completed(),
            4
        );
        click(&mut app, 1208., 37.); // menu
        click(&mut app, 395., 596.); // next campaign
        assert_eq!(
            app.world().resource::<deck::Deck>().menu_scenario,
            Scenario::Fracture
        );
        assert_eq!(
            app.world().resource::<Session>().campaign.scenario(),
            Scenario::Academy
        );
        click(&mut app, 860., 541.);
        assert_eq!(
            app.world().resource::<Session>().campaign.scenario(),
            Scenario::Fracture
        );
        assert_eq!(app.world().resource::<Session>().sim().tick(), 0);
    }
}
