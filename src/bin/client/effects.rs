//! Procedural cosmic textures and non-authoritative map animation.
use super::{
    deck::{self, Deck},
    Connection, FleetMarker, Reality, RealityLabel, Session,
};
use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};
use incursion::presentation::{clip_segment, MapHit, Point, MAP_RECT};
use incursion::{Fate, Stage};
use std::collections::BTreeMap;

#[derive(Resource)]
pub struct VisualAssets {
    pub planet: Handle<Image>,
    pub ring: Handle<Image>,
}
#[derive(Component)]
pub struct Halo(pub usize);
#[derive(Component)]
pub(super) struct MapBackdrop;
#[derive(Component)]
pub(super) struct MenuBackdrop;
#[derive(Component)]
pub(super) struct Banner;
#[derive(Component)]
pub(super) struct BannerText;
#[derive(Resource, Default)]
pub struct Animation {
    pub revision: Option<u64>,
    pub collapse: BTreeMap<usize, f64>,
    previous: Vec<bool>,
    crisis: Option<usize>,
    incident: Option<usize>,
    banner: Option<(f64, String)>,
}
fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}
fn texture(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
fn nebula(w: u32, h: u32) -> Image {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            let cloud1 = (-((u - 0.27).powi(2) * 10. + (v - 0.70).powi(2) * 13.)).exp();
            let cloud2 = (-((u - 0.78).powi(2) * 15. + (v - 0.18).powi(2) * 21.)).exp();
            let lane = (-((v - (0.25 + 0.50 * u + 0.07 * (u * 13.).sin())).powi(2) * 85.)).exp();
            let n = hash(x.wrapping_add(y.wrapping_mul(w)).wrapping_add(7183));
            let speck = (n & 255) as f32 / 255.;
            let mut rgb = [
                5. + cloud1 * 13. + cloud2 * 18. + lane * 7.,
                10. + cloud1 * 27. + cloud2 * 8. + lane * 13.,
                23. + cloud1 * 42. + cloud2 * 33. + lane * 25.,
            ];
            for channel in &mut rgb {
                *channel += speck * 4.;
            }
            if n % 701 == 0 {
                let glow = 75. + (n % 150) as f32;
                rgb[0] += glow * 0.8;
                rgb[1] += glow * 0.95;
                rgb[2] += glow;
            }
            data.extend([
                rgb[0].min(255.) as u8,
                rgb[1].min(255.) as u8,
                rgb[2].min(255.) as u8,
                255,
            ]);
        }
    }
    texture(w, h, data)
}
fn planet() -> Image {
    let n = 96u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let a = (x as f32 + 0.5) / n as f32 * 2. - 1.;
            let b = (y as f32 + 0.5) / n as f32 * 2. - 1.;
            let r = (a * a + b * b).sqrt();
            let glow = ((1. - r) / 0.35).clamp(0., 1.);
            let surface = (1. - (r / 0.76).powi(2)).max(0.).sqrt();
            let light = (0.35 + surface * 0.6 - a * 0.22 - b * 0.18).clamp(0.15, 1.);
            let bands = (a * 18. + b * 23. + (a * 7.).sin() * 2.).sin() * 0.12 + 0.88;
            let alpha = if r < 0.75 { 1. } else { glow.powf(2.) * 0.55 };
            let tone = (light * bands * 255.) as u8;
            data.extend([tone, tone, tone, (alpha * 255.) as u8]);
        }
    }
    texture(n, n, data)
}
fn ring() -> Image {
    let n = 128;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let a = (x as f32 + 0.5) / n as f32 * 2. - 1.;
            let b = (y as f32 + 0.5) / n as f32 * 2. - 1.;
            let r = (a * a + b * b).sqrt();
            let theta = b.atan2(a);
            let line = (-((r - 0.73) * 36.).powi(2)).exp();
            let aura = (-((r - 0.73) * 8.).powi(2)).exp() * 0.2;
            let marker = if (theta * 4.).sin().abs() < 0.10 {
                0.9
            } else {
                0.0
            };
            let alpha = (line * (0.65 + marker) + aura).min(1.);
            data.extend([255, 255, 255, (alpha * 255.) as u8]);
        }
    }
    texture(n, n, data)
}
pub fn setup(mut c: Commands, mut images: ResMut<Assets<Image>>) {
    let background = images.add(nebula(812, 476));
    c.spawn((
        MapBackdrop,
        Sprite {
            image: background.clone(),
            custom_size: Some(Vec2::new(MAP_RECT.width, MAP_RECT.height)),
            ..default()
        },
        Transform::from_translation(deck::xyz(MAP_RECT.center(), -3.)),
    ));
    c.spawn((
        MenuBackdrop,
        Sprite {
            image: background,
            custom_size: Some(Vec2::new(1280., 800.)),
            color: Color::srgba(0.7, 0.8, 1., 0.38),
            ..default()
        },
        Transform::from_xyz(0., 0., 49.5),
    ));
    c.insert_resource(VisualAssets {
        planet: images.add(planet()),
        ring: images.add(ring()),
    });
    c.spawn((
        Banner,
        Sprite::from_color(Color::srgba(0.22, 0.035, 0.085, 0.94), Vec2::new(780., 40.)),
        Transform::from_translation(deck::xyz(Point::new(426., 142.), 7.)),
        Visibility::Hidden,
    ));
    c.spawn((
        BannerText,
        Text2d::new(""),
        TextFont {
            font_size: 18.,
            ..default()
        },
        TextColor(deck::GOLD),
        Transform::from_translation(deck::xyz(Point::new(426., 142.), 8.)),
        Visibility::Hidden,
    ));
}
pub fn animate_state(s: Res<Session>, time: Res<Time>, mut state: ResMut<Animation>) {
    let now = time.elapsed_secs_f64();
    let graph = s.sim().graph();
    let changed = state.revision != Some(s.revision);
    if changed {
        state.revision = Some(s.revision);
        state.collapse.clear();
        state.previous.clear();
        state.banner = None;
        state.crisis = None;
        state.incident = None;
    }
    let crisis = s
        .sim()
        .story()
        .and_then(|st| st.pending_crisis())
        .map(|c| (c.id, c.kind.name(), c.world));
    if let Some((id, kind, world)) = crisis {
        if state.crisis != Some(id) && !changed && s.replay.is_none() {
            state.banner = Some((now, format!("DIMENSIONAL ALERT  /  {kind}  /  #{world:02}")));
        }
        state.crisis = Some(id);
    }
    let incident = s.sim().chronicle().and_then(|c| c.pending());
    if let Some(i) = incident {
        if state.incident != Some(i.id) && !changed && s.replay.is_none() {
            state.banner = Some((
                now,
                format!("ARCHIVE ALERT / {} / #{:02}", i.kind.name(), i.world),
            ));
        }
        state.incident = Some(i.id);
    } else {
        state.incident = None;
    }
    for u in graph.universes() {
        if !changed && state.previous.get(u.id) == Some(&false) && u.collapsed {
            let merged = s
                .sim()
                .timeline()
                .is_some_and(|t| matches!(t.records()[u.id].fate, Fate::Merged { .. }));
            if !merged {
                state.collapse.insert(u.id, now);
                state.banner = Some((now, format!("SIGNAL LOST  /  REALITY #{:02}", u.id)));
            }
        }
    }
    state.previous = graph.universes().iter().map(|u| u.collapsed).collect();
    state.collapse.retain(|_, t| now - *t < 2.0);
    if state.banner.as_ref().is_some_and(|(t, _)| now - *t > 3.0) {
        state.banner = None;
    }
}
fn visible(v: &mut Visibility, show: bool) {
    *v = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
}
pub fn layout(
    s: Res<Session>,
    d: Res<Deck>,
    state: Res<Animation>,
    time: Res<Time>,
    mut entities: Query<
        (
            &mut Transform,
            &mut Visibility,
            Option<&mut Sprite>,
            Option<&Reality>,
            Option<&RealityLabel>,
            Option<&Connection>,
            Option<&FleetMarker>,
            Option<&Halo>,
        ),
        Or<(
            With<Reality>,
            With<RealityLabel>,
            With<Connection>,
            With<FleetMarker>,
            With<Halo>,
        )>,
    >,
    mut extras: Query<
        (
            &mut Visibility,
            Option<&mut Text2d>,
            Option<&MapBackdrop>,
            Option<&MenuBackdrop>,
            Option<&Banner>,
            Option<&BannerText>,
        ),
        (
            Without<Reality>,
            Without<RealityLabel>,
            Without<Connection>,
            Without<FleetMarker>,
            Without<Halo>,
        ),
    >,
) {
    let graph = s.sim().graph();
    let now = time.elapsed_secs_f64();
    let phase = if d.reduced_motion {
        0.
    } else {
        time.elapsed_secs() * 3.
    };
    for (mut transform, mut vis, sprite, node, label, connection, fleet, halo) in &mut entities {
        if let Some(n) = node {
            let p = d.nav.project(graph.universes()[n.0].position);
            transform.translation = deck::xyz(p, 2.);
            transform.rotation = Quat::IDENTITY;
            visible(&mut vis, !d.menu && MAP_RECT.inset(18.).contains(p));
        } else if let Some(n) = label {
            let mut p = d.nav.project(graph.universes()[n.0].position);
            p.y += 24.;
            transform.translation = deck::xyz(p, 4.);
            visible(&mut vis, !d.menu && MAP_RECT.inset(30.).contains(p));
        } else if let Some(n) = connection {
            let l = &graph.links()[n.0];
            let a = d.nav.project(graph.universes()[l.a].position);
            let b = d.nav.project(graph.universes()[l.b].position);
            if let Some((a, b)) = clip_segment(MAP_RECT.inset(2.), a, b) {
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                transform.translation =
                    deck::xyz(Point::new((a.x + b.x) / 2., (a.y + b.y) / 2.), 0.);
                transform.rotation = Quat::from_rotation_z((-dy).atan2(dx));
                if let Some(mut sprite) = sprite {
                    let selected = s.target_link() == n.0;
                    let hover = d.hovered == Some(MapHit::Link(n.0));
                    let critical = !l.separated
                        && !graph.universes()[l.a].collapsed
                        && !graph.universes()[l.b].collapsed
                        && l.stage() >= Stage::Convergence;
                    let incident = s.view == 5
                        && s.sim()
                            .chronicle()
                            .and_then(|c| c.pending())
                            .is_some_and(|i| i.link == n.0);
                    let corridor = s.view == 8
                        && s.sim().infrastructure().is_some_and(|i| {
                            i.route_capacity(
                                graph,
                                s.sim().civilisations().unwrap(),
                                s.sim().warfare(),
                                n.0,
                            ) > 0
                        });
                    let width = if corridor {
                        3.5
                    } else if incident {
                        if d.reduced_motion {
                            4.
                        } else {
                            3.5 + 1.0 * (phase + n.0 as f32).sin()
                        }
                    } else if selected || hover {
                        3.5
                    } else if critical {
                        if d.reduced_motion {
                            2.5
                        } else {
                            2.0 + 0.9 * (phase + n.0 as f32).sin()
                        }
                    } else {
                        1.3
                    };
                    sprite.custom_size = Some(Vec2::new((dx * dx + dy * dy).sqrt(), width));
                    if hover && !selected && !incident {
                        sprite.color = deck::CYAN;
                    }
                }
                visible(&mut vis, !d.menu);
            } else {
                visible(&mut vis, false);
            }
        } else if let Some(n) = fleet {
            if let Some(f) = s
                .sim()
                .warfare()
                .and_then(|w| w.fleets().iter().find(|f| f.id == n.0))
            {
                let a = d.nav.project(graph.universes()[f.from].position);
                let b = d.nav.project(graph.universes()[f.to].position);
                let fraction = if !d.reduced_motion && s.running && !d.menu && s.replay.is_none() {
                    s.timer.fraction()
                } else {
                    0.
                };
                let t = ((s.sim().tick().saturating_sub(f.launched) as f32 + fraction)
                    / (f.arrives - f.launched) as f32)
                    .clamp(0.06, 0.94);
                let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                transform.translation = deck::xyz(p, 5.);
                transform.rotation = Quat::from_rotation_z((a.y - b.y).atan2(b.x - a.x));
                visible(&mut vis, !d.menu && MAP_RECT.inset(10.).contains(p));
            } else {
                visible(&mut vis, false);
            }
        } else if let Some(n) = halo {
            let u = &graph.universes()[n.0];
            let p = d.nav.project(u.position);
            let selected = n.0 == s.selected;
            let hover = d.hovered == Some(MapHit::World(n.0));
            let crisis = s
                .sim()
                .story()
                .and_then(|st| st.pending_crisis())
                .is_some_and(|c| c.world == n.0);
            let incident = s
                .sim()
                .chronicle()
                .and_then(|c| c.pending())
                .is_some_and(|i| i.world == n.0);
            let unstable = !u.collapsed && u.stability < 550;
            let mut size = if selected {
                56.
            } else if hover {
                48.
            } else {
                38.
            };
            let mut color = if selected {
                deck::GOLD
            } else if hover {
                deck::CYAN
            } else {
                Color::srgba(0.25, 0.65, 0.8, 0.30)
            };
            if crisis || incident || unstable {
                if !d.reduced_motion {
                    size += 6. * (phase + n.0 as f32).sin();
                }
                color = if crisis || incident {
                    Color::srgba(1., 0.2, 0.55, 0.9)
                } else {
                    Color::srgba(1., 0.38, 0.25, 0.65)
                };
            }
            if let Some(&start) = state.collapse.get(&n.0) {
                let t = ((now - start) / 2.) as f32;
                size = if d.reduced_motion { 46. } else { 38. + 75. * t };
                color = Color::srgba(1., 0.34, 0.3, (1. - t).max(0.));
            } else if u.collapsed && !selected && !hover {
                color = Color::srgba(0.4, 0.47, 0.52, 0.24);
            }
            if let Some(mut sprite) = sprite {
                sprite.custom_size = Some(Vec2::splat(size));
                sprite.color = color;
            }
            transform.translation = deck::xyz(p, 1.);
            transform.rotation = Quat::from_rotation_z(phase * 0.10 + n.0 as f32);
            visible(&mut vis, !d.menu && MAP_RECT.inset(size / 2.).contains(p));
        }
    }
    for (mut vis, text, map, menu, banner, banner_text) in &mut extras {
        if map.is_some() {
            visible(&mut vis, !d.menu);
        } else if menu.is_some() {
            visible(&mut vis, d.menu);
        } else if banner.is_some() || banner_text.is_some() {
            visible(&mut vis, !d.menu && state.banner.is_some());
            if let (Some(mut t), Some((_, message))) = (text, &state.banner) {
                if t.0 != *message {
                    t.0 = message.clone();
                }
            }
        }
    }
}
