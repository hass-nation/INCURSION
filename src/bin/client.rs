use bevy::prelude::*;
use bevy::window::WindowResolution;
use incursion::{
    generate, CivilEvent, ExpeditionOutcome, Intervention, ResearchEvent, Simulation, Stage,
    Technology,
};

const SEED: u64 = 42;
const COUNT: usize = 16;

#[derive(Resource)]
struct Session {
    sim: Simulation,
    selected: usize,
    edge_cursor: usize,
    running: bool,
    timer: Timer,
    message: String,
    view: usize,
    tech_cursor: usize,
}

impl Session {
    fn new() -> Self {
        Self {
            sim: Simulation::with_research(generate(SEED, COUNT).expect("valid campaign settings")),
            selected: 0,
            edge_cursor: 0,
            running: false,
            timer: Timer::from_seconds(0.55, TimerMode::Repeating),
            message: "Campaign ready. Press Space to run.".into(),
            view: 0,
            tech_cursor: 0,
        }
    }
    fn target_link(&self) -> usize {
        let links = self.sim.graph().incident_links(self.selected).unwrap();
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
struct Hud;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.028, 0.043, 0.075)))
        .insert_resource(Session::new())
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "INCURSION // Dimensional Authority".into(),
                resolution: WindowResolution::new(1280.0, 800.0),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup)
        .add_systems(Update, (input, advance, redraw).chain())
        .run();
}

fn location(u: &incursion::Universe) -> Vec2 {
    Vec2::new(
        u.position[0] as f32 * 0.42 - 190.0,
        u.position[1] as f32 * 0.29 + 10.0,
    )
}
fn setup(mut commands: Commands, session: Res<Session>) {
    commands.spawn(Camera2d);
    let graph = session.sim.graph();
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
            Sprite::from_color(Color::WHITE, Vec2::splat(21.0)),
            Transform::from_xyz(p.x, p.y, 2.0)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
        commands.spawn((
            RealityLabel(u.id),
            Text2d::new(format!("{:02}", u.id)),
            TextFont {
                font_size: 13.0,
                ..default()
            },
            TextColor(Color::srgb(0.85, 0.93, 1.0)),
            Transform::from_xyz(p.x, p.y - 24.0, 3.0),
        ));
    }
    commands.spawn((
        Sprite::from_color(Color::srgb(0.055, 0.083, 0.13), Vec2::new(370.0, 690.0)),
        Transform::from_xyz(435.0, 0.0, -1.0),
    ));
    commands.spawn((
        Text2d::new("I N C U R S I O N"),
        TextFont {
            font_size: 28.0,
            ..default()
        },
        TextColor(Color::srgb(0.79, 0.93, 1.0)),
        Transform::from_xyz(-205.0, 345.0, 3.0),
    ));
    commands.spawn((
        Hud,
        Text2d::new(""),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::srgb(0.83, 0.91, 0.98)),
        Transform::from_xyz(435.0, 15.0, 3.0),
    ));
    commands.spawn((
        Text2d::new("Space  Run/Pause     N  Single tick     Left/Right  Reality     Tab  Link\nS  Stabilise (28)     D  Separate (60)     A  Aid (20)     M  Mediate (15)\nF  Change telemetry     Q/E  Select tech     P  Prioritise     U  Auto     G  Grant (24)\nX  Launch survey (30)     R  Restart"),
        TextFont { font_size: 15.0, ..default() },
        TextColor(Color::srgb(0.69, 0.83, 0.9)),
        Transform::from_xyz(-205.0, -344.0, 3.0),
    ));
}

fn input(keys: Res<ButtonInput<KeyCode>>, mut session: ResMut<Session>) {
    if keys.just_pressed(KeyCode::KeyR) {
        *session = Session::new();
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        session.running = !session.running;
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        session.selected = (session.selected + 1) % COUNT;
        session.edge_cursor = 0;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        session.selected = (session.selected + COUNT - 1) % COUNT;
        session.edge_cursor = 0;
    }
    if keys.just_pressed(KeyCode::Tab) {
        let len = session
            .sim
            .graph()
            .incident_links(session.selected)
            .unwrap()
            .len();
        session.edge_cursor = (session.edge_cursor + 1) % len;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        session.view = (session.view + 1) % 3;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        session.tech_cursor =
            (session.tech_cursor + Technology::ALL.len() - 1) % Technology::ALL.len();
    }
    if keys.just_pressed(KeyCode::KeyE) {
        session.tech_cursor = (session.tech_cursor + 1) % Technology::ALL.len();
    }
    let action = if keys.just_pressed(KeyCode::KeyU) {
        Some(Intervention::AutoResearch(session.selected))
    } else if keys.just_pressed(KeyCode::KeyP) {
        Some(Intervention::DirectResearch(
            session.selected,
            Technology::ALL[session.tech_cursor],
        ))
    } else if keys.just_pressed(KeyCode::KeyG) {
        Some(Intervention::FundResearch(session.selected))
    } else if keys.just_pressed(KeyCode::KeyX) {
        Some(Intervention::LaunchExpedition(
            session.selected,
            session.target_link(),
        ))
    } else if keys.just_pressed(KeyCode::KeyA) {
        Some(Intervention::Aid(session.selected))
    } else if keys.just_pressed(KeyCode::KeyM) {
        Some(Intervention::Mediate(session.target_link()))
    } else if keys.just_pressed(KeyCode::KeyS) {
        Some(Intervention::Stabilise(session.selected))
    } else if keys.just_pressed(KeyCode::KeyD) {
        Some(Intervention::Separate(session.target_link()))
    } else {
        None
    };
    if let Some(action) = action {
        session.message = match session.sim.intervene(action) {
            Ok(()) => "Intervention successful.".into(),
            Err(error) => format!("Rejected: {error:?}"),
        };
    }
    if keys.just_pressed(KeyCode::KeyN) && !session.running {
        session.sim.step();
    }
}

fn advance(time: Res<Time>, mut session: ResMut<Session>) {
    if !session.running {
        return;
    }
    session.timer.tick(time.delta());
    let elapsed = session.timer.times_finished_this_tick();
    for _ in 0..elapsed {
        session.sim.step();
    }
    if session.sim.living() == 0 {
        session.running = false;
        session.message = "Campaign lost. Press R to restart.".into();
    }
}
fn redraw(
    session: Res<Session>,
    mut nodes: Query<(&Reality, &mut Sprite), Without<Connection>>,
    mut connections: Query<(&Connection, &mut Sprite), Without<Reality>>,
    mut labels: Query<(&RealityLabel, &mut TextColor)>,
    mut hud: Query<&mut Text2d, (With<Hud>, Without<RealityLabel>)>,
) {
    let graph = session.sim.graph();
    let edge_idx = session.target_link();
    for (node, mut sprite) in &mut nodes {
        let u = &graph.universes()[node.0];
        let ratio = f32::from(u.stability) / 1000.0;
        sprite.color = if u.collapsed {
            Color::srgb(0.21, 0.22, 0.26)
        } else {
            Color::srgb(1.0 - ratio * 0.7, 0.23 + ratio * 0.6, 0.3 + ratio * 0.6)
        };
        sprite.custom_size = Some(Vec2::splat(if node.0 == session.selected {
            32.0
        } else {
            21.0
        }));
    }
    for (label, mut color) in &mut labels {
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
        if let Some(size) = &mut sprite.custom_size {
            size.y = if connection.0 == edge_idx { 4.0 } else { 2.0 };
        }
    }
    let u = &graph.universes()[session.selected];
    let l = &graph.links()[edge_idx];
    let status = if session.running { "RUNNING" } else { "PAUSED" };
    let latest = session
        .sim
        .events()
        .back()
        .map(|e| match e {
            incursion::Event::Collapsed { universe, wave } => {
                format!("Reality {universe} lost / wave {wave}")
            }
            incursion::Event::Shock { from, to, damage } => {
                format!("Shock {from}->{to}: -{damage}")
            }
            incursion::Event::StageChanged { link, to, .. } => format!("Link {link}: {to:?}"),
            incursion::Event::Stabilised { universe } => format!("Reality {universe} stabilised"),
            incursion::Event::Separated { link } => format!("Link {link} separated"),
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
        if session.view == 2 {
            let r = session.sim.research().expect("research mode");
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
                    m.arrives.saturating_sub(session.sim.tick()),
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
                    survey.cooldown_until.saturating_sub(session.sim.tick())
                )
            };
            let eligibility = lab
                .eligibility(tech)
                .map(|_| "Available".to_string())
                .unwrap_or_else(|e| format!("{e:?}"));
            **text=format!("RESEARCH COMMAND\n\n{status} / TICK {:04}\nEnergy: {} / 150\n{} / {} technologies\nInsight: {} | Relics: {}\nCurrent: {}\n\n{}\nSelected: {}\n{}\n\nLINK {} <-> {}\n{}\nCompleted surveys: {}\nFailed / cancelled: {} / {}\n\n{}\n{}",
                session.sim.tick(),session.sim.energy(),u.name,lab.completed(),lab.insight,lab.relics,
                lab.current.map_or("Auto / idle",Technology::name),tree,tech.name(),eligibility,l.a,l.b,mission,
                r.successful_expeditions(),r.failed_expeditions(),r.cancelled_expeditions(),latest,session.message);
            continue;
        }
        if session.view == 1 {
            let c = session.sim.civilisations().expect("civic mode");
            let society = &c.societies()[session.selected];
            let diplomacy = &c.diplomacy()[edge_idx];
            **text = format!(
                "CIVILISATION TELEMETRY\n\n{status} / TICK {:04}\nEnergy: {} / 150\nAll migrations: {} million\nTotal supplies traded: {}\n\n{} / {:?}\nSupplies: {} / 5000\nCredits: {} / 5000\nCohesion: {} / 1000\nPopulation: {} / {}M\nEvacuated: {}M\nReceived: {}M\nLocal repairs: {}\nShortages: {}\n\nLINK {} <-> {}\n{:?} | Trust: {}\nSupplies traded: {}\nMigrated: {}M\nJoint repairs: {}\n\nLATEST EVENT\n{}\n{}",
                session.sim.tick(), session.sim.energy(), c.total_migrated(), c.total_traded(),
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
            status, session.sim.tick(), session.sim.energy(), session.sim.living(), COUNT,
            session.sim.active_incursions(), session.sim.lost_millions(), u.name, u.stability,
            u.phase, u.drift, u.population_millions, if u.collapsed { "COLLAPSED" } else { "LIVE" },
            l.a, l.b, l.weight, l.pressure, if l.separated { "SEPARATED".into() } else { format!("{:?}", l.stage()) },
            latest, if session.message.len() > 43 { "Campaign ready. Select a reality." } else { &session.message }
        );
    }
}
