//! Decides where the window opens.

use crate::storage::WindowState;

const WIDTH: u32 = 1240;
const HEIGHT: u32 = 780;
/// This much of the title bar must be on a screen, otherwise nobody can move the window.
const GRIP_WIDTH: f64 = 120.0;
const GRIP_HEIGHT: f64 = 32.0;

/// Work area in pixels, without the taskbar.
#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub main: bool,
}

impl Screen {
    fn can_grab(&self, w: &WindowState) -> bool {
        let right = f64::from(w.x) + f64::from(w.width) * self.scale;
        let visible = right.min(f64::from(self.x) + f64::from(self.width)) - f64::from(w.x.max(self.x));
        let bottom = f64::from(w.y) + GRIP_HEIGHT * self.scale;
        visible >= GRIP_WIDTH * self.scale
            && w.y >= self.y
            && bottom <= f64::from(self.y) + f64::from(self.height)
    }

    fn center(&self, w: &WindowState) -> (i32, i32) {
        let middle = |start: i32, space: u32, size: u32| {
            start + ((f64::from(space) - f64::from(size) * self.scale) / 2.0).round() as i32
        };
        (middle(self.x, self.width, w.width), middle(self.y, self.height, w.height))
    }
}

/// The saved place if it is still reachable, otherwise the middle of the main screen.
pub fn place(saved: Option<WindowState>, screens: &[Screen]) -> WindowState {
    let start = WindowState { x: 0, y: 0, width: WIDTH, height: HEIGHT, maximized: false };
    let wanted = saved.unwrap_or(start);
    let Some(main) = screens.iter().find(|s| s.main).or(screens.first()) else { return wanted };
    let reachable = saved.and_then(|w| screens.iter().find(|s| s.can_grab(&w)));
    let screen = reachable.unwrap_or(main);
    let most = |space: u32| (f64::from(space) / screen.scale) as u32;
    let mut window = WindowState {
        width: wanted.width.min(most(screen.width)),
        height: wanted.height.min(most(screen.height)),
        ..wanted
    };
    let (x, y) = screen.center(&window);
    if reachable.is_none() || window.width != wanted.width {
        window.x = x;
    }
    if reachable.is_none() || window.height != wanted.height {
        window.y = y;
    }
    window
}
