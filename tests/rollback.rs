//! The game under rollback (A128 of the engine), with no window and no
//! network: four clients over the engine's packet link in memory, which is
//! late and loses packets by a seed. Each moves its mouse every frame, so every
//! guess of the others' input is wrong and every frame is stepped again as
//! deep as the link is late. All must settle on the world `sim` gives for the
//! inputs they held.
//!
//! `cargo test --release --test rollback -- --nocapture` prints what it cost:
//! the frames stepped again, the deepest, and the longest time one display
//! frame's steps took, at each load.

// The one place a clock is read: what the steps cost is the question here.
// The game itself reads none.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use engine::prelude::*;
use net::{DirectRelay, PacketHub, Rollback, RollbackLink};
use nettest::{LOADS, PLAYERS, Tuning, World};

/// The window the shipped player plays a rollback match with.
const WINDOW: u32 = 12;

/// What player `seat` holds at frame `frame`: it walks a square, shoots most
/// of the time, and its mouse goes round a circle, a new pixel every frame.
fn held(seat: u32, frame: u64) -> Input {
    let leg = (frame / 45 + u64::from(seat) * 2) % 4;
    let turn = frame as f32 * 0.13 + seat as f32 * 2.0;
    let around = Vec2::from_angle(turn) * 90.0;
    Input {
        right: leg == 0,
        down: leg == 1,
        left: leg == 2,
        up: leg == 3,
        mouse_left: frame % 50 < 40,
        pointer: Some((320 + around.x as i32, 190 + around.y as i32)),
        ..Input::NONE
    }
}

struct Client {
    seat: u32,
    link: RollbackLink<World, DirectRelay<net::MemoryPackets>>,
    settled: Vec<Vec<Input>>,
    /// Display frames it stood at its window, frames stepped again, and the
    /// most at once.
    stalls: u64,
    again: u64,
    deepest: u64,
    /// The longest time the steps of one display frame took, and all of them.
    longest: Duration,
    total: Duration,
    ticks: u64,
}

impl Client {
    fn new(hub: &PacketHub, seat: u32, tuning: &Tuning) -> Client {
        let relay = DirectRelay::new(PLAYERS as u32, seat, 7, hub.packets(seat));
        Client {
            seat,
            link: RollbackLink::new(
                Rollback::new(PLAYERS as u32, seat, 0, WINDOW),
                relay,
                World::new(1, tuning.clone()),
            ),
            settled: Vec::new(),
            stalls: 0,
            again: 0,
            deepest: 0,
            longest: Duration::ZERO,
            total: Duration::ZERO,
            ticks: 0,
        }
    }

    fn done(&self, end: u64) -> bool {
        self.link.frame() >= end && self.settled.len() as u64 >= end
    }

    /// One display frame, as the player's window does it.
    fn tick(&mut self, end: u64) {
        let began = Instant::now();
        let mut events = Vec::new();
        let again = self.link.poll(&mut events, &mut self.settled).unwrap();
        self.again += again;
        self.deepest = self.deepest.max(again);
        if self.link.frame() < end {
            let local = held(self.seat, self.link.frame());
            let stepped = self.link.step(local, &mut events, &mut self.settled);
            if !stepped && !self.link.rollback().ready() {
                self.stalls += 1;
            }
        }
        let took = began.elapsed();
        self.longest = self.longest.max(took);
        self.total += took;
        self.ticks += 1;
    }
}

/// The world `sim` gives for a match's settled inputs.
fn sim(settled: &[Vec<Input>], tuning: &Tuning) -> World {
    let mut script = Script::new();
    for inputs in settled {
        script.add(inputs, 1);
    }
    let run = Run::<World>::new(1, tuning.clone(), script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    runner.state().clone()
}

/// A client a seat plays `end` frames at `load` chasers over a link whose packets
/// take `latency` ticks and of which `loss` in a thousand are lost.
fn played(load: u32, end: u64, latency: (u64, u64), loss: u32) -> [Client; PLAYERS] {
    let tuning = Tuning {
        load,
        ..Tuning::default()
    };
    let hub = PacketHub::new(PLAYERS as u32, 11, latency, loss);
    let mut clients = [0, 1, 2, 3].map(|seat| Client::new(&hub, seat, &tuning));
    for _ in 0..end * 4 {
        if clients.iter().all(|client| client.done(end)) {
            break;
        }
        hub.tick();
        for client in &mut clients {
            client.tick(end);
        }
    }
    assert!(
        clients.iter().all(|client| client.done(end)),
        "the match did not end"
    );
    let first = &clients[0].settled;
    assert!(clients.iter().all(|client| client.settled == *first));
    let state = sim(first, &tuning);
    for client in &clients {
        assert_eq!(client.link.rollback().desync(), None);
        assert_eq!(client.link.rollback().settled(), end);
        assert!(
            *client.link.state() == state,
            "player {} did not end on the world sim gives",
            client.seat + 1
        );
    }
    clients
}

#[test]
fn four_clients_that_guess_wrong_every_frame_end_on_the_world_sim_gives() {
    // Two to six frames late, 33 to 100 ms, and a tenth of the packets lost.
    let clients = played(200, 600, (2, 6), 100);
    for client in &clients {
        // Every frame's guess was wrong, so about as many frames were stepped
        // again as the link is late, each display frame.
        assert!(client.again > 600, "{} stepped again", client.again);
        assert!(client.deepest >= 4, "the deepest was {}", client.deepest);
        assert!(client.deepest <= u64::from(WINDOW));
    }
    let world = clients[0].link.state();
    assert_eq!(world.chasers.len(), 200);
    assert!(world.players.iter().all(|dot| dot.pops > 0), "{world:?}");
}

#[test]
fn what_a_match_costs_at_each_load() {
    println!("load   again/frame  deepest  waited  mean ms  longest ms");
    for load in [LOADS[2], LOADS[3], LOADS[4], LOADS[6]] {
        let clients = played(load, 600, (2, 6), 100);
        for client in &clients {
            println!(
                "{load:<6} {:<12.1} {:<8} {:<7} {:<8.2} {:.2}",
                client.again as f64 / client.ticks as f64,
                client.deepest,
                client.stalls,
                client.total.as_secs_f64() * 1000.0 / client.ticks as f64,
                client.longest.as_secs_f64() * 1000.0,
            );
        }
    }
}
