//! Pure screen-space geometry shared by the desktop renderer and its tests.
//! This module never participates in simulation state or save fingerprints.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn distance_squared(self, other: Self) -> f32 {
        (self.x - other.x).powi(2) + (self.y - other.y).powi(2)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.x + self.width && p.y >= self.y && p.y <= self.y + self.height
    }
    pub fn center(self) -> Point {
        Point::new(self.x + self.width / 2., self.y + self.height / 2.)
    }
    pub fn inset(self, n: f32) -> Self {
        Self::new(
            self.x + n,
            self.y + n,
            self.width - 2. * n,
            self.height - 2. * n,
        )
    }
}
pub const MAP_RECT: Rect = Rect::new(20., 116., 812., 476.);
pub const MIN_ZOOM: f32 = 0.7;
pub const MAX_ZOOM: f32 = 3.0;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapNavigation {
    pub zoom: f32,
    pub pan: Point,
}
impl Default for MapNavigation {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: Point::default(),
        }
    }
}
impl MapNavigation {
    pub fn project(self, position: [i32; 2]) -> Point {
        let c = MAP_RECT.center();
        Point::new(
            c.x + self.pan.x + position[0] as f32 * 0.365 * self.zoom,
            c.y + self.pan.y - position[1] as f32 * 0.205 * self.zoom,
        )
    }
    /// Zoom about the cursor, preserving the underlying map coordinate.
    pub fn zoom_at(&mut self, cursor: Point, factor: f32) {
        if !factor.is_finite() || factor <= 0. {
            return;
        }
        let c = MAP_RECT.center();
        let next = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let ratio = next / self.zoom;
        self.pan = Point::new(
            cursor.x - c.x - (cursor.x - c.x - self.pan.x) * ratio,
            cursor.y - c.y - (cursor.y - c.y - self.pan.y) * ratio,
        );
        self.zoom = next;
        self.clamp_pan();
    }
    pub fn drag(&mut self, delta: Point) {
        if delta.x.is_finite() && delta.y.is_finite() {
            self.pan.x += delta.x;
            self.pan.y += delta.y;
            self.clamp_pan();
        }
    }
    fn clamp_pan(&mut self) {
        let x = 370. * self.zoom;
        let y = 210. * self.zoom;
        self.pan.x = self.pan.x.clamp(-x, x);
        self.pan.y = self.pan.y.clamp(-y, y);
    }
    pub fn focus(&mut self, position: [i32; 2]) {
        self.pan = Point::new(
            -position[0] as f32 * 0.365 * self.zoom,
            position[1] as f32 * 0.205 * self.zoom,
        );
        self.clamp_pan();
    }
}
/// Liang–Barsky clipping, including degenerate segments. Off-screen links
/// cannot overlap dashboard/menu presentation or participate in picking.
pub fn clip_segment(rect: Rect, a: Point, b: Point) -> Option<(Point, Point)> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut low = 0f32;
    let mut high = 1f32;
    for (p, q) in [
        (-dx, a.x - rect.x),
        (dx, rect.x + rect.width - a.x),
        (-dy, a.y - rect.y),
        (dy, rect.y + rect.height - a.y),
    ] {
        if p.abs() < 1e-6 {
            if q < 0. {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0. {
                low = low.max(t);
            } else {
                high = high.min(t);
            }
            if low > high {
                return None;
            }
        }
    }
    Some((
        Point::new(a.x + low * dx, a.y + low * dy),
        Point::new(a.x + high * dx, a.y + high * dy),
    ))
}
pub fn segment_distance_squared(p: Point, a: Point, b: Point) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length = dx * dx + dy * dy;
    if length < 1e-6 {
        return p.distance_squared(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / length).clamp(0., 1.);
    p.distance_squared(Point::new(a.x + t * dx, a.y + t * dy))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapHit {
    World(usize),
    Link(usize),
}
pub fn pick_map(cursor: Point, nav: MapNavigation, graph: &crate::Graph) -> Option<MapHit> {
    if !MAP_RECT.contains(cursor) {
        return None;
    }
    let world = graph
        .universes()
        .iter()
        .filter_map(|u| {
            let p = nav.project(u.position);
            let d = cursor.distance_squared(p);
            (MAP_RECT.inset(18.).contains(p) && d <= 20. * 20.).then_some((d, u.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    if let Some((_, id)) = world {
        return Some(MapHit::World(id));
    }
    graph
        .links()
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let (a, b) = clip_segment(
                MAP_RECT.inset(2.),
                nav.project(graph.universes()[l.a].position),
                nav.project(graph.universes()[l.b].position),
            )?;
            let d = segment_distance_squared(cursor, a, b);
            (d <= 7. * 7.).then_some((d, i))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, i)| MapHit::Link(i))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_preserves_cursor_anchor_and_bounds() {
        let mut nav = MapNavigation::default();
        let p = nav.project([200, -100]);
        nav.zoom_at(p, 1.5);
        assert!(nav.project([200, -100]).distance_squared(p) < 0.001);
        nav.zoom_at(p, 100.);
        assert_eq!(nav.zoom, MAX_ZOOM);
        nav.zoom_at(p, 0.0001);
        assert_eq!(nav.zoom, MIN_ZOOM);
        nav.drag(Point::new(10000., -10000.));
        assert!(nav.pan.x <= 370. * nav.zoom && nav.pan.y >= -210. * nav.zoom);
    }
    #[test]
    fn segment_clips_exact_edges_and_rejects_outside() {
        let r = Rect::new(0., 0., 10., 10.);
        assert_eq!(
            clip_segment(r, Point::new(-5., 5.), Point::new(15., 5.)),
            Some((Point::new(0., 5.), Point::new(10., 5.)))
        );
        assert_eq!(
            clip_segment(r, Point::new(5., -5.), Point::new(5., 15.)),
            Some((Point::new(5., 0.), Point::new(5., 10.)))
        );
        assert!(clip_segment(r, Point::new(-5., -5.), Point::new(-1., -1.)).is_none());
        assert!(clip_segment(r, Point::new(5., 5.), Point::new(5., 5.)).is_some());
        assert_eq!(
            segment_distance_squared(Point::new(5., 8.), Point::new(0., 5.), Point::new(10., 5.)),
            9.
        );
    }
    #[test]
    fn picking_is_node_first_and_respects_viewport() {
        let g = crate::generate(42, 16).unwrap();
        let nav = MapNavigation::default();
        let p = nav.project(g.universes()[0].position);
        assert_eq!(pick_map(p, nav, &g), Some(MapHit::World(0)));
        assert_eq!(pick_map(Point::new(1250., 400.), nav, &g), None);
        let mut zoom = nav;
        zoom.zoom_at(p, 2.);
        assert_eq!(pick_map(p, zoom, &g), Some(MapHit::World(0)));
    }
}
