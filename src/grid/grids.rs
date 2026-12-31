// The grids as the live database has them: each entrant list's teams, their names,
// colours and seats, and the drivers a seat can take.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::grid::db::Db;
use crate::grid::world::{Package, RegistryDriver, World};

pub const LISTS: &str = "entrants.entrant_lists";
pub const POOL: &str = "entrants.entrant_lists.entrants";
pub const TEAMS: &str = "entrants.teams";
pub const DRIVERS: &str = "entrants.drivers";
pub const VEHICLES: &str = "entrants.vehicles";
const VEHICLE_PACKAGES: &str = "entrants.vehicles.vehicle_packages";
const ENGINES: &str = "entrants.engines";

/// The grids the base game ships, in tab order.
pub const BASE: [(&str, &str); 5] = [
    ("f1_2026", "F1 2026"),
    ("f1_2025", "F1 2025"),
    ("f2_2026", "F2 2026"),
    ("f2_2025", "F2 2025"),
    ("f2_2024", "F2 2024"),
];

pub const NAME_FIELDS: [(&str, &str); 3] = [
    ("display_name", "full"),
    ("display_name_short", "short"),
    ("display_name_super_short", "super_short"),
];

pub const COLOUR_FIELDS: [(&str, &str); 4] = [
    ("ui_team_colour", "Menu"),
    ("primary_colour", "Primary"),
    ("secondary_colour", "Secondary"),
    ("tertiary_colour", "Tertiary"),
];

#[derive(Debug, Clone)]
pub struct NameField {
    pub field: &'static str,
    pub part: &'static str,
    pub key: String,
    pub value: String,
    /// Another team, or another name of this team, reads the same key, so an edit
    /// needs a key of its own.
    pub shared: bool,
}

#[derive(Debug, Clone)]
pub struct Seat {
    /// `<list>/<entrant label>`, or `<list>/#<index>` when the label doesn't name one row.
    pub key: String,
    pub select: String,
    pub row: String,
    pub position: i64,
    pub reference: String,
    pub override_driver: String,
    pub driver: String,
    pub car_number: i64,
    /// The looks preset the seat dresses its driver in: its own, else the one of the
    /// driver entry it names.
    pub look: String,
    /// The car the seat races, a vehicle row's label.
    pub vehicle: String,
}

/// A car a team races on a grid.
#[derive(Debug, Clone)]
pub struct Car {
    pub vehicle: String,
    /// Its engine, an `entrants.engines` label.
    pub engine: String,
    /// The engine's name on this car, where the car names it itself, such as
    /// McLaren's Mercedes-AMG: its `engine_name_override`'s text.
    pub engine_name: Option<String>,
    /// Its archive, `2025_asset_groups/<package>/teams/<folder>/wep/<file>.erp`: what
    /// More Tyre Suppliers knows the car by.
    pub archive: String,
}

/// An engine a team's cars can take: the game's, or one More Engine Suppliers adds.
#[derive(Debug, Clone)]
pub struct Engine {
    pub label: String,
    pub name: String,
    /// The addon that adds it; none for the game's own.
    pub addon: Option<String>,
}

impl Engine {
    /// The 2026 engines go in 2026 cars, the others in the rest.
    pub fn for_2026(&self) -> bool {
        self.label.ends_with("_2026")
    }

    /// An engine of the game's own era a team picks from: the 2025 or the 2026 ones, and
    /// More Engine Suppliers'. The game's other rows, its V8s and road cars' engines, are
    /// offered only to a grid whose cars run them.
    pub fn current(&self) -> bool {
        self.for_2026() || self.addon.is_some() || BASE_2025.contains(&self.label.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Team {
    pub label: String,
    pub row: String,
    pub names: Vec<NameField>,
    pub timing: String,
    pub colours: Vec<(&'static str, Option<String>)>,
    pub seats: Vec<Seat>,
    /// The team principal, a character's label, as the profile's addons leave it.
    pub boss: String,
    /// The list of an optional team the game adds to a grid on request, such as
    /// Konnersport on F1 2025.
    pub optional: Option<String>,
    /// The addon whose registry defines the team, such as the F1 2012 season's: the
    /// game makes it at startup, after the database edits, so its own fields can't be
    /// edited from here.
    pub registry: Option<String>,
    /// The cars its seats race on this grid.
    pub cars: Vec<Car>,
}

impl Team {
    pub fn name(&self, part: &str) -> &str {
        self.names
            .iter()
            .find(|n| n.part == part)
            .map_or("", |n| n.value.as_str())
    }

    pub fn colour(&self, field: &str) -> Option<&str> {
        self.colours
            .iter()
            .find(|(f, _)| *f == field)
            .and_then(|(_, v)| v.as_deref())
    }
}

#[derive(Debug, Clone)]
pub struct Grid {
    pub label: String,
    pub title: String,
    pub origin: Option<String>,
    pub ui_path: String,
    pub teams: Vec<Team>,
    /// Last season's champion, who races as #1: the top of the standings the grid
    /// names, when that driver always takes the 1.
    pub champion: Option<String>,
    /// The content.package record that makes the grid in the game, whose seats are
    /// changed with a layer rather than database edits.
    pub package: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Driver {
    pub label: String,
    pub first: String,
    pub last: String,
    pub number: i64,
    pub head: String,
    pub has_model: bool,
    pub pool: Option<String>,
    /// Takes #1 as the champion: a chance_to_use_number_1 of 100.
    pub number_one: bool,
    /// The addon that adds the driver or his head model; none for the game's own.
    pub origin: Option<String>,
    /// The row, and the text keys his names read.
    pub row: String,
    pub first_key: String,
    pub last_key: String,
    pub full_key: String,
    pub standard_key: String,
    /// The three-letter code on the timing tower.
    pub code: String,
    pub nation: String,
    /// He has a row of season details, whose preferred number follows his own.
    pub seasonal: bool,
    /// The looks presets linked to him, which give a seat his helmet, suit and gloves.
    pub looks: Vec<Look>,
}

/// One of a driver's looks presets: its selector, label and the helmet it gives.
#[derive(Debug, Clone)]
pub struct Look {
    pub select: String,
    pub label: String,
    pub helmet: String,
    /// The game has it without addons, so an exported addon can name it.
    pub stock: bool,
}

/// A helmet design: its label and a name to show, such as "Lando Norris · McLaren 2025".
#[derive(Debug, Clone)]
pub struct Helmet {
    pub label: String,
    pub name: String,
}

/// A nationality a driver can take: its label and its name.
#[derive(Debug, Clone)]
pub struct Nation {
    pub label: String,
    pub name: String,
}

impl Driver {
    pub fn name(&self) -> String {
        format!("{} {}", self.first, self.last).trim().to_owned()
    }

    /// The helmet his newest plain preset gives him: the latest year, then the
    /// shortest label, so a team's regular kit wins over a one-race special.
    pub fn helmet(&self) -> Option<&str> {
        self.looks
            .iter()
            .filter(|l| !l.helmet.is_empty())
            .max_by_key(|l| (year_of(&l.label), std::cmp::Reverse(l.label.len())))
            .map(|l| l.helmet.as_str())
    }
}

/// The year a kit label starts with: 2025 for "2025-mclaren_lando_norris", 2016 for
/// Classic Seasons' "cs16-ferrari_charles_leclerc".
fn year_of(label: &str) -> u32 {
    let head = label.split('-').next().unwrap_or_default();
    let digits = head.trim_start_matches("cs");
    match digits.parse::<u32>() {
        Ok(y) if digits.len() == 2 => 2000 + y,
        Ok(y) => y,
        Err(_) => 0,
    }
}

pub struct Catalog {
    pub grids: Vec<Grid>,
    pub drivers: BTreeMap<String, Driver>,
    pub nations: Vec<Nation>,
    pub helmets: Vec<Helmet>,
    /// The characters who can lead a team, by name.
    pub principals: Vec<Principal>,
    pub engines: Vec<Engine>,
    /// For each F1 grid, the seats of the other lists its careers load beside it,
    /// such as the F2 grid they start with and the reserves.
    pub careers: BTreeMap<String, Vec<Seat>>,
}

/// A character who can be a team principal.
#[derive(Debug, Clone)]
pub struct Principal {
    pub label: String,
    pub name: String,
    /// The language key of the character's name.
    pub key: String,
    /// The key reads another character's name, as the game gave a team's key its next
    /// principal's name. Picking him gives him a key of his own.
    pub renamed: bool,
}

impl Catalog {
    pub fn principal_name(&self, label: &str) -> String {
        self.principals
            .iter()
            .find(|p| p.label == label)
            .map_or_else(|| title_case(label), |p| p.name.clone())
    }

    pub fn grid(&self, label: &str) -> Option<&Grid> {
        self.grids.iter().find(|g| g.label == label)
    }

    pub fn team(&self, label: &str) -> Option<&Team> {
        self.grids
            .iter()
            .flat_map(|g| &g.teams)
            .find(|t| t.label == label)
    }

    pub fn seat(&self, key: &str) -> Option<&Seat> {
        self.grids
            .iter()
            .flat_map(|g| &g.teams)
            .flat_map(|t| &t.seats)
            .find(|s| s.key == key)
    }
}

/// `#RRGGBB` from the signed ARGB integer text the database holds.
pub fn decode_colour(text: &str) -> Option<String> {
    let v: i64 = text.trim().parse::<f64>().ok()? as i64;
    let u = v as i32 as u32;
    Some(format!(
        "#{:02X}{:02X}{:02X}",
        (u >> 16) & 0xff,
        (u >> 8) & 0xff,
        u & 0xff
    ))
}

/// The reverse, opaque.
pub fn encode_colour(hex: &str) -> Option<String> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(h, 16).ok()?;
    Some(((0xff00_0000 | rgb) as i32).to_string())
}

/// A full name as a first and a last name: the last word, or from a particle such as
/// "de" in Nyck de Vries.
pub fn split_name(name: &str) -> (String, String) {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() < 2 {
        return (String::new(), name.to_owned());
    }
    let particle = words[1..]
        .iter()
        .position(|w| {
            ["de", "van", "von", "da", "di", "der", "le", "la", "dos", "du"]
                .contains(&w.to_lowercase().as_str())
        })
        .map(|i| i + 1);
    let at = particle.unwrap_or(words.len() - 1);
    (words[..at].join(" "), words[at..].join(" "))
}

pub fn is_generic_head(head: &str) -> bool {
    let h = head.to_lowercase();
    h.contains("_malerig")
        || ["male_ls", "female_ls"].iter().any(|p| {
            h.strip_prefix(p)
                .is_some_and(|rest| rest.chars().next().is_some_and(|c| c.is_ascii_digit()))
        })
}

fn title_case(s: &str) -> String {
    s.split(['_', ' ', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn drivers(world: &World) -> BTreeMap<String, Driver> {
    let db = &world.db;
    let mut pool: HashMap<String, String> = HashMap::new();
    for r in db.rows(POOL, "entrant") {
        let driver = db.field(&r, "driver");
        if !driver.is_empty() {
            pool.entry(driver).or_insert_with(|| db.field(&r, "_metadata_"));
        }
    }
    let seasonal: std::collections::HashSet<String> = db
        .rows("entrants.drivers.seasonal_infos", "seasonal_info")
        .iter()
        .filter(|r| db.int(r, "preferred_car_number").is_some_and(|n| n != 255))
        .map(|r| db.field(r, "_metadata_"))
        .collect();
    let mut out = BTreeMap::new();
    for r in db.rows(DRIVERS, "driver") {
        let label = db.field(&r, "_metadata_");
        if label.is_empty() || label == "default_driver" {
            continue;
        }
        let (first_key, last_key) = (db.field(&r, "first_name"), db.field(&r, "last_name"));
        let first = world.text(&first_key).unwrap_or_default();
        let last = world.text(&last_key).unwrap_or_default();
        let (first, last) = if first.is_empty() && last.is_empty() {
            (String::new(), title_case(&label))
        } else {
            (first, last)
        };
        let head = db.field(&r, "head").to_lowercase();
        // A game driver wearing a head an addon brings for someone else, as Zenith's
        // reserves wear Sean Gelael's from More Driver Models, borrows it: he isn't
        // that addon's driver and counts as a generic face. One wearing his own, or one
        // an addon's build renamed, is the addon's.
        let by_build = world.build_drivers.contains(&label);
        let borrowed = !by_build
            && world.stock_drivers.contains(&label)
            && world.head_origin.contains_key(&head)
            && head != label.to_lowercase();
        let has_model = !borrowed && world.heads.contains(&head) && !is_generic_head(&head);
        let mut origin = world
            .driver_origin
            .get(&label)
            .or_else(|| (!borrowed).then(|| world.head_origin.get(&head)).flatten())
            .cloned();
        let mut has_model = has_model;
        let (mut first, mut last) = (first, last);
        let mut number = db.int(&r, "car_number").unwrap_or(0);
        // More Driver Models' drivers as its page has them now: on or off, with the
        // name and number it gives them, before a build has.
        if let Some((roster, d)) = world
            .roster
            .as_ref()
            .and_then(|r| Some((r, r.drivers.get(&label)?)))
        {
            has_model = d.on;
            origin = d.on.then(|| roster.addon.clone());
            if first.is_empty() || last.is_empty() {
                (first, last) = split_name(&d.name);
            }
            if let Some(n) = d.number {
                number = n;
            }
        }
        out.insert(
            label.clone(),
            Driver {
                pool: pool.get(&label).cloned(),
                seasonal: seasonal.contains(&label),
                looks: Vec::new(),
                label,
                first,
                last,
                number,
                number_one: db
                    .field(&r, "chance_to_use_number_1")
                    .trim()
                    .parse::<f64>()
                    .is_ok_and(|c| c >= 100.0),
                head,
                has_model,
                origin,
                first_key,
                last_key,
                full_key: db.field(&r, "full_name"),
                standard_key: db.field(&r, "last_name_standard"),
                code: db.field(&r, "initials"),
                nation: db.field(&r, "nationality"),
                row: r.clone(),
            },
        );
    }
    for (label, d) in &world.registry_drivers {
        out.entry(label.clone())
            .or_insert_with(|| registry_driver(label, d, pool.get(label).cloned()));
    }
    out
}

/// The grid of a content.package record whose entrant list the game makes when it
/// starts, so the database has none: its teams are the rows the record names and its
/// seats what the record gives them. `team` makes a team of a label with its first seat.
pub fn package_grid(
    list: &str,
    package: &Package,
    mut team: impl FnMut(&str, Seat) -> Option<Team>,
) -> Option<Grid> {
    let mut teams: Vec<Team> = Vec::new();
    for entry in &package.entries {
        for (i, s) in entry.seats.iter().enumerate() {
            let seat = Seat {
                key: format!("{list}/{}/{i}", entry.key),
                select: String::new(),
                row: String::new(),
                position: i as i64,
                reference: String::new(),
                override_driver: String::new(),
                driver: s.driver.clone(),
                car_number: s.number,
                look: s.look.clone(),
                vehicle: String::new(),
            };
            match teams.iter_mut().find(|t| t.label == entry.team) {
                Some(t) => t.seats.push(seat),
                None => teams.extend(team(&entry.team, seat)),
            }
        }
    }
    if teams.is_empty() {
        return None;
    }
    Some(Grid {
        label: list.to_owned(),
        title: package.title.clone().unwrap_or_else(|| title_case(list)),
        origin: Some(package.addon.clone()),
        ui_path: String::new(),
        teams,
        champion: None,
        package: Some(package.id.clone()),
    })
}

/// A driver as an addon's driver.identity record has him, for one whose row the game
/// makes when it starts.
fn registry_driver(label: &str, d: &RegistryDriver, pool: Option<String>) -> Driver {
    Driver {
        label: label.to_owned(),
        first: d.first.clone(),
        last: d.last.clone(),
        number: d.number,
        head: d.head.clone(),
        has_model: true,
        pool,
        number_one: false,
        origin: Some(d.addon.clone()),
        row: String::new(),
        first_key: String::new(),
        last_key: String::new(),
        full_key: String::new(),
        standard_key: String::new(),
        code: d.code.clone(),
        nation: d.nation.clone(),
        seasonal: false,
        looks: Vec::new(),
    }
}

/// A car's archive, from its package's resource path with the car's file in it.
fn car_archive(db: &Db, packages: &HashMap<String, String>, vehicle: &str) -> String {
    let path = packages
        .get(&db.field(vehicle, "vehicle_package"))
        .map(|p| db.field(p, "resource_path"))
        .unwrap_or_default();
    if path.is_empty() {
        return String::new();
    }
    format!(
        "2025_asset_groups/{}.erp",
        path.replace("[FILENAME]", &db.field(vehicle, "asset_filename"))
    )
}

/// The game's 2025 engines, which its 2025 cars and the seasons that copy them run.
const BASE_2025: [&str; 4] = ["Renault", "Ferrari", "Mercedes", "Honda"];

/// The engine an engine row stands for in the editor. The game's Aston Martin runs a
/// Mercedes of its own, BWT Mercedes, which its car names Mercedes: it shows as the
/// Mercedes, and picking that leaves the car on its own row.
pub fn engine_alias(label: &str) -> &str {
    match label {
        "BWT Mercedes" => "Mercedes",
        other => other,
    }
}

/// An engine's name with its era: the game names its 2025 and 2026 engines alike.
pub fn engine_name(label: &str, name: &str) -> String {
    if label.ends_with("_2026") {
        format!("{name} 2026")
    } else if label.contains("2009-2013") {
        format!("{name} V8 2009–2013")
    } else if BASE_2025.contains(&label) || label.starts_with("mes_") {
        format!("{name} 2025")
    } else if let Some(year) = season_of(label) {
        format!("{name} {year}")
    } else {
        name.to_owned()
    }
}

/// The season a season addon's engine is of, by its label: "ms14_renault" -> 2014.
fn season_of(label: &str) -> Option<String> {
    let (head, _) = label.split_once('_')?;
    let digits = head.trim_start_matches(|c: char| c.is_ascii_lowercase());
    let letters = head.len() - digits.len();
    (letters >= 2 && digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("20{digits}"))
}

/// The engines a team's cars can take: the game's F1 engines, and those More Engine
/// Suppliers' last build added, from its suppliers.json, as its engine rows exist only
/// once it builds.
fn engines(world: &World) -> Vec<Engine> {
    let db = &world.db;
    let mut out: Vec<Engine> = db
        .rows(ENGINES, "Engine")
        .iter()
        .filter_map(|r| {
            let label = db.field(r, "_metadata_");
            let key = db.field(r, "supplier");
            if label.is_empty() || key.is_empty() {
                return None;
            }
            let renamed = world.engine_suppliers.as_ref().and_then(|m| m.names.get(&label));
            let name = renamed
                .cloned()
                .or_else(|| world.text(&key).filter(|n| !n.is_empty()))
                .unwrap_or_else(|| title_case(label.split("_F1_").next().unwrap_or(&label)));
            Some(Engine {
                name: engine_name(&label, &name),
                label,
                addon: None,
            })
        })
        .collect();
    if let Some(mes) = &world.engine_suppliers {
        for (label, name) in &mes.engines {
            match out.iter_mut().find(|e| e.label == *label) {
                Some(e) => e.addon = Some(mes.addon.clone()),
                None => out.push(Engine {
                    label: label.clone(),
                    name: engine_name(label, name),
                    addon: Some(mes.addon.clone()),
                }),
            }
        }
    }
    out
}

fn seats_of(db: &Db, list_row: &str, list: &str, pool: &HashMap<String, String>) -> Vec<(String, Seat)> {
    let rows = db.rows(list_row, "entrant");
    let labels: Vec<String> = rows.iter().map(|r| db.field(r, "_metadata_")).collect();
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let team = db.field(r, "team");
        if team.is_empty() {
            continue;
        }
        let label = &labels[i];
        let unique = !label.is_empty() && labels.iter().filter(|l| *l == label).count() == 1;
        let base = format!("{LISTS}.entrant_list[_metadata_={list}]");
        let (key, select) = if unique {
            (
                format!("{list}/{label}"),
                format!("{base}.entrant[_metadata_={label}]"),
            )
        } else {
            (format!("{list}/#{i}"), format!("{base}.entrant_{i}"))
        };
        let reference = db.field(r, "entrant_reference");
        let override_driver = db.field(r, "driver");
        let driver = if !override_driver.is_empty() {
            override_driver.clone()
        } else {
            pool.get(&reference).cloned().unwrap_or_default()
        };
        let mut look = db.field(r, "driver_customisation");
        if look.is_empty() {
            let entry = if reference.is_empty() { &driver } else { &reference };
            if let Some(p) = db.find(POOL, "entrant", entry) {
                look = db.field(&p, "driver_customisation");
            }
        }
        out.push((
            team,
            Seat {
                key,
                select,
                row: r.clone(),
                position: db.int(r, "team_position").unwrap_or(0),
                reference,
                override_driver,
                driver,
                car_number: db.int(r, "car_number").unwrap_or(255),
                look,
                vehicle: db.field(r, "vehicle"),
            },
        ));
    }
    out
}

/// The grids whose careers load lists of their own beside them.
const CAREER_GRIDS: [&str; 2] = ["f1_2026", "f1_2025"];

/// The seats of every list a career of `grid` loads beside it: the lists that take the
/// grid by reference, and every list those take, without the grid's own.
fn career_seats(
    db: &Db,
    lists: &HashMap<String, String>,
    pool: &HashMap<String, String>,
    grid: &str,
) -> Vec<Seat> {
    let own = |l: &str| l == grid || l.strip_prefix(grid).is_some_and(|r| r.starts_with("_with_"));
    let refs = |row: &str| -> Vec<String> {
        db.field(row, "entrant_list_references")
            .split(',')
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let mut queue: Vec<String> = lists
        .iter()
        .filter(|(l, row)| !own(l) && refs(row).iter().any(|r| r == grid))
        .map(|(l, _)| l.clone())
        .collect();
    let mut loaded = BTreeSet::new();
    while let Some(label) = queue.pop() {
        let Some(row) = lists.get(&label) else { continue };
        if !own(&label) && loaded.insert(label) {
            queue.extend(refs(row));
        }
    }
    loaded
        .iter()
        .flat_map(|l| seats_of(db, &lists[l], l, pool))
        .map(|(_, seat)| seat)
        .collect()
}

pub fn catalog(world: &World) -> Catalog {
    let db = &world.db;
    let mut pool_driver: HashMap<String, String> = HashMap::new();
    for r in db.rows(POOL, "entrant") {
        pool_driver.insert(db.field(&r, "_metadata_"), db.field(&r, "driver"));
    }
    let mut team_rows: HashMap<String, String> = HashMap::new();
    let mut key_uses: HashMap<String, usize> = HashMap::new();
    for r in db.rows(TEAMS, "team") {
        team_rows.insert(db.field(&r, "_metadata_"), r.clone());
        for (field, _) in NAME_FIELDS {
            let key = db.field(&r, field);
            if !key.is_empty() {
                *key_uses.entry(key).or_default() += 1;
            }
        }
    }
    let lists: HashMap<String, String> = db
        .rows(LISTS, "entrant_list")
        .into_iter()
        .map(|r| (db.field(&r, "_metadata_"), r))
        .collect();
    let labelled = |container: &str, row: &str| -> HashMap<String, String> {
        db.rows(container, row)
            .into_iter()
            .map(|r| (db.field(&r, "_metadata_"), r))
            .collect()
    };
    let vehicles = labelled(VEHICLES, "vehicle");
    let vehicle_packages = labelled(VEHICLE_PACKAGES, "vehicle_package");

    let mut order: Vec<(String, String, Option<String>)> = BASE
        .iter()
        .filter(|(l, _)| lists.contains_key(*l))
        .map(|(l, t)| (l.to_string(), t.to_string(), None))
        .collect();
    let mut added: Vec<(&String, &String)> = world.list_origin.iter().collect();
    added.sort();
    for (label, addon) in added {
        let Some(row) = lists.get(label) else { continue };
        let title = world
            .text(&db.field(row, "display_name"))
            .unwrap_or_else(|| title_case(label));
        order.push((label.clone(), title, Some(addon.clone())));
    }

    let new_team = |team_label: &str, seat: Seat, optional: Option<String>| -> Option<Team> {
        let trow = team_rows.get(team_label)?;
        let names = NAME_FIELDS
            .iter()
            .map(|(field, part)| {
                let key = db.field(trow, field);
                NameField {
                    field,
                    part,
                    value: world.text(&key).unwrap_or_default(),
                    shared: key_uses.get(&key).copied().unwrap_or(0) > 1,
                    key,
                }
            })
            .collect();
        Some(Team {
            label: team_label.to_owned(),
            row: trow.clone(),
            names,
            timing: db.field(trow, "timing_tower_texture_path"),
            colours: COLOUR_FIELDS
                .iter()
                .map(|(f, _)| (*f, decode_colour(&db.field(trow, f))))
                .collect(),
            seats: vec![seat],
            boss: db.field(trow, "team_boss"),
            optional,
            registry: world.registry_teams.get(team_label).map(|r| r.addon.clone()),
            cars: Vec::new(),
        })
    };

    let mut grids = Vec::new();
    for (label, title, origin) in order {
        let row = &lists[&label];
        let mut seats = Vec::new();
        let refs = db.field(row, "entrant_list_references");
        for r in refs.split(',').map(str::trim).filter(|r| !r.is_empty()) {
            if let Some(rrow) = lists.get(r) {
                seats.extend(seats_of(db, rrow, r, &pool_driver));
            }
        }
        seats.extend(seats_of(db, row, &label, &pool_driver));
        let mut teams: Vec<Team> = Vec::new();
        // The optional teams of a grid live in lists of their own that take the
        // grid by reference, such as f1_2025_with_konnersport.
        let mut optional: Vec<&String> = lists
            .keys()
            .filter(|l| {
                l.strip_prefix(label.as_str())
                    .is_some_and(|rest| rest.starts_with("_with_"))
            })
            .collect();
        optional.sort();
        let extra: Vec<(String, Seat, Option<String>)> = optional
            .into_iter()
            .flat_map(|o| {
                seats_of(db, &lists[o], o, &pool_driver)
                    .into_iter()
                    .map(move |(t, s)| (t, s, Some(o.clone())))
            })
            .collect();
        let all = seats.into_iter().map(|(t, s)| (t, s, None)).chain(extra);
        for (team_label, seat, optional) in all {
            if let Some(t) = teams.iter_mut().find(|t| t.label == team_label) {
                t.seats.push(seat);
                continue;
            }
            let Some(t) = new_team(&team_label, seat, optional) else {
                continue;
            };
            teams.push(t);
        }
        for t in &mut teams {
            t.seats.sort_by_key(|s| s.position);
            let mut labels: Vec<&String> = Vec::new();
            for s in t.seats.iter().filter(|s| !s.vehicle.is_empty()) {
                if !labels.contains(&&s.vehicle) {
                    labels.push(&s.vehicle);
                }
            }
            t.cars = labels
                .into_iter()
                .filter_map(|v| {
                    let row = vehicles.get(v)?;
                    Some(Car {
                        vehicle: v.clone(),
                        engine: db.field(row, "engine"),
                        engine_name: world
                            .text(&db.field(row, "engine_name_override"))
                            .filter(|n| !n.is_empty()),
                        archive: car_archive(db, &vehicle_packages, row),
                    })
                })
                .collect();
        }
        if teams.is_empty() {
            continue;
        }
        let standings = db.field(row, "previous_season_driver_standings");
        let top = db
            .find("entrants.standings", "standings", &standings)
            .and_then(|st| {
                db.rows(&st, "driver_reference")
                    .first()
                    .map(|r| db.field(r, "driver"))
            });
        grids.push(Grid {
            champion: top,
            ui_path: db.field(row, "ui_path"),
            package: world.packages.get(&label).map(|p| p.id.clone()),
            label,
            title,
            origin,
            teams,
        });
    }
    let mut packaged: Vec<(&String, &Package)> = world
        .packages
        .iter()
        .filter(|(label, _)| !lists.contains_key(*label))
        .collect();
    packaged.sort_by_key(|(label, _)| *label);
    for (label, package) in packaged {
        let grid = package_grid(label, package, |team, seat| new_team(team, seat, None));
        grids.extend(grid);
    }
    let drivers = drivers(world);
    for g in &mut grids {
        if g.champion
            .as_ref()
            .is_some_and(|c| !drivers.get(c).is_some_and(|d| d.number_one))
        {
            g.champion = None;
        }
    }
    let mut nations: Vec<Nation> = db
        .rows("entrants.nationality", "nationality")
        .iter()
        .filter_map(|r| {
            let label = db.field(r, "_metadata_");
            (!label.is_empty() && label != "default").then(|| Nation {
                name: world
                    .text(&db.field(r, "language_string"))
                    .unwrap_or_else(|| title_case(&label)),
                label,
            })
        })
        .collect();
    nations.sort_by_key(|n| n.name.to_lowercase());
    let mut drivers = drivers;
    for folder in db.rows("entrants.driver_customisations", "folder") {
        let folder_label = db.field(&folder, "_metadata_");
        for r in db.rows(&folder, "preloaded_driver_customisation_properties") {
            let label = db.field(&r, "_metadata_");
            let Some(d) = drivers.get_mut(&db.field(&r, "linked_driver_stat_id")) else {
                continue;
            };
            if label.is_empty() {
                continue;
            }
            d.looks.push(Look {
                select: format!(
                    "entrants.driver_customisations.folder[_metadata_={folder_label}].preloaded_driver_customisation_properties[_metadata_={label}]"
                ),
                helmet: db.field(&r, "helmet"),
                stock: world.stock_looks.contains(&label),
                label,
            });
        }
    }
    let helmets = helmets(db, &drivers);
    let principals = principals(world, &grids);
    let careers = CAREER_GRIDS
        .iter()
        .map(|l| (l.to_string(), career_seats(db, &lists, &pool_driver, l)))
        .collect();
    Catalog {
        careers,
        grids,
        drivers,
        nations,
        helmets,
        principals,
        engines: engines(world),
    }
}

/// The characters whose job is running a team, and anyone a team has as its
/// principal. A character whose name key a later principal took, such as McLaren's
/// key now reading Andrea Stella for Andreas Seidl too, is named from his label.
fn principals(world: &World, grids: &[Grid]) -> Vec<Principal> {
    let db = &world.db;
    let bosses: HashSet<&str> = grids
        .iter()
        .flat_map(|g| &g.teams)
        .map(|t| t.boss.as_str())
        .collect();
    let rows: Vec<(String, String, String)> = db
        .rows("entrants.characters", "character")
        .iter()
        .filter_map(|r| {
            let label = db.field(r, "_metadata_");
            let role = db.field(r, "job_role");
            if label.is_empty()
                || !(role.contains("boss") || role.contains("principal") || bosses.contains(label.as_str()))
            {
                return None;
            }
            Some((label, db.field(r, "full_name"), role))
        })
        .collect();
    let texts: Vec<Option<String>> = rows
        .iter()
        .map(|(_, key, _)| {
            world
                .text(key)
                .map(|n| n.trim().to_owned())
                .filter(|n| !n.is_empty())
        })
        .collect();
    let mut name_uses: HashMap<&str, usize> = HashMap::new();
    for t in texts.iter().flatten() {
        *name_uses.entry(t.as_str()).or_default() += 1;
    }
    // Letters only, so "andreas_seidl" and "Andreas Seidl" match.
    let bare = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_lowercase()
    };
    let mut out: Vec<Principal> = rows
        .iter()
        .zip(&texts)
        .map(|((label, key, _), text)| {
            let renamed = text
                .as_deref()
                .is_some_and(|t| name_uses[t] > 1 && bare(t) != bare(label));
            let name = match text {
                Some(t) if !renamed => t.clone(),
                _ => title_case(label),
            };
            Principal {
                label: label.clone(),
                name,
                key: key.clone(),
                renamed,
            }
        })
        .collect();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for p in &out {
        *seen.entry(p.name.clone()).or_default() += 1;
    }
    for p in &mut out {
        if seen[&p.name] > 1 {
            p.name = format!("{} · {}", p.name, title_case(&p.label));
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Every helmet design, named after the driver and the team kit it belongs to.
fn helmets(db: &crate::grid::db::Db, drivers: &BTreeMap<String, Driver>) -> Vec<Helmet> {
    let mut out: Vec<Helmet> = db
        .rows("customisation.custom_avatar.helmets", "Helmet")
        .iter()
        .filter_map(|r| {
            let label = db.field(r, "_metadata_");
            if label.is_empty() {
                return None;
            }
            let name = match label
                .split_once('-')
                .and_then(|(y, rest)| Some((y, rest.split_once('_')?)))
            {
                Some((_, (team, who))) => {
                    let who = drivers.get(who).map_or_else(|| title_case(who), Driver::name);
                    let year = year_of(&label);
                    let year = if year > 0 {
                        format!(" {year}")
                    } else {
                        String::new()
                    };
                    format!("{who} · {}{year}", title_case(team))
                }
                None => title_case(&label),
            };
            Some(Helmet { label, name })
        })
        .collect();
    out.sort_by_key(|h| h.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use swofty_formats::gvdb::{Gvdb, Record};

    use super::*;

    #[test]
    fn a_career_loads_every_list_beside_its_grid() {
        let mut records = Vec::new();
        let mut lists = HashMap::new();
        for (i, (label, refs, drivers)) in [
            ("f1_2026", "", &["ocon"][..]),
            (
                "f1_career_2026",
                "f1_2026,f1_career_2026_reserves,career_f2_2025_for_f1_2026",
                &[][..],
            ),
            ("f1_career_2026_reserves", "", &["letourneau"][..]),
            ("career_f2_2025_for_f1_2026", "", &["beganovic"][..]),
            ("f2_2025", "", &["browning"][..]),
        ]
        .into_iter()
        .enumerate()
        {
            let row = format!("{LISTS}.entrant_list_{i}");
            let mut put = |field: String, value: &str| {
                records.push(swofty_formats::gvdb::Record::new(
                    &format!("{row}.{field}"),
                    2,
                    value,
                ));
            };
            put("entrant_list_references".into(), refs);
            put("_entrant_instancecount_".into(), &drivers.len().to_string());
            for (j, d) in drivers.iter().enumerate() {
                put(format!("entrant_{j}.team"), "haas_26");
                put(format!("entrant_{j}.driver"), d);
            }
            lists.insert(label.to_owned(), row.clone());
        }
        let db = Db::new(swofty_formats::gvdb::Gvdb::new(records));
        let drivers: Vec<String> = career_seats(&db, &lists, &HashMap::new(), "f1_2026")
            .into_iter()
            .map(|s| s.driver)
            .collect();
        assert_eq!(drivers, ["beganovic", "letourneau"]);
    }

    /// How the grids read a record before the records had an index of their own: through
    /// one built here, in which the last record of a key counts.
    fn last_records(records: &[Record]) -> Vec<Record> {
        let index: HashMap<u64, usize> = records.iter().enumerate().map(|(i, r)| (r.key, i)).collect();
        let mut last: Vec<usize> = index.into_values().collect();
        last.sort_unstable();
        last.into_iter().map(|i| records[i].clone()).collect()
    }

    /// A 2026 grid of two teams, a list its career loads beside it and what they name.
    fn grid_records() -> Vec<Record> {
        let mut records = Vec::new();
        let mut put = |path: String, value: &str| records.push(Record::new(&path, 2, value));
        put(format!("{LISTS}._entrant_list_instancecount_"), "2");
        for (i, (label, refs, seats)) in [
            (
                "f1_2026",
                "",
                &[
                    ("haas_26", "ocon"),
                    ("haas_26", "bearman"),
                    ("audi_26", "bortoleto"),
                ][..],
            ),
            ("f1_career_2026", "f1_2026", &[("audi_26", "hulkenberg")][..]),
        ]
        .into_iter()
        .enumerate()
        {
            let row = format!("{LISTS}.entrant_list_{i}");
            put(format!("{row}._metadata_"), label);
            put(format!("{row}.entrant_list_references"), refs);
            put(format!("{row}._entrant_instancecount_"), &seats.len().to_string());
            for (j, (team, driver)) in seats.iter().enumerate() {
                put(format!("{row}.entrant_{j}._metadata_"), driver);
                put(format!("{row}.entrant_{j}.team"), team);
                put(format!("{row}.entrant_{j}.entrant_reference"), driver);
                put(format!("{row}.entrant_{j}.team_position"), &j.to_string());
                put(format!("{row}.entrant_{j}.vehicle"), team);
            }
        }
        let drivers = ["ocon", "bearman", "bortoleto", "hulkenberg"];
        put(format!("{POOL}._entrant_instancecount_"), "4");
        put(format!("{DRIVERS}._driver_instancecount_"), "4");
        for (i, driver) in drivers.into_iter().enumerate() {
            put(format!("{POOL}.entrant_{i}._metadata_"), driver);
            put(format!("{POOL}.entrant_{i}.driver"), driver);
            put(format!("{DRIVERS}.driver_{i}._metadata_"), driver);
            put(format!("{DRIVERS}.driver_{i}.last_name"), driver);
        }
        put(format!("{TEAMS}._team_instancecount_"), "2");
        put(format!("{VEHICLES}._vehicle_instancecount_"), "2");
        for (i, team) in ["haas_26", "audi_26"].into_iter().enumerate() {
            put(format!("{TEAMS}.team_{i}._metadata_"), team);
            put(format!("{TEAMS}.team_{i}.team_boss"), &format!("boss_{team}"));
            put(format!("{VEHICLES}.vehicle_{i}._metadata_"), team);
            put(
                format!("{VEHICLES}.vehicle_{i}.engine"),
                &format!("engine_{team}"),
            );
        }
        records
    }

    fn shown(records: Vec<Record>) -> String {
        let world = World {
            db: Db::new(Gvdb::new(records)),
            ..crate::grid::ops::tests::bare_world()
        };
        let c = catalog(&world);
        format!(
            "{:#?}",
            (
                &c.grids,
                &c.drivers,
                &c.nations,
                &c.helmets,
                &c.principals,
                &c.engines,
                &c.careers
            )
        )
    }

    #[test]
    fn the_grids_are_what_an_index_of_the_last_records_gave() {
        let once = grid_records();
        let grids = shown(once.clone());
        assert!(grids.contains("bortoleto") && grids.contains("hulkenberg"));
        assert_eq!(grids, shown(last_records(&once)));

        // Each of these keys is in the database a second time, one of them a third.
        let seat = format!("{LISTS}.entrant_list_0.entrant_0");
        let mut twice = once.clone();
        twice.insert(
            0,
            Record::new(&format!("{TEAMS}.team_1.team_boss"), 2, "first_boss"),
        );
        twice.extend([
            Record::new(&format!("{seat}.team"), 2, "alpine_26"),
            Record::new(&format!("{seat}.team"), 2, "audi_26"),
            Record::new(&format!("{TEAMS}.team_0._metadata_"), 2, "haas_26_again"),
            Record::new(&format!("{LISTS}.entrant_list_1._entrant_instancecount_"), 0, "0"),
        ]);
        let grids = shown(twice.clone());
        assert_ne!(grids, shown(once));
        assert!(!grids.contains("first_boss") && !grids.contains("alpine_26"));
        assert_eq!(grids, shown(last_records(&twice)));
    }

    #[test]
    fn engines_carry_their_era() {
        assert_eq!(engine_name("Mercedes_2026", "Mercedes-AMG"), "Mercedes-AMG 2026");
        assert_eq!(engine_name("Mercedes", "Mercedes"), "Mercedes 2025");
        assert_eq!(engine_name("mes_toyota", "Toyota Racing"), "Toyota Racing 2025");
        assert_eq!(
            engine_name("mes_toyota_2026", "Toyota Racing"),
            "Toyota Racing 2026"
        );
        assert_eq!(
            engine_name("Ferrari_F1_V8_2009-2013", "Ferrari"),
            "Ferrari V8 2009–2013"
        );
        assert_eq!(engine_name("BWT Mercedes", "BWT Mercedes"), "BWT Mercedes");
        assert_eq!(engine_name("ms14_renault", "Renault"), "Renault 2014");
        assert_eq!(engine_name("cs16_ferrari", "Ferrari"), "Ferrari 2016");
        assert_eq!(engine_name("classic_car", "Classic"), "Classic");
    }

    #[test]
    fn names_split_at_the_last_word_or_a_particle() {
        let split = |n: &str| split_name(n);
        assert_eq!(
            split("Christian Lundgaard"),
            ("Christian".into(), "Lundgaard".into())
        );
        assert_eq!(split("Nyck de Vries"), ("Nyck".into(), "de Vries".into()));
        assert_eq!(
            split("Juan Pablo Montoya"),
            ("Juan Pablo".into(), "Montoya".into())
        );
        assert_eq!(split("Prost"), (String::new(), "Prost".into()));
    }

    #[test]
    fn colours_go_both_ways() {
        assert_eq!(decode_colour("-1997016").as_deref(), Some("#E18728"));
        assert_eq!(encode_colour("#e18728").as_deref(), Some("-1997016"));
        assert_eq!(decode_colour("-16723266.0").as_deref(), Some("#00D2BE"));
        assert_eq!(encode_colour("12345"), None);
    }

    #[test]
    fn generic_faces_are_told_apart_from_scanned_heads() {
        assert!(is_generic_head("male_ls144"));
        assert!(is_generic_head("female_ls493_malerig"));
        assert!(!is_generic_head("max_verstappen"));
        assert!(!is_generic_head("male_lsx"));
    }

    #[test]
    fn a_package_without_a_database_list_makes_a_grid_of_its_own() {
        use crate::grid::world::{PackageSeat, PackageTeam};
        let seat = |d: &str, n: i64| PackageSeat {
            driver: d.into(),
            number: n,
            look: String::new(),
        };
        let package = Package {
            id: "swofty.swofty-seasons-2015/sw_2015".into(),
            addon: "SWOFTY 2015".into(),
            title: Some("SWOFTY 2015".into()),
            teams: Vec::new(),
            entries: vec![PackageTeam {
                key: "mercedes".into(),
                team: "sw15_mercedes".into(),
                seats: vec![seat("lewis_hamilton", 44), seat("sw16_rosberg", 6)],
            }],
        };
        let blank = |label: &str, seat: Seat| Team {
            label: label.into(),
            row: String::new(),
            names: Vec::new(),
            timing: String::new(),
            colours: Vec::new(),
            seats: vec![seat],
            boss: String::new(),
            optional: None,
            registry: None,
            cars: Vec::new(),
        };
        let g = package_grid("sw_f1_2015", &package, |t, s| Some(blank(t, s))).unwrap();
        assert_eq!(g.label, "sw_f1_2015");
        assert_eq!(g.origin.as_deref(), Some("SWOFTY 2015"));
        assert_eq!(g.package.as_deref(), Some("swofty.swofty-seasons-2015/sw_2015"));
        let seats = &g.teams[0].seats;
        assert_eq!(seats[1].driver, "sw16_rosberg");
        assert_eq!(seats[1].car_number, 6);
        assert_ne!(seats[0].key, seats[1].key);
        assert!(package_grid("x", &package, |_, _| None).is_none());
    }

    #[test]
    fn a_registered_driver_keeps_the_pool_entrant_that_seats_him() {
        let d = RegistryDriver {
            addon: "SWOFTY 2016".into(),
            first: "Nico".into(),
            last: "ROSBERG".into(),
            code: "ROS".into(),
            nation: "germany".into(),
            number: 6,
            head: String::new(),
        };
        assert_eq!(
            registry_driver("sw16_rosberg", &d, Some("swp-sw16_rosberg".into()))
                .pool
                .as_deref(),
            Some("swp-sw16_rosberg")
        );
        assert!(registry_driver("sw16_rosberg", &d, None).pool.is_none());
    }
}
