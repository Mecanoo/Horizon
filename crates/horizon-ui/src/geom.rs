#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn inset(&self, pad: f32) -> Self {
        Self {
            x: self.x + pad,
            y: self.y + pad,
            w: (self.w - pad * 2.0).max(0.0),
            h: (self.h - pad * 2.0).max(0.0),
        }
    }

    pub fn expand(&self, pad: f32) -> Self {
        Self {
            x: self.x - pad,
            y: self.y - pad,
            w: self.w + pad * 2.0,
            h: self.h + pad * 2.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HitRegion<T> {
    pub rect: Rect,
    pub action: T,
}

#[derive(Debug, Clone)]
pub struct HitMap<T> {
    regions: Vec<HitRegion<T>>,
}

impl<T: Clone> Default for HitMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone> HitMap<T> {
    pub fn new() -> Self {
        Self {
            regions: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn push(&mut self, rect: Rect, action: T) {
        self.regions.push(HitRegion { rect, action });
    }

    pub fn hit_test(&self, p: Point) -> Option<&T> {
        self.regions
            .iter()
            .rev()
            .find(|r| r.rect.contains(p))
            .map(|r| &r.action)
    }

    pub fn contains_any(&self, p: Point) -> bool {
        self.regions.iter().any(|r| r.rect.contains(p))
    }

    pub fn regions(&self) -> &[HitRegion<T>] {
        &self.regions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topmost_hit_region_wins() {
        let mut hm = HitMap::new();
        hm.push(Rect::new(0.0, 0.0, 100.0, 100.0), "bg");
        hm.push(Rect::new(20.0, 20.0, 30.0, 30.0), "btn");
        assert_eq!(hm.hit_test(Point { x: 25.0, y: 25.0 }), Some(&"btn"));
        assert_eq!(hm.hit_test(Point { x: 5.0, y: 5.0 }), Some(&"bg"));
        assert_eq!(hm.hit_test(Point { x: 150.0, y: 5.0 }), None);
    }
}
