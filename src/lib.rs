//! Net Test: a dull game of two to four players whose one use is to load a
//! rollback match (A128 and A133 of the engine) and show what the link does
//! with it, and what a match does when a player leaves and comes back (A134
//! and A137).
//!
//! Each player is a dot that the arrows or WASD move and the mouse aims. The
//! pointer is part of every input, so the other player's input changes every
//! frame they move the mouse, every guess of it is wrong, and every frame is
//! stepped again as deep as the link is late. Hundreds of chasers walk at the
//! nearest player, pushing each other apart, so a step costs something; the
//! digits set how many, for every player, while the match runs. The mouse
//! button or Space shoots, a chaser that is shot or touches a player is
//! replaced by a new one at the edge, and the counts of both are the score,
//! which no one wins. A seat no one plays, `Input::away`, has no dot: it is
//! not drawn, chased or touched, and its score says `away`.
//!
//! Its tuning is `tuning.toml`, its one asset is `assets/sounds.toml`, and its
//! tests are in `tests/`. `cargo sim` runs it headless; `cargo play` opens its
//! window; F3 in the shipped player shows the match's numbers.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// The seats. A match may begin with two or three of them (A134).
pub const PLAYERS: usize = 4;

/// The canvas, twice the engine's own each way, so hundreds of chasers fit.
pub const WIDTH: f32 = 640.0;
pub const HEIGHT: f32 = 360.0;

/// Where the players and the chasers are: the canvas under the three lines of
/// the score and the keys.
pub const ARENA: Rect = Rect::new(0.0, 35.0, WIDTH, HEIGHT - 35.0);

/// Where each player starts.
pub const STARTS: [Vec2; PLAYERS] = [
    vec2(240.0, 160.0),
    vec2(400.0, 160.0),
    vec2(240.0, 260.0),
    vec2(400.0, 260.0),
];

/// A player's radius, a chaser's, and a bolt's.
pub const PLAYER_RADIUS: f32 = 5.0;
pub const CHASER_RADIUS: f32 = 2.0;
pub const BOLT_RADIUS: f32 = 3.0;

/// Chasers nearer each other than this push apart.
pub const APART: f32 = 7.0;

/// The side of a cell of the grid the chasers are sorted into each step, no
/// less than [`APART`] and the reach of a bolt, so what is near a point is in
/// its cell or one beside it.
pub const CELL: f32 = 8.0;

/// The most bolts in the air; a shot past it shoots nothing.
pub const MAX_BOLTS: usize = 64;

/// The steps a bolt flies.
pub const BOLT_LIFE: u32 = 90;

/// The most chasers a digit asks for, and what each digit asks for: 0 none,
/// 1 to 6 these.
pub const LOADS: [u32; 7] = [0, 100, 200, 400, 800, 1200, 1600];
pub const MAX_LOAD: u32 = 1600;

/// Each player's color, and the chasers'.
pub const COLORS: [Color; PLAYERS] = [Color::CYAN, Color::ORANGE, Color::MAGENTA, Color::YELLOW];
pub const CHASER_COLOR: Color = Color::hex(0x8c_c0_6c);

/// The sounds of `sounds.toml`: a player's own shot, and a chaser it shot. A
/// touch has none: a player who stands is touched many times a second.
pub const SHOT_SOUND: &str = "shot";
pub const POP_SOUND: &str = "pop";

/// The numbers a person tunes while watching.
///
/// `tuning.toml` is the only place the values live. It is embedded here as the
/// default, `play` watches it on disk, and `sim` replaces or overrides it per run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// A player's speed, a chaser's and a bolt's, in pixels a second.
    pub speed: f32,
    pub chaser_speed: f32,
    pub bolt_speed: f32,
    /// Steps between two shots of one player.
    pub cooldown: u32,
    /// The chasers a game begins with: a digit changes it.
    pub load: u32,
    /// How hard chasers push apart, as a share of their speed.
    pub push: f32,
    pub bg_color: Color,
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// A fact the game emits during a step, with the player it is of.
///
/// As JSON: `{"type":"shot","by":0}`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Player `by` shot a bolt.
    Shot { by: u32 },
    /// A bolt of player `by` struck chaser `chaser`.
    Popped { by: u32, chaser: u32 },
    /// Chaser `chaser` touched player `on`.
    Hurt { on: u32, chaser: u32 },
}

/// A player's dot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dot {
    /// The middle.
    pub pos: Vec2,
    /// Where the player's mouse last was on the canvas: what the dot aims at.
    pub aim_at: Vec2,
    /// Steps until the next shot.
    pub cooldown: u32,
    /// The chasers it shot, and the chasers that touched it.
    pub pops: u32,
    pub hurts: u32,
    /// Whether someone plays its seat: false while the seat is away (A134),
    /// never taken or left, when the dot is not there.
    pub here: bool,
}

impl Dot {
    /// The way the dot aims, a unit vector: at its mouse, or right when the
    /// mouse is on it.
    pub fn aim(&self) -> Vec2 {
        let toward = self.aim_at - self.pos;
        if toward.length() < 0.5 {
            vec2(1.0, 0.0)
        } else {
            Vec2::from_angle(toward.angle())
        }
    }
}

/// A chaser.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chaser {
    pub id: u32,
    pub pos: Vec2,
    pub vel: Vec2,
}

/// A bolt in the air.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bolt {
    pub id: u32,
    /// The player who shot it.
    pub by: u32,
    pub pos: Vec2,
    pub vel: Vec2,
    /// Steps it has flown.
    pub age: u32,
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// The steps taken.
    pub steps: u64,
    pub players: [Dot; PLAYERS],
    /// Each player's input of the last step, for a digit's press.
    pub prev: [Input; PLAYERS],
    /// The chasers there are to be: fewer are topped up at the edge, more are
    /// taken from the newest.
    pub load: u32,
    pub chasers: Vec<Chaser>,
    pub bolts: Vec<Bolt>,
    pub ids: Ids,
}

/// The chasers sorted into the cells of a grid over the canvas, as they were
/// when it was made: what is near a point without a look at every chaser.
struct Grid {
    cols: usize,
    rows: usize,
    /// For each cell, where its chasers begin in `order`, and one more.
    starts: Vec<u32>,
    /// The chasers' indices, cell by cell, in each cell in their own order.
    order: Vec<u32>,
}

impl Grid {
    fn new(chasers: &[Chaser]) -> Grid {
        let cols = (WIDTH / CELL) as usize + 1;
        let rows = (HEIGHT / CELL) as usize + 1;
        let mut grid = Grid {
            cols,
            rows,
            starts: vec![0; cols * rows + 1],
            order: vec![0; chasers.len()],
        };
        for chaser in chasers {
            let cell = grid.cell(chaser.pos);
            grid.starts[cell + 1] += 1;
        }
        for at in 1..grid.starts.len() {
            grid.starts[at] += grid.starts[at - 1];
        }
        let mut next = grid.starts.clone();
        for (index, chaser) in chasers.iter().enumerate() {
            let cell = grid.cell(chaser.pos);
            grid.order[next[cell] as usize] = index as u32;
            next[cell] += 1;
        }
        grid
    }

    /// The column and row of the cell `pos` is in, kept to the grid.
    fn col_row(&self, pos: Vec2) -> (usize, usize) {
        let col = ((pos.x / CELL) as usize).min(self.cols - 1);
        let row = ((pos.y / CELL) as usize).min(self.rows - 1);
        (col, row)
    }

    fn cell(&self, pos: Vec2) -> usize {
        let (col, row) = self.col_row(pos);
        row * self.cols + col
    }

    /// Calls `each` with the index of every chaser in the cell of `pos` and
    /// the eight around it, in an order that depends on nothing but the grid.
    fn near(&self, pos: Vec2, mut each: impl FnMut(usize)) {
        let (col, row) = self.col_row(pos);
        for row in row.saturating_sub(1)..=(row + 1).min(self.rows - 1) {
            for col in col.saturating_sub(1)..=(col + 1).min(self.cols - 1) {
                let cell = row * self.cols + col;
                let (from, to) = (self.starts[cell], self.starts[cell + 1]);
                for at in from..to {
                    each(self.order[at as usize] as usize);
                }
            }
        }
    }
}

impl World {
    /// A place on the edge of the arena, for a new chaser.
    fn edge(&mut self) -> Vec2 {
        let side = self.rng.index(4);
        let along = self.rng.f32();
        let (left, top) = (ARENA.x + CHASER_RADIUS, ARENA.y + CHASER_RADIUS);
        let (right, bottom) = (
            ARENA.right() - CHASER_RADIUS,
            ARENA.bottom() - CHASER_RADIUS,
        );
        match side {
            0 => vec2(left + (right - left) * along, top),
            1 => vec2(left + (right - left) * along, bottom),
            2 => vec2(left, top + (bottom - top) * along),
            _ => vec2(right, top + (bottom - top) * along),
        }
    }

    /// As many chasers as the load says: new ones at the edge, the newest
    /// taken away.
    fn top_up(&mut self) {
        self.chasers.truncate(self.load as usize);
        while self.chasers.len() < self.load as usize {
            let pos = self.edge();
            self.chasers.push(Chaser {
                id: self.ids.next_id(),
                pos,
                vel: Vec2::ZERO,
            });
        }
    }

    /// The load a digit newly pressed by any player asks for, the highest
    /// digit of the lowest seat winning.
    fn asked_load(&self, held: &[Input; PLAYERS]) -> Option<u32> {
        for (input, prev) in held.iter().zip(&self.prev) {
            let pressed = input.newly_pressed(prev);
            for digit in (0..LOADS.len()).rev() {
                if pressed.digit(digit) {
                    return Some(LOADS[digit]);
                }
            }
        }
        None
    }

    /// Where each chaser wants to go this step: at the nearest player, pushed
    /// from every chaser nearer than [`APART`], held to its speed. All from
    /// where the chasers were when `grid` was made, so the order of the list
    /// decides nothing.
    fn wants(&self, grid: &Grid) -> Vec<Vec2> {
        let speed = self.tuning.chaser_speed;
        let mut wants = Vec::with_capacity(self.chasers.len());
        for (index, chaser) in self.chasers.iter().enumerate() {
            // The nearest dot that is here, the lowest seat of two as near;
            // with none, it stands.
            let mut goal = chaser.pos;
            let mut nearest = f32::INFINITY;
            for dot in self.players.iter().filter(|dot| dot.here) {
                let distance = chaser.pos.distance(dot.pos);
                if distance < nearest {
                    (goal, nearest) = (dot.pos, distance);
                }
            }
            let mut push = Vec2::ZERO;
            grid.near(chaser.pos, |other| {
                if other == index {
                    return;
                }
                let from = chaser.pos - self.chasers[other].pos;
                let gap = from.length();
                if gap >= APART {
                    return;
                }
                // Two on one point part by their ids.
                let way = if gap > 0.0 {
                    from * (1.0 / gap)
                } else if chaser.id < self.chasers[other].id {
                    vec2(-1.0, 0.0)
                } else {
                    vec2(1.0, 0.0)
                };
                push += way * ((APART - gap) / APART);
            });
            let toward = if goal == chaser.pos {
                Vec2::ZERO
            } else {
                (goal - chaser.pos).normalized() * speed
            };
            let mut want = toward + push * (self.tuning.push * speed);
            let length = want.length();
            if length > speed {
                want *= speed / length;
            }
            wants.push(want);
        }
        wants
    }
}

impl Game for World {
    const NAME: &'static str = "nettest";
    const TITLE: &'static str = "Net Test";
    const PLAYERS: u32 = PLAYERS as u32;
    const CANVAS_SIZE: (u32, u32) = (WIDTH as u32, HEIGHT as u32);
    const POINTER: bool = true;
    const KEYS: bool = true;

    /// Where its matches are found: this game's own database. The match
    /// itself goes from player to player.
    const SERVER: Option<Server> = Some(Server {
        uri: "https://maincloud.spacetimedb.com",
        database: "clanker-nettest",
    });
    const NETCODE: Netcode = Netcode::Rollback;

    /// Every file in `assets/`, by its path from that folder,
    /// embedded with `include_bytes!`. A test fails on a file there that this list
    /// leaves out.
    const ASSETS: &'static [AssetFile<'static>] = &[AssetFile {
        name: "sounds.toml",
        bytes: include_bytes!("../assets/sounds.toml"),
    }];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let dot = |pos: Vec2| Dot {
            pos,
            aim_at: pos + vec2(40.0, 0.0),
            cooldown: 0,
            pops: 0,
            hurts: 0,
            here: true,
        };
        let load = tuning.load.min(MAX_LOAD);
        let mut world = World {
            rng: Rng::new(seed),
            tuning,
            steps: 0,
            players: STARTS.map(dot),
            prev: [Input::NONE; PLAYERS],
            load,
            chasers: Vec::new(),
            bolts: Vec::new(),
            ids: Ids::new(),
        };
        world.top_up();
        world
    }

    /// Player 1 alone, the other seats away.
    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        self.step_players(&[*input, Input::AWAY, Input::AWAY, Input::AWAY], events);
    }

    fn step_players(&mut self, inputs: &[Input], events: &mut Vec<Event>) {
        let mut held = [Input::NONE; PLAYERS];
        for (slot, input) in held.iter_mut().zip(inputs) {
            *slot = *input;
        }
        self.steps += 1;
        if let Some(load) = self.asked_load(&held) {
            self.load = load;
        }

        // Every player moves and aims, then every player shoots, in the order
        // of the seats.
        for (dot, input) in self.players.iter_mut().zip(&held) {
            dot.here = !input.away;
            let step = vec2(input.axis_x(), input.axis_y()).normalized() * self.tuning.speed * DT;
            dot.pos += step;
            dot.pos.x = (dot.pos.x).clamp(ARENA.x + PLAYER_RADIUS, ARENA.right() - PLAYER_RADIUS);
            dot.pos.y = (dot.pos.y).clamp(ARENA.y + PLAYER_RADIUS, ARENA.bottom() - PLAYER_RADIUS);
            if let Some((x, y)) = input.pointer {
                dot.aim_at = vec2(x as f32, y as f32);
            }
            dot.cooldown = dot.cooldown.saturating_sub(1);
        }
        for (seat, input) in held.iter().enumerate() {
            let shoots = (input.mouse_left || input.a) && self.players[seat].here;
            if !shoots || self.players[seat].cooldown > 0 || self.bolts.len() >= MAX_BOLTS {
                continue;
            }
            let dot = &mut self.players[seat];
            dot.cooldown = self.tuning.cooldown;
            let aim = dot.aim();
            self.bolts.push(Bolt {
                id: self.ids.next_id(),
                by: seat as u32,
                pos: dot.pos + aim * PLAYER_RADIUS,
                vel: aim * self.tuning.bolt_speed,
                age: 0,
            });
            events.push(Event::Shot { by: seat as u32 });
        }
        self.prev = held;

        // The chasers as they are now, for what is near a bolt and near each
        // other. A chaser a bolt strikes is gone at the end of the step.
        let grid = Grid::new(&self.chasers);
        let mut gone = vec![false; self.chasers.len()];
        let reach = BOLT_RADIUS + CHASER_RADIUS;
        let mut bolts = std::mem::take(&mut self.bolts);
        bolts.retain_mut(|bolt| {
            bolt.pos += bolt.vel * DT;
            bolt.age += 1;
            let mut struck: Option<usize> = None;
            grid.near(bolt.pos, |index| {
                let near = self.chasers[index].pos.distance(bolt.pos) < reach;
                // The lowest index of those in reach, whatever the grid's order.
                if near && !gone[index] && struck.is_none_or(|had| index < had) {
                    struck = Some(index);
                }
            });
            if let Some(index) = struck {
                gone[index] = true;
                self.players[bolt.by as usize].pops += 1;
                events.push(Event::Popped {
                    by: bolt.by,
                    chaser: self.chasers[index].id,
                });
                return false;
            }
            bolt.age < BOLT_LIFE && ARENA.contains(bolt.pos)
        });
        self.bolts = bolts;

        // The chasers turn a part of the way to what they want, and move.
        let wants = self.wants(&grid);
        for (chaser, want) in self.chasers.iter_mut().zip(wants) {
            chaser.vel += (want - chaser.vel) * 0.2;
            chaser.pos += chaser.vel * DT;
            chaser.pos.x =
                (chaser.pos.x).clamp(ARENA.x + CHASER_RADIUS, ARENA.right() - CHASER_RADIUS);
            chaser.pos.y =
                (chaser.pos.y).clamp(ARENA.y + CHASER_RADIUS, ARENA.bottom() - CHASER_RADIUS);
        }

        // One that touches a player is gone too, and the player is hurt.
        let touch = PLAYER_RADIUS + CHASER_RADIUS;
        for (index, chaser) in self.chasers.iter().enumerate() {
            if gone[index] {
                continue;
            }
            let on = (self.players.iter())
                .position(|dot| dot.here && dot.pos.distance(chaser.pos) < touch);
            if let Some(on) = on {
                gone[index] = true;
                self.players[on].hurts += 1;
                events.push(Event::Hurt {
                    on: on as u32,
                    chaser: chaser.id,
                });
            }
        }
        let mut index = 0;
        self.chasers.retain(|_| {
            index += 1;
            !gone[index - 1]
        });

        self.top_up();
    }

    /// Player 1's view.
    fn draw(&self, d: &mut DrawList) {
        self.draw_seat(0, d);
    }

    /// Every seat sees the same, with a white ring round its own dot. A seat
    /// that is away has no dot.
    fn draw_seat(&self, seat: u32, d: &mut DrawList) {
        d.clear(self.tuning.bg_color);
        for chaser in &self.chasers {
            let side = CHASER_RADIUS * 2.0;
            d.rect(Rect::centered(chaser.pos, side, side), CHASER_COLOR)
                .tag("chaser", chaser.id);
        }
        for bolt in &self.bolts {
            d.circle(bolt.pos, BOLT_RADIUS, COLORS[bolt.by as usize])
                .tag("bolt", bolt.id);
        }
        for (index, dot) in self.players.iter().enumerate() {
            if !dot.here {
                continue;
            }
            // The aim as the state has it: the other player's is as late as
            // the link, and this player's own is not.
            d.line(dot.pos, dot.pos + dot.aim() * 16.0, COLORS[index])
                .tag("aim", index as u32);
            if index as u32 == seat {
                d.circle(dot.pos, PLAYER_RADIUS + 2.0, Color::WHITE)
                    .tag("you", seat);
            }
            d.circle(dot.pos, PLAYER_RADIUS, COLORS[index])
                .tag("player", index as u32);
        }

        d.rect(Rect::new(0.0, 0.0, WIDTH, ARENA.y), Color::BLACK);
        // Players 1 and 2 on the first line, 3 and 4 on the second, left and
        // right.
        for (index, dot) in self.players.iter().enumerate() {
            let text = if dot.here {
                format!("P{} shot {} hurt {}", index + 1, dot.pops, dot.hurts)
            } else {
                format!("P{} away", index + 1)
            };
            let x = if index % 2 == 0 {
                4.0
            } else {
                WIDTH - 4.0 - 8.0 * text.len() as f32
            };
            let y = 2.0 + 11.0 * (index / 2) as f32;
            d.text(vec2(x, y), text, COLORS[index])
                .tag("score", index as u32);
        }
        let middle = format!("step {}  chasers {}", self.steps, self.chasers.len());
        let x = (WIDTH - 8.0 * middle.len() as f32) / 2.0;
        d.text(vec2(x.floor(), 2.0), middle, Color::WHITE)
            .tag("steps", 0);
        let help = "move WASD  aim mouse  shoot click  0-6 chasers  F3 the link";
        let x = (WIDTH - 8.0 * help.len() as f32) / 2.0;
        d.text(vec2(x.floor(), 24.0), help, Color::GRAY)
            .tag("help", 0);
    }

    /// A cross where the mouse is now, in the seat's color.
    fn draw_cursor(&self, seat: u32, pointer: Option<(i32, i32)>, d: &mut DrawList) {
        let Some((x, y)) = pointer else {
            return;
        };
        let at = vec2(x as f32, y as f32);
        let color = COLORS[(seat as usize).min(PLAYERS - 1)];
        d.line(at - vec2(4.0, 0.0), at + vec2(4.0, 0.0), color);
        d.line(at - vec2(0.0, 4.0), at + vec2(0.0, 4.0), color);
    }

    /// Player 1's sounds.
    fn sound(event: &Event) -> Option<&'static str> {
        Self::sound_seat(event, 0)
    }

    /// Each seat hears what it did, and nothing of the other's.
    fn sound_seat(event: &Event, seat: u32) -> Option<&'static str> {
        match *event {
            Event::Shot { by } if by == seat => Some(SHOT_SOUND),
            Event::Popped { by, .. } if by == seat => Some(POP_SOUND),
            _ => None,
        }
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    fn check_invariants(&self) -> Result<(), String> {
        for (index, dot) in self.players.iter().enumerate() {
            let around = Rect::centered(dot.pos, PLAYER_RADIUS * 2.0, PLAYER_RADIUS * 2.0);
            if !ARENA.contains_rect(around) {
                return Err(format!(
                    "player {index} at ({}, {}) is outside the arena",
                    dot.pos.x, dot.pos.y
                ));
            }
        }
        if self.chasers.len() != self.load as usize {
            return Err(format!(
                "{} chasers, and the load is {}",
                self.chasers.len(),
                self.load
            ));
        }
        if self.load > MAX_LOAD {
            return Err(format!("a load of {}, more than {MAX_LOAD}", self.load));
        }
        if let Some(chaser) = (self.chasers.iter()).find(|chaser| !ARENA.contains(chaser.pos)) {
            return Err(format!(
                "chaser {} at ({}, {}) is outside the arena",
                chaser.id, chaser.pos.x, chaser.pos.y
            ));
        }
        if self.bolts.len() > MAX_BOLTS {
            return Err(format!(
                "{} bolts fly, more than {MAX_BOLTS}",
                self.bolts.len()
            ));
        }
        Ok(())
    }

    /// Each player shooting a chaser and being touched by one, and the most
    /// chasers.
    fn goals(&self, goals: &mut Goals) {
        let [one, two] = [&self.players[0], &self.players[1]];
        goals.reach("p1_shoots_one", one.pops >= 1);
        goals.reach("p2_shoots_one", two.pops >= 1);
        goals.reach("p1_is_hurt", one.hurts >= 1);
        goals.reach("p2_is_hurt", two.hurts >= 1);
        goals.reach("the_most_chasers", self.load == MAX_LOAD);
    }
}
