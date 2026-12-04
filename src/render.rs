//! Геометрия доски на квадратной сетке координат (строка, столбец).
//!
//! Периметр раскладывается в квадрат против часовой стрелки: сторона A — низ
//! (слева направо), B — правый край (снизу вверх), C — верх (справа налево),
//! D — левый край (сверху вниз). Углы — общие (нижне-левый = индекс 0).
//!
//! Из этого модуля GUI берёт координаты клеток и фишек: `margin_coord` (клетка
//! периметра в сетке с полями) и `checker_cell` (клетка фишки в любой позиции).

use crate::board::{LOCAL_MOON, PerimeterIdx, SIDE_LEN, Side};
use crate::state::{MoonField, Position};

/// Ширина полей вокруг квадрата для «дописывания» лишних фишек наружу.
pub const BOARD_MARGIN: usize = 3;

/// Сторона квадрата сетки координат (квадрат периметра плюс поля).
pub const BOARD_DIM: usize = SIDE_LEN + 2 * BOARD_MARGIN;

/// Координата (строка, столбец) клетки периметра в квадратной сетке `SIDE_LEN`².
pub(crate) fn cell_coord(abs: usize) -> (usize, usize) {
    let n = SIDE_LEN - 1; // 18
    let side = abs / n; // 0..3
    let local = abs % n; // 0..17
    match side {
        0 => (SIDE_LEN - 1, local),                // A — низ, слева направо
        1 => (SIDE_LEN - 1 - local, SIDE_LEN - 1), // B — правый край, снизу вверх
        2 => (0, SIDE_LEN - 1 - local),            // C — верх, справа налево
        _ => (local, 0),                           // D — левый край, сверху вниз
    }
}

/// Координата базовой ячейки сетки с полями для клетки периметра `abs`.
pub fn margin_coord(abs: PerimeterIdx) -> (usize, usize) {
    let (r, c) = cell_coord(abs.get());
    (r + BOARD_MARGIN, c + BOARD_MARGIN)
}

/// Ячейка сетки `(строка, столбец)`, где рисуется фишка владельца `owner` в
/// позиции `pos`. `None` — фишка вне доски (резерв или плен). Полезно GUI для
/// сопоставления кликов и ходов.
pub fn checker_cell(owner: Side, pos: Position) -> Option<(usize, usize)> {
    match pos {
        Position::OnTrack { .. } | Position::Prison { .. } => {
            pos.perimeter_cell(owner).map(margin_coord)
        }
        Position::Home { depth } => Some(inward_cell(owner.entry(), depth as usize + 1)),
        Position::Moon { side, field } => Some(inward_cell(
            side.local_to_perimeter(LOCAL_MOON),
            moon_rank(field),
        )),
        Position::Reserve | Position::Captured { .. } => None,
    }
}

/// Направление «наружу» от клетки на краю квадрата (углы — по вертикали).
fn outward(r: usize, c: usize) -> (isize, isize) {
    if r == 0 {
        (-1, 0) // верх — вверх
    } else if r == SIDE_LEN - 1 {
        (1, 0) // низ — вниз
    } else if c == 0 {
        (0, -1) // левый край — влево
    } else {
        (0, 1) // правый край — вправо
    }
}

/// Ячейка на `k` шагов внутрь квадрата от клетки периметра `abs` (Дом/Луна).
fn inward_cell(abs: PerimeterIdx, k: usize) -> (usize, usize) {
    let (r, c) = cell_coord(abs.get());
    let (dr, dc) = outward(r, c);
    let pr = (r + BOARD_MARGIN) as isize - dr * k as isize;
    let pc = (c + BOARD_MARGIN) as isize - dc * k as isize;
    (pr as usize, pc as usize)
}

/// Ранг поля Луны (1→1, 3→2, 6→3) — шаг внутрь от клетки-входа Луны.
fn moon_rank(field: MoonField) -> usize {
    match field {
        MoonField::One => 1,
        MoonField::Three => 2,
        MoonField::Six => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_map_to_square_corners() {
        let last = SIDE_LEN - 1;
        assert_eq!(cell_coord(0), (last, 0)); // нижне-левый
        assert_eq!(cell_coord(18), (last, last)); // нижне-правый
        assert_eq!(cell_coord(36), (0, last)); // верхне-правый
        assert_eq!(cell_coord(54), (0, 0)); // верхне-левый
    }

    #[test]
    fn checker_cell_places_home_and_moon_inside_the_square() {
        let side = Side::A;
        let home = checker_cell(side, Position::Home { depth: 0 })
            .expect("home checker has a cell");
        assert_eq!(home, inward_cell(side.entry(), 1));

        let moon = checker_cell(
            side,
            Position::Moon {
                side,
                field: MoonField::One,
            },
        )
        .expect("moon checker has a cell");
        assert_eq!(moon, inward_cell(side.local_to_perimeter(LOCAL_MOON), 1));

        // Резерв и плен — вне доски.
        assert_eq!(checker_cell(side, Position::Reserve), None);
        assert_eq!(
            checker_cell(side, Position::Captured { captor: side }),
            None
        );
    }
}
