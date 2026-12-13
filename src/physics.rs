#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn step(&mut self, dt: f32) -> bool {
        // Sub-step large frame drops so stiff springs never overshoot or diverge.
        let clamped_dt = dt.clamp(0.0005, 0.05);
        let steps = if clamped_dt > 0.016 { 2 } else { 1 };
        let h = clamped_dt / steps as f32;

        for _ in 0..steps {
            let force = (self.target - self.value) * self.stiffness;
            let accel = force - self.velocity * self.damping;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() < 0.08 && self.velocity.abs() < 0.35
    }
}

pub struct IslandMotion {
    pub width: Spring,
    pub height: Spring,
    pub radius: Spring,
    pub top_y: Spring,
    pub hover: Spring,
    pub expand_alpha: Spring,
    pub sel_y: Spring,
    pub tab_x: Spring,
    pub vol_fill: Spring,
    pub pos_x: Spring,
    pub pos_y: Spring,
    pub jelly_w: Spring,
    pub jelly_h: Spring,
}

impl IslandMotion {
    pub fn new() -> Self {
        Self {
            width: Spring::new(232.0, 380.0, 30.0),
            height: Spring::new(34.0, 380.0, 30.0),
            radius: Spring::new(17.0, 380.0, 30.0),
            top_y: Spring::new(8.0, 380.0, 30.0),
            hover: Spring::new(0.0, 260.0, 28.0),
            expand_alpha: Spring::new(0.0, 320.0, 32.0),
            sel_y: Spring::new(0.0, 520.0, 38.0),
            tab_x: Spring::new(0.0, 460.0, 34.0),
            vol_fill: Spring::new(0.5, 420.0, 34.0),
            pos_x: Spring::new(0.0, 220.0, 15.5),
            pos_y: Spring::new(0.0, 220.0, 15.5),
            jelly_w: Spring::new(0.0, 340.0, 13.5),
            jelly_h: Spring::new(0.0, 340.0, 13.5),
        }
    }

    pub fn trigger_jelly_impulse(&mut self, dir_x: f32) {
        let sign: f32 = if dir_x >= 0.0 { 1.0 } else { -1.0 };
        self.jelly_w.velocity += 240.0 * sign.abs();
        self.jelly_h.velocity -= 110.0;
    }

    pub fn step_all(&mut self, dt: f32) -> bool {
        let mut active = false;
        active |= self.width.step(dt);
        active |= self.height.step(dt);
        active |= self.radius.step(dt);
        active |= self.top_y.step(dt);
        active |= self.hover.step(dt);
        active |= self.expand_alpha.step(dt);
        active |= self.sel_y.step(dt);
        active |= self.tab_x.step(dt);
        active |= self.vol_fill.step(dt);
        active |= self.pos_x.step(dt);
        active |= self.pos_y.step(dt);
        active |= self.jelly_w.step(dt);
        active |= self.jelly_h.step(dt);
        active
    }
}

#[cfg(test)]
mod tests {
    use super::Spring;

    #[test]
    fn spring_converges_to_target() {
        let mut s = Spring::new(220.0, 380.0, 31.0);
        s.set_target(580.0);
        for _ in 0..180 {
            s.step(1.0 / 60.0);
        }
        assert!((s.value - 580.0).abs() < 0.1);
        assert!(s.is_settled());
    }
}
