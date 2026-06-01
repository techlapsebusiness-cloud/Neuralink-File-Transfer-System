pub struct BootScreen {
    pub enabled: bool,
    total_frames: u32,
}

impl BootScreen {
    pub fn new(enabled: bool) -> Self {
        Self { enabled, total_frames: if enabled { 60 } else { 0 } }
    }

    pub fn advance(&self, frame: u32) -> bool {
        !self.enabled || frame >= self.total_frames
    }

    pub fn progress(&self, frame: u32) -> f64 {
        if self.total_frames == 0 {
            1.0
        } else {
            (frame as f64 / self.total_frames as f64).min(1.0)
        }
    }

    pub fn lines(&self, frame: u32) -> Vec<&'static str> {
        let progress = self.progress(frame);
        let mut lines = vec![
            "╔══════════════════════════════════════════╗",
            "║   NEURALINK TERMINAL TRANSFER SYSTEM     ║",
            "║   TACTICAL FILE TRANSFER PROTOCOL v1     ║",
            "╚══════════════════════════════════════════╝",
            "",
        ];
        if progress > 0.2 {
            lines.push("[ OK ] Initializing neural interface...");
        }
        if progress > 0.4 {
            lines.push("[ OK ] Loading encryption modules (rustls)...");
        }
        if progress > 0.55 {
            lines.push("[ OK ] Starting QUIC transport layer...");
        }
        if progress > 0.7 {
            lines.push("[ OK ] Activating LAN discovery (mDNS/multicast)...");
        }
        if progress > 0.85 {
            lines.push("[ OK ] Rendering tactical HUD...");
        }
        if progress >= 1.0 {
            lines.push("");
            lines.push(">> SYSTEM READY <<");
        }
        lines
    }
}
