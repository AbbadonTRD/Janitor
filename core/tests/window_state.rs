use janitor_core::storage::WindowState;
use janitor_core::window_state::{place, Screen};

const MAIN: Screen = Screen { x: 0, y: 0, width: 2560, height: 1400, scale: 1.0, main: true };
const SIDE: Screen = Screen { x: 2560, y: 0, width: 1920, height: 1040, scale: 1.5, main: false };
const SMALL: Screen = Screen { x: 0, y: 0, width: 1366, height: 728, scale: 1.0, main: true };

fn at(x: i32, y: i32, width: u32, height: u32) -> WindowState {
    WindowState { x, y, width, height, maximized: false }
}

#[test]
fn first_start_is_centered() {
    assert_eq!(place(None, &[MAIN]), at(660, 310, 1240, 780));
    // Scaling makes the window larger on the screen, not in its own measure.
    let scaled = Screen { width: 3840, height: 2100, scale: 2.0, ..MAIN };
    assert_eq!(place(None, &[scaled]), at(680, 270, 1240, 780));
}

#[test]
fn stays_where_it_was() {
    let there = at(2700, 40, 900, 650);
    assert_eq!(place(Some(there), &[MAIN, SIDE]), there);
    // Partly outside is fine as long as the title bar can be grabbed.
    let partly = WindowState { maximized: true, ..at(-300, 900, 900, 650) };
    assert_eq!(place(Some(partly), &[MAIN]), partly);
}

#[test]
fn comes_back_from_a_missing_screen() {
    let back = place(Some(at(2700, 40, 900, 650)), &[MAIN]);
    assert_eq!((back.x, back.y, back.width), (830, 375, 900));
    // The title bar must be reachable.
    assert!(place(Some(at(100, -700, 900, 650)), &[MAIN]).y >= 0);
    assert!(place(Some(at(100, -20, 900, 650)), &[MAIN]).y >= 0);
    assert_eq!(place(Some(at(100, 1395, 900, 650)), &[MAIN]).y, 375);
}

#[test]
fn never_larger_than_the_screen() {
    assert_eq!(place(Some(at(0, 0, 2400, 1300)), &[SMALL]), at(0, 0, 1366, 728));
    assert_eq!(place(Some(at(300, 50, 2400, 1300)), &[SMALL]), at(0, 0, 1366, 728));
    assert_eq!(place(None, &[SMALL]), at(63, 0, 1240, 728));
}

#[test]
fn no_screen_is_no_crash() {
    assert_eq!(place(None, &[]).width, 1240);
}
