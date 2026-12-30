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
    e.stand_in_number = None;
}

/// The driver a seat has under these edits.
pub fn driver_in<'a>(edits: &'a Edits, seat: &'a Seat) -> &'a str {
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
/// `preferred`, who are the seats' own and may have a generic face, else one from
/// another F2 grid, else any of the game's own.
fn stand_in(cat: &Catalog, edits: &Edits, grid: &Grid, preferred: &[&str]) -> Option<String> {
    let taken = paired(&grid.label)
        .into_iter()
        .filter_map(|l| cat.grid(l))
        .chain([grid])
        .flat_map(seats)
        .map(|s| driver_in(edits, s))
        .collect();
    free_driver(cat, &taken, preferred)
}

/// The first of `preferred` not in `taken`, else another F2 grid's driver, else any of
/// the game's own.
fn free_driver(cat: &Catalog, taken: &HashSet<&str>, preferred: &[&str]) -> Option<String> {
    let free = |label: &str| !taken.contains(label) && cat.drivers.contains_key(label);
    let modelled = |label: &str| free(label) && cat.drivers.get(label).is_some_and(|d| d.has_model);
    preferred
        .iter()
        .copied()
        .find(|l| free(l))
        .or_else(|| {
            cat.grids
                .iter()
                .filter(|g| g.label.starts_with("f2_"))
                .flat_map(seats)
                .map(|s| s.driver.as_str())
                .find(|l| modelled(l))
        })
        .map(str::to_owned)
        .or_else(|| {
            cat.drivers
                .values()
                .find(|d| d.origin.is_none() && modelled(&d.label))
                .map(|d| d.label.clone())
        })
}

/// Takes `driver`, brought into `seat` of `from`, out of the grids paired with it.
fn take_out(out: &mut Edits, cat: &Catalog, from: &Grid, seat: &Seat, driver: &str, moved: &mut Vec<Moved>) {
    for grid in paired(&from.label).into_iter().filter_map(|l| cat.grid(l)) {
        for team in &grid.teams {
            for other in &team.seats {
                if driver_in(out, other) != driver {
                    continue;
                }
                // Back to the seat's own driver, else the one he replaces.
                let typed = out.seats.get(&other.key).and_then(|e| e.stand_in_number);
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
                    if typed.is_some() {
                        out.seat_mut(&other.key).number = typed;
                    }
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

/// The seats in the lists an F1 career loads beside its grid that still name a driver
/// brought into it: the F2 grid such a career starts with is a list of its own, which
/// no tab shows. `edits` are settled ones. Returns them with who takes each added, the
/// changed seats, and a warning for every seat nobody is free to take. Reserves have no
/// car and stay as they are.
pub fn career_moves<'a>(edits: &Edits, cat: &'a Catalog) -> (Edits, Vec<&'a Seat>, Vec<String>) {
    let mut out = edits.clone();
    let mut changed = Vec::new();
    let mut warnings = Vec::new();
    for (label, others) in &cat.careers {
        let Some(grid) = cat.grid(label) else { continue };
        for seat in seats(grid) {
            let Some(driver) = brought(cat, edits, grid, seat) else {
                continue;
            };
            for other in others.iter().filter(|s| !s.vehicle.is_empty()) {
                if driver_in(&out, other) != driver {
                    continue;
                }
                // Whoever took his seat on the matching F2 tab, else the one he replaces.
                let preferred: Vec<String> = paired(label)
                    .into_iter()
                    .filter_map(|l| cat.grid(l))
                    .flat_map(seats)
                    .filter(|s| s.driver == driver)
                    .map(|s| driver_in(&out, s).to_owned())
                    .chain([seat.driver.clone()])
                    .collect();
                let preferred: Vec<&str> = preferred.iter().map(String::as_str).collect();
                let taken = seats(grid).chain(others).map(|s| driver_in(&out, s)).collect();
                let into = free_driver(cat, &taken, &preferred);
                let Some(into) = into else {
                    warnings.push(format!(
                        "{driver} is also in a list the career loads, and no driver is free to take that seat"
                    ));
                    continue;
                };
                let number = cat.drivers.get(&into).map(|d| d.number);
                put_seat(&mut out, cat, other, &into, number);
                changed.push(other);
            }
        }
    }
    (out, changed, warnings)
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
                && driver_in(&out, seat) == driver
            {
                take_out(&mut out, cat, grid, seat, driver, &mut moved);
            }
        }
    }
    for e in out.seats.values_mut() {
        e.stand_in_number = None;
    }
    (out, moved)
}

/// Forgets the numbers typed on seats that are no longer filled. A seat on a grid this
/// profile doesn't have keeps its own.
pub fn drop_stand_in_numbers(edits: &mut Edits, cat: &Catalog) {
    let filled: HashSet<String> = settle(edits, cat)
        .1
        .into_iter()
        .filter(|m| m.into.is_some())
        .map(|m| m.key)
        .collect();
    for (key, e) in &mut edits.seats {
        if !filled.contains(key) && cat.seat(key).is_some() {
            e.stand_in_number = None;
        }
    }
}

/// A pick of the player's that was removed for a newer one in the other series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    pub grid: String,
    pub team: String,
    pub driver: String,
}

/// Removes the picks that brought `driver` into the grids paired with `grid`, before or
/// after the player puts him on `grid`. Their seats go back to their own drivers; a seat
/// no pick of the player's brought him into is left to `settle`.
pub fn release(edits: &mut Edits, cat: &Catalog, grid: &Grid, driver: &str) -> Vec<Removed> {
    let mut removed = Vec::new();
    for other in paired(&grid.label).into_iter().filter_map(|l| cat.grid(l)) {
        for team in &other.teams {
            for seat in &team.seats {
                if brought(cat, edits, other, seat) != Some(driver) {
                    continue;
                }
                let e = edits.seat_mut(&seat.key);
                e.driver = None;
                e.number = None;
                // A swap may have left the seat's own driver elsewhere on its grid: the
                // seat then takes the one the swap left out.
                let on = |edits: &Edits, d: &str, not: &str| {
                    seats(other).any(|s| s.key != not && driver_in(edits, s) == d)
                };
                if on(edits, &seat.driver, &seat.key)
                    && let Some(spare) = seats(other).map(|s| &s.driver).find(|d| !on(edits, d, &seat.key))
                {
                    let number = cat.drivers.get(spare).map(|d| d.number);
                    put_seat(edits, cat, seat, spare, number);
                }
                removed.push(Removed {
                    grid: other.label.clone(),
                    team: team.label.clone(),
                    driver: driver.to_owned(),
                });
            }
        }
    }
    removed
}
