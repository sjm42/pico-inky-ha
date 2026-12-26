use crate::framebuffer::{Frame, HEIGHT, STRIDE, WIDTH};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    pub x_start: usize,
    pub x_end: usize,
    pub y_start: usize,
    pub y_end: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refresh {
    Skip,
    Full,
    Partial(Window),
}

pub fn plan(old: Option<&Frame>, new: &Frame, force: bool, remaining_partials: u8) -> Refresh {
    if force {
        return Refresh::Full;
    }
    let Some(old) = old else {
        return Refresh::Full;
    };
    let mut x_start = WIDTH;
    let mut x_end = 0;
    let mut y_start = HEIGHT;
    let mut y_end = 0;
    for (index, (&old, &new)) in old.0.iter().zip(&new.0).enumerate() {
        let changed = old ^ new;
        if changed != 0 {
            let x = index % STRIDE * 8;
            let y = index / STRIDE;
            x_start = x_start.min(x + changed.leading_zeros() as usize);
            x_end = x_end.max(x + 7 - changed.trailing_zeros() as usize);
            y_start = y_start.min(y);
            y_end = y;
        }
    }
    if x_start == WIDTH {
        return Refresh::Skip;
    }
    y_start &= !7;
    y_end |= 7;
    if remaining_partials == 0
        || (x_end - x_start + 1) * (y_end - y_start + 1) >= WIDTH * HEIGHT / 2
    {
        return Refresh::Full;
    }
    Refresh::Partial(Window {
        x_start,
        x_end,
        y_start,
        y_end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_equal_is_suppressed_but_unknown_and_force_refresh() {
        let frame = Frame::WHITE;
        assert_eq!(plan(Some(&frame), &frame, false, 0), Refresh::Skip);
        assert_eq!(plan(None, &frame, false, 9), Refresh::Full);
        assert_eq!(plan(Some(&frame), &frame, true, 9), Refresh::Full);
    }

    #[test]
    fn partial_window_is_native_bank_aligned() {
        let mut frame = Frame::WHITE;
        frame.set(23, 8, false);
        frame.set(24, 16, false);
        let old = Some(&Frame::WHITE);
        assert_eq!(
            plan(old, &frame, false, 1),
            Refresh::Partial(Window {
                x_start: 23,
                x_end: 24,
                y_start: 8,
                y_end: 23,
            })
        );
        assert_eq!(plan(old, &frame, false, 0), Refresh::Full);
        frame.set(295, 127, false);
        frame.set(0, 0, false);
        assert_eq!(plan(old, &frame, false, 1), Refresh::Full);
    }
}
