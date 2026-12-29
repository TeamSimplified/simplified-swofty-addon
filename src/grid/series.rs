// An F1 career loads an F2 grid beside its own, and the game seats a driver for every
// entrant row that names him: left in both, he races twice and his F2 team joins the F1
// session. A seat edit that brings a driver into one of the two series gives his seat in
// the other to a driver who has none there.

use std::collections::HashSet;

use crate::grid::edits::Edits;
use crate::grid::grids::{Catalog, Grid, Seat};

/// Each F1 grid with the F2 grids its careers may load.
const CAREERS: [(&str, &[&str]); 2] = [("f1_2026", &["f2_2026", "f2_2025"]), ("f1_2025", &["f2_2025"])];

const ORDER: [&str; 4] = ["f1_2026", "f1_2025", "f2_2026", "f2_2025"];

/// The grids a career can load beside this one.
pub fn paired(label: &str) -> Vec<&'static str> {
    CAREERS
        .iter()
        .flat_map(|&(f1, f2s)| f2s.iter().map(move |&f2| (f1, f2)))
        .filter_map(|(f1, f2)| {
            if f1 == label {
                Some(f2)
            } else {
                (f2 == label).then_some(f1)
            }
        })
        .collect()
}

/// A seat that changed because its driver was brought into the other series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The grid he was brought into.
    pub from: String,
    /// The grid, team and seat he leaves.
    pub grid: String,
    pub team: String,
    pub key: String,
    pub out: String,
    /// Who takes the seat; none when no driver is free, so he stays in both.
    pub into: Option<String>,
}

/// The number a seat has before any edit: the one on the seat, else its driver's own.
pub fn base_number(cat: &Catalog, seat: &Seat) -> i64 {
    if (0..255).contains(&seat.car_number) {
        seat.car_number
    } else {
        cat.drivers.get(&seat.driver).map_or(0, |d| d.number)
    }
}

/// Puts a driver and a number in a seat, as edits over what the seat has.
pub fn put_seat(edits: &mut Edits, cat: &Catalog, seat: &Seat, driver: &str, number: Option<i64>) {
    let base = base_number(cat, seat);
    let e = edits.seat_mut(&seat.key);
    e.driver = (driver != seat.driver).then(|| driver.to_owned());
    e.number = number.filter(|n| *n > 0 && *n != base);
}

fn now<'a>(edits: &'a Edits, seat: &'a Seat) -> &'a str {
    edits
        .seats
        .get(&seat.key)
        .and_then(|e| e.driver.as_deref())
        .unwrap_or(&seat.driver)
}

fn seats(grid: &Grid) -> impl Iterator<Item = &Seat> {
    grid.teams.iter().flat_map(|t| &t.seats)
}

/// The driver an edit put in this seat, when the grid doesn't have him without edits. A
/// swap on one grid brings nobody in, and a driver the game has on both grids stays on
/// both until one is edited onto a grid he isn't on.
fn brought<'a>(cat: &Catalog, edits: &'a Edits, grid: &Grid, seat: &Seat) -> Option<&'a str> {
    let driver = edits.seats.get(&seat.key)?.driver.as_deref()?;
    (cat.drivers.contains_key(driver) && !seats(grid).any(|s| s.driver == driver)).then_some(driver)
}

/// A driver for a seat of `grid` who is on neither it nor a grid paired with it: one of
/// `preferred`, else one from another F2 grid, else any of the game's own.
fn stand_in(cat: &Catalog, edits: &Edits, grid: &Grid, preferred: &[&str]) -> Option<String> {
    let taken: HashSet<&str> = paired(&grid.label)
        .into_iter()
        .filter_map(|l| cat.grid(l))
        .chain([grid])
        .flat_map(seats)
        .map(|s| now(edits, s))
        .collect();
    let free = |label: &str| !taken.contains(label) && cat.drivers.get(label).is_some_and(|d| d.has_model);
    preferred
        .iter()
        .copied()
        .chain(
            cat.grids
                .iter()
                .filter(|g| g.label.starts_with("f2_"))
                .flat_map(seats)
                .map(|s| s.driver.as_str()),
        )
        .find(|l| free(l))
        .map(str::to_owned)
        .or_else(|| {
            cat.drivers
                .values()
                .find(|d| d.origin.is_none() && free(&d.label))
                .map(|d| d.label.clone())
        })
}

/// Takes `driver`, brought into `seat` of `from`, out of the grids paired with it.
/// `only` narrows which of their seats may be given away.
fn take_out(
    out: &mut Edits,
    cat: &Catalog,
    from: &Grid,
    seat: &Seat,
    driver: &str,
    only: impl Fn(&Grid, &Seat) -> bool,
    moved: &mut Vec<Moved>,
) {
    for grid in paired(&from.label).into_iter().filter_map(|l| cat.grid(l)) {
        for team in &grid.teams {
            for other in &team.seats {
                if now(out, other) != driver || !only(grid, other) {
                    continue;
                }
                // Back to the seat's own driver, else the one he replaces.
                let into = stand_in(cat, out, grid, &[&other.driver, &seat.driver]);
                if let Some(d) = &into {
                    let number = cat.drivers.get(d).map(|x| x.number);
                    put_seat(
                        out,
                        cat,
                        other,
                        d,
                        (*d != other.driver).then_some(number).flatten(),
                    );
                }
                moved.push(Moved {
                    from: from.label.clone(),
                    grid: grid.label.clone(),
                    team: team.label.clone(),
                    key: other.key.clone(),
                    out: driver.to_owned(),
                    into,
                });
            }
        }
    }
}

/// The edits as the game gets them, with no driver brought into one series left in the
/// other, and the seats that changed for it. F1 wins where both series were edited.
pub fn settle(edits: &Edits, cat: &Catalog) -> (Edits, Vec<Moved>) {
    let mut out = edits.clone();
    let mut moved = Vec::new();
    // F1's first, so a driver edited into both series keeps his F1 seat.
    for grid in ORDER.iter().filter_map(|l| cat.grid(l)) {
        for seat in seats(grid) {
            if let Some(driver) = brought(cat, edits, grid, seat)
                && now(&out, seat) == driver
            {
                take_out(&mut out, cat, grid, seat, driver, |_, _| true, &mut moved);
            }
        }
    }
    (out, moved)
}

/// After the player picks or restores a seat's driver, takes that driver out of the
/// paired seats whose edits would win him back. A driver the game has on both grids
/// stays on both. A driver brought into F1 is left to `settle`, so that restoring the F1
/// seat undoes the F2 change too.
pub fn release(edits: &mut Edits, cat: &Catalog, grid: &Grid, key: &str) {
    let Some(seat) = seats(grid).find(|s| s.key == key) else {
        return;
    };
    let driver = now(edits, seat).to_owned();
    let stock_here = seats(grid).any(|s| s.driver == driver);
    if !stock_here && !grid.label.starts_with("f2_") {
        return;
    }
    let before = edits.clone();
    let only = |g: &Grid, s: &Seat| !stock_here || brought(cat, &before, g, s).is_some();
    take_out(edits, cat, grid, seat, &driver, only, &mut Vec::new());
}
