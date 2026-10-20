use rand::{Rng, SeedableRng, rngs::SmallRng};
use std::{collections::HashMap, path::PathBuf};

pub const ICON_SIZE: f32 = 66.0;
pub const WALL_WIDTH: f32 = 48.0;
pub const WALL_HEIGHT: f32 = 48.0;
pub const WALL_CONTACT_DISTANCE: f32 = 38.0;
pub const TOWER_WIDTH: f32 = 48.0;
pub const TOWER_HEIGHT: f32 = 48.0;
const TOWER_FIRE_COOLDOWN: f32 = 1.0;
const SWAT_RADIUS: f32 = 54.0;
const MOUSE_DAMAGE: f32 = 22.0;
const HEAL_RADIUS: f32 = 48.0;
pub const RIFT_MAX_HEALTH: f32 = 176.0;
const RIFT_CLICK_RADIUS: f32 = 48.0;
const RIFT_SPAWN_INTERVAL: f32 = 2.0;
const LOCAL_TARGET_RADIUS: f32 = 78.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn distance(self, other: Self) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
    pub fn normalized_to(self, target: Self) -> Self {
        let (dx, dy) = (target.x - self.x, target.y - self.y);
        let length = (dx * dx + dy * dy).sqrt().max(0.001);
        Self::new(dx / length, dy / length)
    }
}

#[derive(Clone, Debug)]
pub struct DesktopItem {
    pub path: PathBuf,
    pub display_name: String,
    pub is_tower: bool,
    pub is_wall: bool,
    pub position: Option<Vec2>,
}

#[derive(Clone, Debug)]
pub struct DesktopIcon {
    pub position: Vec2,
    pub integrity: f32,
    pub path: Option<PathBuf>,
    pub is_tower: bool,
    pub cooldown: f32,
    pub infection: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VirusKind {
    Grunt,
    Runner,
    Tank,
    Spitter,
    Flashbang,
    Boss,
}

#[derive(Clone, Debug)]
pub struct Virus {
    pub position: Vec2,
    pub health: f32,
    pub max_health: f32,
    pub wobble: f32,
    pub kind: VirusKind,
    pub attack_cooldown: f32,
}

impl Virus {
    fn new(kind: VirusKind, position: Vec2, wave: u32) -> Self {
        let scaling = 1.0 + wave.saturating_sub(1) as f32 * 0.08;
        let base_health = match kind {
            VirusKind::Grunt => 105.0,
            VirusKind::Runner => 62.0,
            VirusKind::Tank => 310.0,
            VirusKind::Spitter => 145.0,
            VirusKind::Flashbang => 90.0,
            VirusKind::Boss => 1_350.0 + wave as f32 * 55.0,
        };
        let max_health = if kind == VirusKind::Boss {
            base_health
        } else {
            base_health * scaling
        };
        Self {
            position,
            health: max_health,
            max_health,
            wobble: 0.0,
            kind,
            attack_cooldown: if kind == VirusKind::Spitter { 1.2 } else { 2.4 },
        }
    }

    pub fn radius(&self) -> f32 {
        match self.kind {
            VirusKind::Grunt => 15.0,
            VirusKind::Runner => 11.0,
            VirusKind::Tank => 22.0,
            VirusKind::Spitter => 17.0,
            VirusKind::Flashbang => 14.0,
            VirusKind::Boss => 33.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Rift {
    pub position: Vec2,
    pub age: f32,
    pub health: f32,
    pub spawn_timer: f32,
}

impl Rift {
    fn new(position: Vec2) -> Self {
        Self {
            position,
            age: 0.0,
            health: RIFT_MAX_HEALTH,
            spawn_timer: RIFT_SPAWN_INTERVAL,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub from: Vec2,
    pub to: Vec2,
    pub age: f32,
}

#[derive(Clone, Debug)]
pub struct InfectionShot {
    pub position: Vec2,
    pub target: Vec2,
    target_kind: InfectionTarget,
}

#[derive(Clone, Debug)]
enum InfectionTarget {
    Icon(Option<PathBuf>),
    Tower(Option<PathBuf>),
    Wall(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Tower {
    pub position: Vec2,
    pub cooldown: f32,
    pub integrity: f32,
    pub infection: f32,
    pub source_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Wall {
    pub position: Vec2,
    pub integrity: f32,
    pub infection: f32,
    pub source_path: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildKind {
    Tower,
    Wall,
}

#[derive(Clone, Copy, Debug)]
enum LocalTarget {
    Wall(usize, Vec2),
    Tower(usize, Vec2),
    Icon(usize, Vec2),
}

#[derive(Clone, Copy, Debug)]
enum HealTarget {
    Icon(usize),
    Tower(usize),
    Wall(usize),
}

#[derive(Clone, Debug)]
pub struct BuildSite {
    pub position: Vec2,
    pub progress: f32,
    pub source_path: Option<PathBuf>,
    pub kind: BuildKind,
}

pub struct Game {
    pub width: f32,
    pub height: f32,
    pub icons: Vec<DesktopIcon>,
    pub viruses: Vec<Virus>,
    pub rifts: Vec<Rift>,
    pub shots: Vec<Shot>,
    pub infection_shots: Vec<InfectionShot>,
    pub towers: Vec<Tower>,
    pub walls: Vec<Wall>,
    pub build_sites: Vec<BuildSite>,
    pub mouse: Vec2,
    pub mouse_flash: f32,
    pub heal_flash: f32,
    pub score: u32,
    pub wave: u32,
    pub game_over: bool,
    pub victory: bool,
    pub flashbang_timer: f32,
    pub pending_build_sources: Vec<PathBuf>,
    pub pending_destroyed: Vec<PathBuf>,
    desktop_mode: bool,
    spawn_timer: f32,
    elapsed: f32,
    last_boss_wave: u32,
    first_boss_defeated: bool,
    ending_elapsed: f32,
    rng: SmallRng,
}

impl Game {
    pub fn new(width: f32, height: f32) -> Self {
        let mut game = Self {
            width,
            height,
            icons: Vec::new(),
            viruses: Vec::new(),
            rifts: Vec::new(),
            shots: Vec::new(),
            infection_shots: Vec::new(),
            towers: Vec::new(),
            walls: Vec::new(),
            build_sites: Vec::new(),
            mouse: Vec2::default(),
            mouse_flash: 0.0,
            heal_flash: 0.0,
            score: 0,
            wave: 1,
            game_over: false,
            victory: false,
            flashbang_timer: 0.0,
            pending_build_sources: Vec::new(),
            pending_destroyed: Vec::new(),
            desktop_mode: false,
            spawn_timer: 12.0,
            elapsed: 0.0,
            last_boss_wave: 0,
            first_boss_defeated: false,
            ending_elapsed: 0.0,
            rng: SmallRng::from_os_rng(),
        };
        game.rebuild_icons();
        game
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
        if !self.desktop_mode {
            self.rebuild_icons();
        }
    }

    pub fn restart(&mut self) {
        self.viruses.clear();
        self.rifts.clear();
        self.shots.clear();
        self.infection_shots.clear();
        self.towers.clear();
        self.walls.clear();
        self.build_sites.clear();
        self.pending_build_sources.clear();
        self.pending_destroyed.clear();
        self.score = 0;
        self.wave = 1;
        self.elapsed = 0.0;
        self.last_boss_wave = 0;
        self.first_boss_defeated = false;
        self.spawn_timer = 12.0;
        self.game_over = false;
        self.victory = false;
        self.flashbang_timer = 0.0;
        self.ending_elapsed = 0.0;
        for icon in &mut self.icons {
            icon.integrity = 100.0;
            icon.cooldown = 0.0;
            icon.infection = 0.0;
        }
    }

    pub fn sync_desktop(&mut self, items: Vec<DesktopItem>) {
        self.desktop_mode = true;
        let previous: HashMap<PathBuf, (f32, f32, f32)> = self
            .icons
            .iter()
            .filter_map(|icon| {
                icon.path
                    .clone()
                    .map(|path| (path, (icon.integrity, icon.cooldown, icon.infection)))
            })
            .collect();
        let rows = ((self.height - 110.0).max(100.0) / 94.0)
            .floor()
            .clamp(3.0, 9.0) as usize;
        for (index, item) in items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.is_tower || item.is_wall)
        {
            let already_converted = (item.is_tower
                && self
                    .towers
                    .iter()
                    .any(|tower| tower.source_path.as_ref() == Some(&item.path)))
                || (item.is_wall && self.walls.iter().any(|wall| wall.source_path == item.path))
                || self
                    .build_sites
                    .iter()
                    .any(|site| site.source_path.as_ref() == Some(&item.path));
            if !already_converted {
                let column = index / rows;
                let row = index % rows;
                let position = item.position.unwrap_or_else(|| {
                    Vec2::new(
                        28.0 + column as f32 * 92.0 + ICON_SIZE * 0.5,
                        32.0 + row as f32 * 94.0 + ICON_SIZE * 0.5,
                    )
                });
                self.build_sites.push(BuildSite {
                    position,
                    progress: 0.0,
                    source_path: Some(item.path.clone()),
                    kind: if item.is_wall {
                        BuildKind::Wall
                    } else {
                        BuildKind::Tower
                    },
                });
                self.pending_build_sources.push(item.path.clone());
            }
        }
        self.icons = items
            .into_iter()
            .filter(|item| !item.is_tower && !item.is_wall)
            .enumerate()
            .map(|(index, item)| {
                let (integrity, cooldown, infection) = previous
                    .get(&item.path)
                    .copied()
                    .unwrap_or((100.0, 0.0, 0.0));
                let column = index / rows;
                let row = index % rows;
                DesktopIcon {
                    position: item.position.unwrap_or_else(|| {
                        Vec2::new(
                            28.0 + column as f32 * 92.0 + ICON_SIZE * 0.5,
                            32.0 + row as f32 * 94.0 + ICON_SIZE * 0.5,
                        )
                    }),
                    integrity,
                    path: Some(item.path),
                    is_tower: item.is_tower,
                    cooldown,
                    infection,
                }
            })
            .collect();
        self.update_game_over();
    }

    fn update_infection_shots(&mut self, dt: f32) {
        let mut active = Vec::new();
        for mut shot in std::mem::take(&mut self.infection_shots) {
            let distance = shot.position.distance(shot.target);
            let step = 270.0 * dt;
            if distance <= step + 5.0 {
                match &shot.target_kind {
                    InfectionTarget::Icon(path) => {
                        let target_index = path
                            .as_ref()
                            .and_then(|path| {
                                self.icons
                                    .iter()
                                    .position(|icon| icon.path.as_ref() == Some(path))
                            })
                            .or_else(|| nearest_icon_to(&self.icons, shot.target));
                        if let Some(index) = target_index
                            && self.icons[index].integrity > 0.0
                        {
                            self.icons[index].infection =
                                (self.icons[index].infection + 42.0).min(100.0);
                        }
                    }
                    InfectionTarget::Tower(path) => {
                        let target_index = path
                            .as_ref()
                            .and_then(|path| {
                                self.towers
                                    .iter()
                                    .position(|tower| tower.source_path.as_ref() == Some(path))
                            })
                            .or_else(|| nearest_tower_to(&self.towers, shot.target));
                        if let Some(index) = target_index
                            && self.towers[index].integrity > 0.0
                        {
                            self.towers[index].infection =
                                (self.towers[index].infection + 42.0).min(100.0);
                        }
                    }
                    InfectionTarget::Wall(path) => {
                        let target_index = self
                            .walls
                            .iter()
                            .position(|wall| &wall.source_path == path)
                            .or_else(|| nearest_wall_to(&self.walls, shot.target));
                        if let Some(index) = target_index
                            && self.walls[index].integrity > 0.0
                        {
                            self.walls[index].infection =
                                (self.walls[index].infection + 42.0).min(100.0);
                        }
                    }
                }
                continue;
            }
            let direction = shot.position.normalized_to(shot.target);
            shot.position.x += direction.x * step;
            shot.position.y += direction.y * step;
            active.push(shot);
        }
        self.infection_shots = active;
    }

    fn roll_virus_kind(&mut self) -> VirusKind {
        let roll = self.rng.random_range(0..100);
        if self.first_boss_defeated && roll < 3 {
            VirusKind::Flashbang
        } else if self.wave >= 4 && roll < 20 {
            VirusKind::Spitter
        } else if self.wave >= 3 && roll < 42 {
            VirusKind::Tank
        } else if self.wave >= 2 && roll < 68 {
            VirusKind::Runner
        } else {
            VirusKind::Grunt
        }
    }

    fn rebuild_icons(&mut self) {
        let old_health: Vec<f32> = self.icons.iter().map(|icon| icon.integrity).collect();
        self.icons.clear();
        let rows = ((self.height - 110.0).max(100.0) / 94.0)
            .floor()
            .clamp(3.0, 9.0) as usize;
        for column in 0..2 {
            for row in 0..rows {
                let index = column * rows + row;
                self.icons.push(DesktopIcon {
                    position: Vec2::new(28.0 + column as f32 * 92.0, 32.0 + row as f32 * 94.0),
                    integrity: old_health.get(index).copied().unwrap_or(100.0),
                    path: None,
                    is_tower: false,
                    cooldown: 0.0,
                    infection: 0.0,
                });
            }
        }
    }

    pub fn click_mouse(&mut self) {
        if self.game_over || self.victory {
            return;
        }
        let heal_target = self
            .icons
            .iter()
            .enumerate()
            .filter(|(_, icon)| icon.integrity > 0.0 && icon.infection > 0.0)
            .map(|(index, icon)| (icon.position.distance(self.mouse), HealTarget::Icon(index)))
            .chain(
                self.towers
                    .iter()
                    .enumerate()
                    .filter(|(_, tower)| tower.integrity > 0.0 && tower.infection > 0.0)
                    .map(|(index, tower)| {
                        (
                            tower.position.distance(self.mouse),
                            HealTarget::Tower(index),
                        )
                    }),
            )
            .chain(
                self.walls
                    .iter()
                    .enumerate()
                    .filter(|(_, wall)| wall.integrity > 0.0 && wall.infection > 0.0)
                    .map(|(index, wall)| {
                        (wall.position.distance(self.mouse), HealTarget::Wall(index))
                    }),
            )
            .filter(|(distance, _)| *distance <= HEAL_RADIUS)
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, target)| target);
        if let Some(target) = heal_target {
            match target {
                HealTarget::Icon(index) => {
                    self.icons[index].infection = (self.icons[index].infection - 38.0).max(0.0);
                }
                HealTarget::Tower(index) => {
                    self.towers[index].infection = (self.towers[index].infection - 38.0).max(0.0);
                }
                HealTarget::Wall(index) => {
                    self.walls[index].infection = (self.walls[index].infection - 38.0).max(0.0);
                }
            }
            self.heal_flash = 0.18;
            self.mouse_flash = 0.0;
            return;
        }

        if let Some((index, _)) = self
            .rifts
            .iter()
            .enumerate()
            .filter(|(_, rift)| rift.health > 0.0)
            .map(|(index, rift)| (index, rift.position.distance(self.mouse)))
            .filter(|(_, distance)| *distance <= RIFT_CLICK_RADIUS)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
        {
            self.rifts[index].health -= MOUSE_DAMAGE;
            self.rifts.retain(|rift| rift.health > 0.0);
            self.mouse_flash = 0.12;
            self.heal_flash = 0.0;
            return;
        }

        if let Some((index, _)) = self
            .viruses
            .iter()
            .enumerate()
            .filter(|(_, virus)| virus.health > 0.0)
            .map(|(index, virus)| (index, virus.position.distance(self.mouse) - virus.radius()))
            .filter(|(_, distance)| *distance <= SWAT_RADIUS)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
        {
            self.viruses[index].health -= MOUSE_DAMAGE;
        }
        self.mouse_flash = 0.12;
        self.heal_flash = 0.0;
    }

    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.05);
        self.flashbang_timer = (self.flashbang_timer - dt).max(0.0);
        if self.game_over || self.victory {
            self.ending_elapsed += dt;
            return;
        }
        self.mouse_flash = (self.mouse_flash - dt).max(0.0);
        self.heal_flash = (self.heal_flash - dt).max(0.0);
        self.elapsed += dt;
        self.wave = 1 + (self.elapsed / 25.0) as u32;
        if self.wave <= 10 && self.wave.is_multiple_of(5) && self.last_boss_wave != self.wave {
            self.spawn_boss();
            self.last_boss_wave = self.wave;
        }
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_rift();
            self.spawn_timer = (5.8 - self.wave as f32 * 0.18).max(3.0);
        }
        let mut active_rifts = Vec::new();
        for rift in &mut self.rifts {
            rift.age += dt;
            rift.spawn_timer -= dt;
            if rift.spawn_timer <= 0.0 {
                active_rifts.push(rift.position);
                rift.spawn_timer += RIFT_SPAWN_INTERVAL;
            }
        }
        let mut new_viruses = Vec::with_capacity(active_rifts.len());
        for position in active_rifts {
            let kind = self.roll_virus_kind();
            let mut virus = Virus::new(kind, position, self.wave);
            virus.wobble = self.rng.random_range(0.0..std::f32::consts::TAU);
            new_viruses.push(virus);
        }
        self.viruses.extend(new_viruses);
        self.update_build_sites(dt);
        self.update_towers(dt);

        for icon in &mut self.icons {
            if icon.integrity <= 0.0 || icon.infection <= 0.0 {
                continue;
            }
            let was_alive = icon.integrity > 0.0;
            icon.integrity = (icon.integrity - (1.2 + icon.infection * 0.035) * dt).max(0.0);
            if was_alive
                && icon.integrity <= 0.0
                && let Some(path) = icon.path.clone()
            {
                self.pending_destroyed.push(path);
            }
        }
        for tower in &mut self.towers {
            if tower.integrity > 0.0 && tower.infection > 0.0 {
                tower.integrity = (tower.integrity - (1.5 + tower.infection * 0.05) * dt).max(0.0);
            }
        }
        for wall in &mut self.walls {
            if wall.integrity > 0.0 && wall.infection > 0.0 {
                wall.integrity = (wall.integrity - (2.0 + wall.infection * 0.07) * dt).max(0.0);
            }
        }

        let mut new_infection_shots = Vec::new();
        for virus in &mut self.viruses {
            if virus.health <= 0.0 {
                continue;
            }
            virus.attack_cooldown = (virus.attack_cooldown - dt).max(0.0);
            virus.wobble += dt
                * match virus.kind {
                    VirusKind::Runner => 12.0,
                    VirusKind::Tank | VirusKind::Boss => 4.0,
                    VirusKind::Flashbang => 10.0,
                    _ => 7.0,
                };

            let icon_target = self
                .icons
                .iter()
                .enumerate()
                .filter(|(_, icon)| icon.integrity > 0.0)
                .min_by(|(_, a), (_, b)| {
                    virus
                        .position
                        .distance(a.position)
                        .total_cmp(&virus.position.distance(b.position))
                })
                .map(|(index, icon)| (index, icon.position, icon.path.clone()));

            let infection_target = self
                .walls
                .iter()
                .filter(|wall| wall.integrity > 0.0)
                .min_by(|a, b| {
                    virus
                        .position
                        .distance(a.position)
                        .total_cmp(&virus.position.distance(b.position))
                })
                .map(|wall| {
                    (
                        wall.position,
                        InfectionTarget::Wall(wall.source_path.clone()),
                    )
                })
                .or_else(|| {
                    self.towers
                        .iter()
                        .filter(|tower| tower.integrity > 0.0)
                        .min_by(|a, b| {
                            virus
                                .position
                                .distance(a.position)
                                .total_cmp(&virus.position.distance(b.position))
                        })
                        .map(|tower| {
                            (
                                tower.position,
                                InfectionTarget::Tower(tower.source_path.clone()),
                            )
                        })
                })
                .or_else(|| {
                    icon_target
                        .as_ref()
                        .map(|(_, position, path)| (*position, InfectionTarget::Icon(path.clone())))
                });

            if matches!(virus.kind, VirusKind::Spitter | VirusKind::Boss)
                && let Some((target_position, target_kind)) = infection_target
                && virus.position.distance(target_position) <= 390.0
                && virus.attack_cooldown <= 0.0
            {
                new_infection_shots.push(InfectionShot {
                    position: virus.position,
                    target: target_position,
                    target_kind,
                });
                virus.attack_cooldown = if virus.kind == VirusKind::Boss {
                    2.2
                } else {
                    1.8
                };
            }

            // Defences remain the strategic destination, but a virus will not walk
            // past a desktop item that is already within its immediate awareness.
            let local_target = self
                .walls
                .iter()
                .enumerate()
                .filter(|(_, wall)| wall.integrity > 0.0)
                .map(|(index, wall)| {
                    (
                        virus.position.distance(wall.position),
                        LocalTarget::Wall(index, wall.position),
                    )
                })
                .chain(
                    self.towers
                        .iter()
                        .enumerate()
                        .filter(|(_, tower)| tower.integrity > 0.0)
                        .map(|(index, tower)| {
                            (
                                virus.position.distance(tower.position),
                                LocalTarget::Tower(index, tower.position),
                            )
                        }),
                )
                .chain(
                    self.icons
                        .iter()
                        .enumerate()
                        .filter(|(_, icon)| icon.integrity > 0.0)
                        .map(|(index, icon)| {
                            (
                                virus.position.distance(icon.position),
                                LocalTarget::Icon(index, icon.position),
                            )
                        }),
                )
                .filter(|(distance, _)| *distance <= LOCAL_TARGET_RADIUS)
                .min_by(|(a, _), (b, _)| a.total_cmp(b))
                .map(|(_, target)| target);

            if let Some(local_target) = local_target {
                let target_position = match local_target {
                    LocalTarget::Wall(_, position)
                    | LocalTarget::Tower(_, position)
                    | LocalTarget::Icon(_, position) => position,
                };
                let direction = virus.position.normalized_to(target_position);
                let speed = virus_speed(virus.kind, self.wave);
                virus.position.x += direction.x * speed * dt;
                virus.position.y += direction.y * speed * dt;
                let distance = virus.position.distance(target_position);
                match local_target {
                    LocalTarget::Wall(index, _) if distance < WALL_CONTACT_DISTANCE => {
                        self.walls[index].integrity = (self.walls[index].integrity
                            - virus_contact_damage(virus.kind) * dt)
                            .max(0.0);
                        virus.health -= 5.0 * dt;
                    }
                    LocalTarget::Tower(index, _) if distance < 45.0 => {
                        self.towers[index].integrity = (self.towers[index].integrity
                            - virus_contact_damage(virus.kind) * dt)
                            .max(0.0);
                        virus.health -= 5.0 * dt;
                    }
                    LocalTarget::Icon(index, _) if distance < ICON_SIZE * 0.48 => {
                        let was_alive = self.icons[index].integrity > 0.0;
                        self.icons[index].integrity = (self.icons[index].integrity
                            - virus_contact_damage(virus.kind) * dt)
                            .max(0.0);
                        if was_alive
                            && self.icons[index].integrity <= 0.0
                            && let Some(path) = self.icons[index].path.clone()
                        {
                            self.pending_destroyed.push(path);
                        }
                        virus.health -= 8.0 * dt;
                    }
                    _ => {}
                }
                continue;
            }

            let wall_target = self
                .walls
                .iter()
                .enumerate()
                .filter(|(_, wall)| wall.integrity > 0.0)
                .min_by(|(_, a), (_, b)| {
                    virus
                        .position
                        .distance(a.position)
                        .total_cmp(&virus.position.distance(b.position))
                })
                .map(|(index, wall)| (index, wall.position));
            if let Some((index, target_position)) = wall_target {
                let direction = virus.position.normalized_to(target_position);
                let speed = virus_speed(virus.kind, self.wave);
                virus.position.x += direction.x * speed * dt;
                virus.position.y += direction.y * speed * dt;
                if virus.position.distance(target_position) < WALL_CONTACT_DISTANCE {
                    self.walls[index].integrity = (self.walls[index].integrity
                        - virus_contact_damage(virus.kind) * dt)
                        .max(0.0);
                    virus.health -= 5.0 * dt;
                }
                continue;
            }

            let tower_target = self
                .towers
                .iter()
                .enumerate()
                .filter(|(_, tower)| tower.integrity > 0.0)
                .min_by(|(_, a), (_, b)| {
                    virus
                        .position
                        .distance(a.position)
                        .total_cmp(&virus.position.distance(b.position))
                })
                .map(|(index, tower)| (index, tower.position));
            if let Some((index, target_position)) = tower_target {
                let direction = virus.position.normalized_to(target_position);
                let speed = virus_speed(virus.kind, self.wave);
                virus.position.x += direction.x * speed * dt;
                virus.position.y += direction.y * speed * dt;
                if virus.position.distance(target_position) < 45.0 {
                    self.towers[index].integrity = (self.towers[index].integrity
                        - virus_contact_damage(virus.kind) * dt)
                        .max(0.0);
                    virus.health -= 5.0 * dt;
                }
                continue;
            }

            if virus.kind == VirusKind::Spitter {
                if let Some((_, target_position, _)) = icon_target {
                    let distance = virus.position.distance(target_position);
                    if distance > 285.0 {
                        let direction = virus.position.normalized_to(target_position);
                        let speed = 37.0 + self.wave as f32 * 1.2;
                        virus.position.x += direction.x * speed * dt;
                        virus.position.y += direction.y * speed * dt;
                    }
                }
                continue;
            }
            if let Some((index, target_position, _)) = icon_target {
                let direction = virus.position.normalized_to(target_position);
                let speed = virus_speed(virus.kind, self.wave);
                virus.position.x += direction.x * speed * dt;
                virus.position.y += direction.y * speed * dt;
                if virus.position.distance(target_position) < ICON_SIZE * 0.48 {
                    let was_alive = self.icons[index].integrity > 0.0;
                    self.icons[index].integrity = (self.icons[index].integrity
                        - virus_contact_damage(virus.kind) * dt)
                        .max(0.0);
                    if was_alive
                        && self.icons[index].integrity <= 0.0
                        && let Some(path) = self.icons[index].path.clone()
                    {
                        self.pending_destroyed.push(path);
                    }
                    virus.health -= 8.0 * dt;
                }
            }
        }
        self.infection_shots.extend(new_infection_shots);
        self.update_infection_shots(dt);

        let mut earned_score = 0;
        let mut flashbang_exploded = false;
        self.viruses.retain(|virus| {
            if virus.health <= 0.0 {
                earned_score += virus_score(virus.kind);
                flashbang_exploded |= virus.kind == VirusKind::Flashbang;
                false
            } else {
                true
            }
        });
        if flashbang_exploded {
            self.flashbang_timer = 1.0;
        }
        if self.last_boss_wave >= 5
            && !self.first_boss_defeated
            && !self
                .viruses
                .iter()
                .any(|virus| virus.kind == VirusKind::Boss && virus.health > 0.0)
        {
            self.first_boss_defeated = true;
        }
        self.pending_destroyed.extend(
            self.walls
                .iter()
                .filter(|wall| wall.integrity <= 0.0)
                .map(|wall| wall.source_path.clone()),
        );
        self.pending_destroyed.extend(
            self.towers
                .iter()
                .filter(|tower| tower.integrity <= 0.0)
                .filter_map(|tower| tower.source_path.clone()),
        );
        self.walls.retain(|wall| wall.integrity > 0.0);
        self.towers.retain(|tower| tower.integrity > 0.0);
        self.score += earned_score;
        if self.last_boss_wave >= 10
            && !self
                .viruses
                .iter()
                .any(|virus| virus.kind == VirusKind::Boss && virus.health > 0.0)
        {
            self.victory = true;
            self.ending_elapsed = 0.0;
        }
        self.update_game_over();
    }

    fn update_towers(&mut self, dt: f32) {
        for shot in &mut self.shots {
            shot.age += dt;
        }
        self.shots.retain(|shot| shot.age < 0.16);
        for icon in &mut self.icons {
            icon.cooldown = (icon.cooldown - dt).max(0.0);
            if !icon.is_tower || icon.integrity <= 0.0 || icon.cooldown > 0.0 {
                continue;
            }
            let target = self
                .viruses
                .iter()
                .enumerate()
                .filter(|(_, virus)| {
                    virus.health > 0.0 && icon.position.distance(virus.position) <= 330.0
                })
                .min_by(|(_, a), (_, b)| {
                    icon.position
                        .distance(a.position)
                        .total_cmp(&icon.position.distance(b.position))
                })
                .map(|(index, virus)| (index, virus.position));
            if let Some((index, target)) = target {
                self.viruses[index].health -= 48.0;
                self.shots.push(Shot {
                    from: Vec2::new(icon.position.x + ICON_SIZE * 0.5, icon.position.y + 12.0),
                    to: target,
                    age: 0.0,
                });
                icon.cooldown = TOWER_FIRE_COOLDOWN;
            }
        }
        for tower in &mut self.towers {
            tower.cooldown = (tower.cooldown - dt).max(0.0);
            if tower.integrity <= 0.0 || tower.cooldown > 0.0 {
                continue;
            }
            let target = self
                .viruses
                .iter()
                .enumerate()
                .filter(|(_, virus)| {
                    virus.health > 0.0 && tower.position.distance(virus.position) <= 360.0
                })
                .min_by(|(_, a), (_, b)| {
                    tower
                        .position
                        .distance(a.position)
                        .total_cmp(&tower.position.distance(b.position))
                })
                .map(|(index, virus)| (index, virus.position));
            if let Some((index, target)) = target {
                self.viruses[index].health -= 42.0;
                self.shots.push(Shot {
                    from: tower.position,
                    to: target,
                    age: 0.0,
                });
                tower.cooldown = TOWER_FIRE_COOLDOWN;
            }
        }
    }

    fn update_build_sites(&mut self, dt: f32) {
        for site in &mut self.build_sites {
            site.progress += dt / 1.25;
        }
        let mut unfinished = Vec::new();
        for site in std::mem::take(&mut self.build_sites) {
            if site.progress < 1.0 {
                unfinished.push(site);
                continue;
            }
            match site.kind {
                BuildKind::Tower => self.towers.push(Tower {
                    position: site.position,
                    cooldown: 0.15,
                    integrity: 180.0,
                    infection: 0.0,
                    source_path: site.source_path,
                }),
                BuildKind::Wall => {
                    if let Some(source_path) = site.source_path {
                        self.walls.push(Wall {
                            position: site.position,
                            integrity: 500.0,
                            infection: 0.0,
                            source_path,
                        });
                    }
                }
            }
        }
        self.build_sites = unfinished;
    }

    fn update_game_over(&mut self) {
        self.game_over = if self.desktop_mode {
            self.icons.is_empty() || self.icons.iter().all(|icon| icon.integrity <= 0.0)
        } else {
            self.icons.iter().all(|icon| icon.integrity <= 0.0)
        };
    }

    pub fn ready_to_close(&self) -> bool {
        (self.game_over || self.victory) && self.ending_elapsed >= 2.0
    }

    fn spawn_rift(&mut self) {
        let position = self.random_spawn_position();
        self.rifts.push(Rift::new(position));
        let kind = self.roll_virus_kind();
        let mut guard = Virus::new(kind, position, self.wave);
        guard.wobble = self.rng.random_range(0.0..std::f32::consts::TAU);
        self.viruses.push(guard);
    }

    fn spawn_boss(&mut self) {
        let position = self.random_spawn_position();
        self.rifts.push(Rift::new(position));
        self.viruses
            .push(Virus::new(VirusKind::Boss, position, self.wave));
    }

    fn random_spawn_position(&mut self) -> Vec2 {
        let x_min = (self.width * 0.38).min(self.width - 80.0).max(80.0);
        let x = self
            .rng
            .random_range(x_min..(self.width - 50.0).max(x_min + 1.0));
        let y = self.rng.random_range(80.0..(self.height - 80.0).max(81.0));
        Vec2::new(x, y)
    }
}

fn nearest_icon_to(icons: &[DesktopIcon], position: Vec2) -> Option<usize> {
    icons
        .iter()
        .enumerate()
        .filter(|(_, icon)| icon.integrity > 0.0)
        .min_by(|(_, a), (_, b)| {
            a.position
                .distance(position)
                .total_cmp(&b.position.distance(position))
        })
        .map(|(index, _)| index)
}

fn nearest_tower_to(towers: &[Tower], position: Vec2) -> Option<usize> {
    towers
        .iter()
        .enumerate()
        .filter(|(_, tower)| tower.integrity > 0.0)
        .min_by(|(_, a), (_, b)| {
            a.position
                .distance(position)
                .total_cmp(&b.position.distance(position))
        })
        .map(|(index, _)| index)
}

fn nearest_wall_to(walls: &[Wall], position: Vec2) -> Option<usize> {
    walls
        .iter()
        .enumerate()
        .filter(|(_, wall)| wall.integrity > 0.0)
        .min_by(|(_, a), (_, b)| {
            a.position
                .distance(position)
                .total_cmp(&b.position.distance(position))
        })
        .map(|(index, _)| index)
}

fn virus_speed(kind: VirusKind, wave: u32) -> f32 {
    let base = match kind {
        VirusKind::Grunt => 48.0,
        VirusKind::Runner => 92.0,
        VirusKind::Tank => 31.0,
        VirusKind::Spitter => 37.0,
        VirusKind::Flashbang => 68.0,
        VirusKind::Boss => 28.0,
    };
    base + wave as f32 * if kind == VirusKind::Boss { 0.8 } else { 1.7 }
}

fn virus_contact_damage(kind: VirusKind) -> f32 {
    match kind {
        VirusKind::Grunt => 32.0,
        VirusKind::Runner => 22.0,
        VirusKind::Tank => 58.0,
        VirusKind::Spitter => 18.0,
        VirusKind::Flashbang => 28.0,
        VirusKind::Boss => 82.0,
    }
}

fn virus_score(kind: VirusKind) -> u32 {
    match kind {
        VirusKind::Grunt => 100,
        VirusKind::Runner => 130,
        VirusKind::Tank => 260,
        VirusKind::Spitter => 220,
        VirusKind::Flashbang => 400,
        VirusKind::Boss => 2_500,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_attack_kills_a_virus_and_scores() {
        let mut game = Game::new(1280.0, 720.0);
        game.mouse = Vec2::new(500.0, 400.0);
        let mut virus = Virus::new(VirusKind::Grunt, game.mouse, 1);
        virus.health = 5.0;
        game.viruses.push(virus);
        game.click_mouse();
        game.update(0.1);
        assert!(game.viruses.is_empty());
        assert_eq!(game.score, 100);
    }

    #[test]
    fn tower_shoots_a_nearby_virus() {
        let mut game = Game::new(1280.0, 720.0);
        game.icons[0].is_tower = true;
        let position = game.icons[0].position;
        game.viruses.push(Virus::new(
            VirusKind::Grunt,
            Vec2::new(position.x + 100.0, position.y),
            1,
        ));
        game.update(0.01);
        assert!(game.viruses[0].health < 100.0);
        assert_eq!(game.shots.len(), 1);
    }

    #[test]
    fn persistent_rift_spawns_one_virus_every_two_seconds() {
        let mut game = Game::new(1280.0, 720.0);
        game.spawn_timer = 100.0;
        game.rifts.push(Rift::new(Vec2::new(900.0, 500.0)));

        for _ in 0..39 {
            game.update(0.05);
        }
        assert!(game.viruses.is_empty());
        assert_eq!(game.rifts.len(), 1);

        game.update(0.05);
        game.update(0.05);
        assert_eq!(game.viruses.len(), 1);
        assert_eq!(game.rifts.len(), 1);
    }

    #[test]
    fn only_mouse_clicks_destroy_a_rift() {
        let mut game = Game::new(1280.0, 720.0);
        let position = Vec2::new(900.0, 500.0);
        game.rifts.push(Rift::new(position));
        game.mouse = position;

        for _ in 0..7 {
            game.click_mouse();
        }
        assert_eq!(game.rifts.len(), 1);
        game.click_mouse();
        assert!(game.rifts.is_empty());
    }

    #[test]
    fn new_rift_immediately_releases_a_guard_virus() {
        let mut game = Game::new(1280.0, 720.0);

        game.spawn_rift();

        assert_eq!(game.rifts.len(), 1);
        assert_eq!(game.viruses.len(), 1);
        assert_eq!(game.rifts[0].position.x, game.viruses[0].position.x);
        assert_eq!(game.rifts[0].position.y, game.viruses[0].position.y);
    }

    #[test]
    fn desktop_tower_file_is_converted_only_once() {
        let mut game = Game::new(1280.0, 720.0);
        let item = DesktopItem {
            path: PathBuf::from(r"C:\Users\test\Desktop\tower.txt"),
            display_name: "tower.txt".to_owned(),
            is_tower: true,
            is_wall: false,
            position: Some(Vec2::new(240.0, 180.0)),
        };
        game.sync_desktop(vec![item.clone()]);
        game.sync_desktop(vec![item]);
        assert_eq!(game.build_sites.len(), 1);
        assert_eq!(game.pending_build_sources.len(), 1);
    }

    #[test]
    fn desktop_files_keep_their_real_explorer_positions() {
        let mut game = Game::new(1280.0, 720.0);
        let expected = Vec2::new(777.0, 333.0);
        game.sync_desktop(vec![DesktopItem {
            path: PathBuf::from(r"C:\Users\test\Desktop\shortcut.lnk"),
            display_name: "shortcut.lnk".to_owned(),
            is_tower: false,
            is_wall: false,
            position: Some(expected),
        }]);

        assert_eq!(game.icons.len(), 1);
        assert_eq!(game.icons[0].position.x, expected.x);
        assert_eq!(game.icons[0].position.y, expected.y);
    }

    #[test]
    fn nearest_file_is_chosen_when_no_defences_remain() {
        let mut game = Game::new(1280.0, 720.0);
        for icon in &mut game.icons {
            icon.integrity = 0.0;
        }
        game.icons[0].position = Vec2::new(100.0, 350.0);
        game.icons[0].integrity = 100.0;
        game.icons[1].position = Vec2::new(800.0, 350.0);
        game.icons[1].integrity = 100.0;
        game.viruses
            .push(Virus::new(VirusKind::Grunt, Vec2::new(600.0, 350.0), 1));

        game.update(0.05);

        assert!(game.viruses[0].position.x > 600.0);
    }

    #[test]
    fn viruses_attack_walls_before_regular_icons() {
        let mut game = Game::new(1280.0, 720.0);
        let icon_health = game.icons[0].integrity;
        let wall_position = Vec2::new(500.0, 350.0);
        game.walls.push(Wall {
            position: wall_position,
            integrity: 500.0,
            infection: 0.0,
            source_path: PathBuf::from(r"C:\Users\test\Desktop\wall"),
        });
        game.viruses
            .push(Virus::new(VirusKind::Grunt, wall_position, 1));
        game.update(0.05);
        assert!(game.walls[0].integrity < 500.0);
        assert_eq!(game.icons[0].integrity, icon_health);
    }

    #[test]
    fn virus_destroys_a_file_encountered_on_the_way_to_a_wall() {
        let mut game = Game::new(1280.0, 720.0);
        for icon in &mut game.icons {
            icon.integrity = 0.0;
        }
        let file_position = Vec2::new(500.0, 350.0);
        game.icons[0].position = file_position;
        game.icons[0].integrity = 100.0;
        game.walls.push(Wall {
            position: Vec2::new(950.0, 350.0),
            integrity: 500.0,
            infection: 0.0,
            source_path: PathBuf::from(r"C:\Users\test\Desktop\wall"),
        });
        game.viruses
            .push(Virus::new(VirusKind::Grunt, file_position, 1));

        game.update(0.05);

        assert!(game.icons[0].integrity < 100.0);
        assert_eq!(game.walls[0].integrity, 500.0);
    }

    #[test]
    fn viruses_attack_towers_before_files_when_there_is_no_wall() {
        let mut game = Game::new(1280.0, 720.0);
        let icon_health = game.icons[0].integrity;
        let tower_position = Vec2::new(500.0, 350.0);
        game.towers.push(Tower {
            position: tower_position,
            cooldown: 10.0,
            integrity: 180.0,
            infection: 0.0,
            source_path: Some(PathBuf::from(r"C:\Users\test\Desktop\tower.txt")),
        });
        game.viruses
            .push(Virus::new(VirusKind::Grunt, tower_position, 1));

        game.update(0.05);

        assert!(game.towers[0].integrity < 180.0);
        assert_eq!(game.icons[0].integrity, icon_health);
    }

    #[test]
    fn desktop_wall_folder_is_converted_only_once() {
        let mut game = Game::new(1280.0, 720.0);
        let item = DesktopItem {
            path: PathBuf::from(r"C:\Users\test\Desktop\wall"),
            display_name: "wall".to_owned(),
            is_tower: false,
            is_wall: true,
            position: Some(Vec2::new(320.0, 220.0)),
        };
        game.sync_desktop(vec![item.clone()]);
        game.sync_desktop(vec![item]);
        assert_eq!(game.build_sites.len(), 1);
        assert_eq!(game.build_sites[0].kind, BuildKind::Wall);
        assert_eq!(game.pending_build_sources.len(), 1);
    }

    #[test]
    fn restart_restores_every_icon() {
        let mut game = Game::new(1280.0, 720.0);
        for icon in &mut game.icons {
            icon.integrity = 0.0;
        }
        game.game_over = true;
        game.restart();
        assert!(game.icons.iter().all(|icon| icon.integrity == 100.0));
        assert!(!game.game_over);
    }

    #[test]
    fn destroyed_desktop_icon_is_queued_for_mode_action() {
        let mut game = Game::new(1280.0, 720.0);
        let path = PathBuf::from(r"C:\Users\test\Desktop\notes.txt");
        game.icons[0].path = Some(path.clone());
        game.icons[0].integrity = 0.1;
        game.icons[0].infection = 100.0;

        game.update(0.1);

        assert_eq!(game.pending_destroyed, vec![path]);
        assert!(game.pending_build_sources.is_empty());
    }

    #[test]
    fn click_removes_infection_without_repairing_the_icon() {
        let mut game = Game::new(1280.0, 720.0);
        game.icons[0].infection = 70.0;
        game.icons[0].integrity = 60.0;
        game.mouse = game.icons[0].position;
        game.viruses
            .push(Virus::new(VirusKind::Grunt, game.mouse, 1));
        let enemy_health = game.viruses[0].health;

        game.click_mouse();

        assert!(game.icons[0].infection < 70.0);
        assert_eq!(game.icons[0].integrity, 60.0);
        assert_eq!(game.viruses[0].health, enemy_health);
    }

    #[test]
    fn green_virus_infects_and_mouse_heals_a_wall() {
        let mut game = Game::new(1280.0, 720.0);
        let position = Vec2::new(600.0, 350.0);
        game.walls.push(Wall {
            position,
            integrity: 500.0,
            infection: 0.0,
            source_path: PathBuf::from(r"C:\Users\test\Desktop\wall"),
        });
        let mut spitter = Virus::new(VirusKind::Spitter, position, 4);
        spitter.attack_cooldown = 0.0;
        game.viruses.push(spitter);

        game.update(0.05);
        assert!(game.walls[0].infection > 0.0);
        let infection = game.walls[0].infection;
        let integrity = game.walls[0].integrity;
        game.mouse = position;
        game.click_mouse();
        assert!(game.walls[0].infection < infection);
        assert_eq!(game.walls[0].integrity, integrity);
    }

    #[test]
    fn green_virus_can_infect_a_tower_when_no_wall_exists() {
        let mut game = Game::new(1280.0, 720.0);
        let position = Vec2::new(600.0, 350.0);
        game.towers.push(Tower {
            position,
            cooldown: 10.0,
            integrity: 180.0,
            infection: 0.0,
            source_path: Some(PathBuf::from(r"C:\Users\test\Desktop\tower.txt")),
        });
        let mut spitter = Virus::new(VirusKind::Spitter, position, 4);
        spitter.attack_cooldown = 0.0;
        game.viruses.push(spitter);

        game.update(0.05);

        assert!(game.towers[0].infection > 0.0);
    }

    #[test]
    fn fifth_wave_spawns_one_boss() {
        let mut game = Game::new(1280.0, 720.0);
        game.elapsed = 100.0;
        game.update(0.01);
        game.update(0.01);

        assert_eq!(
            game.viruses
                .iter()
                .filter(|virus| virus.kind == VirusKind::Boss)
                .count(),
            1
        );
    }

    #[test]
    fn flashbang_virus_unlocks_only_after_first_boss_is_defeated() {
        let mut game = Game::new(1280.0, 720.0);
        game.rng = SmallRng::seed_from_u64(7);
        assert!((0..500).all(|_| game.roll_virus_kind() != VirusKind::Flashbang));

        game.last_boss_wave = 5;
        let mut boss = Virus::new(VirusKind::Boss, Vec2::new(900.0, 400.0), 5);
        boss.health = 0.0;
        game.viruses.push(boss);
        game.update(0.01);
        assert!(game.first_boss_defeated);
        assert!((0..500).any(|_| game.roll_virus_kind() == VirusKind::Flashbang));
    }

    #[test]
    fn destroying_flashbang_virus_whites_out_screen_for_one_second() {
        let mut game = Game::new(1280.0, 720.0);
        let mut flashbang = Virus::new(VirusKind::Flashbang, Vec2::new(700.0, 350.0), 6);
        flashbang.health = 0.0;
        game.viruses.push(flashbang);

        game.update(0.01);

        assert_eq!(game.flashbang_timer, 1.0);
        game.update(0.05);
        assert!(game.flashbang_timer < 1.0);
    }

    #[test]
    fn victory_waits_for_the_second_boss_to_be_defeated() {
        let mut game = Game::new(1280.0, 720.0);
        game.elapsed = 224.99;
        game.update(0.05);
        assert!(!game.victory);
        assert!(
            game.viruses
                .iter()
                .any(|virus| virus.kind == VirusKind::Boss && virus.health > 0.0)
        );

        for virus in &mut game.viruses {
            if virus.kind == VirusKind::Boss {
                virus.health = 0.0;
            }
        }
        game.update(0.05);
        assert!(game.victory);
        assert!(!game.ready_to_close());

        for _ in 0..41 {
            game.update(0.05);
        }
        assert!(game.ready_to_close());
    }
}
