//! The game: its assets folder is its asset list, the chasers are as many as
//! the load says and a digit of either player changes it, a shot chaser and a
//! touch are counted, each seat hears only its own, and a seat no one plays
//! has no dot.

use std::path::Path;

use engine::assets::check_folder;
use engine::prelude::*;
use nettest::{ARENA, Event, LOADS, POP_SOUND, SHOT_SOUND, Tuning, World};

/// The world and the events of `script` from seed 1, checked at every step.
fn run(script: &str, tuning: Tuning) -> (World, Vec<Event>) {
    let script = Script::parse_inline(script).expect("a valid inline script");
    let run = Run::<World>::new(1, tuning, script);
    let mut runner = run.runner();
    let mut events = Vec::new();
    while runner.frame() < run.end() {
        runner.step();
        events.extend(
            runner
                .step_events()
                .iter()
                .map(|framed| framed.event.clone()),
        );
        if let Err(why) = runner.state().check_invariants() {
            panic!("frame {}: {why}", runner.frame());
        }
    }
    (runner.into_state(), events)
}

#[test]
fn the_assets_folder_is_the_asset_list_and_it_loads() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if let Err(problems) = check_folder(&folder, World::ASSETS) {
        panic!("assets:\n{problems}");
    }
}

#[test]
fn the_chasers_are_as_many_as_the_load_and_a_digit_of_either_player_sets_it() {
    let tuning = Tuning::default();
    let world = World::new(1, tuning.clone());
    assert_eq!(world.chasers.len() as u32, tuning.load);
    assert!(
        world
            .chasers
            .iter()
            .all(|chaser| ARENA.contains(chaser.pos))
    );

    let (world, _) = run("wait:10 | wait:10", tuning.clone());
    assert_eq!(world.chasers.len() as u32, tuning.load);
    // Player 1 asks for the most, then player 2 for none.
    let (world, _) = run("wait:5 6 wait:5 | wait:11", tuning.clone());
    assert_eq!(
        (world.load, world.chasers.len()),
        (LOADS[6], LOADS[6] as usize)
    );
    let (world, _) = run("wait:5 6 wait:5 | wait:8 0 wait:2", tuning);
    assert_eq!((world.load, world.chasers.len()), (0, 0));
}

#[test]
fn a_shot_chaser_and_a_touch_are_counted_and_each_is_replaced() {
    // Both stand and shoot at the chasers that come: player 1 with the mouse
    // to the left, player 2 with Space, which shoots where it last aimed.
    let (world, events) = run(
        "mouse_left@40,160:600 | a:600 | away:600 | away:600",
        Tuning::default(),
    );
    let [one, two, three, four] = &world.players;
    assert!(!three.here && !four.here);
    assert_eq!(
        (three.pops, three.hurts, four.pops, four.hurts),
        (0, 0, 0, 0)
    );
    assert!(one.pops > 0 && two.pops > 0, "{one:?} {two:?}");
    assert!(one.hurts > 0 && two.hurts > 0, "{one:?} {two:?}");
    let count = |of: fn(&Event) -> bool| events.iter().filter(|event| of(event)).count() as u32;
    assert_eq!(
        count(|event| matches!(event, Event::Popped { .. })),
        one.pops + two.pops
    );
    assert_eq!(
        count(|event| matches!(event, Event::Hurt { .. })),
        one.hurts + two.hurts
    );
    // Each seat hears its own shot and its own hit, and nothing of the other's.
    let shot = Event::Shot { by: 1 };
    assert_eq!(World::sound_seat(&shot, 1), Some(SHOT_SOUND));
    assert_eq!(World::sound_seat(&shot, 0), None);
    let popped = Event::Popped { by: 0, chaser: 3 };
    assert_eq!(World::sound_seat(&popped, 0), Some(POP_SOUND));
    assert_eq!(World::sound_seat(&popped, 1), None);
    assert_eq!(
        World::sound_seat(&Event::Hurt { on: 0, chaser: 3 }, 0),
        None
    );
}

#[test]
fn the_other_player_s_aim_is_drawn_from_the_state() {
    let (world, _) = run(
        "wait:3 | @500,60 wait:2 | away:3 | wait:3",
        Tuning::default(),
    );
    assert_eq!(world.players[1].aim_at, vec2(500.0, 60.0));
    let mut list = DrawList::new();
    world.draw_seat(0, &mut list);
    // Player 3's seat is away: no dot and no aim.
    assert_eq!(list.tagged("aim").count(), 3);
    assert_eq!(list.tagged("player").count(), 3);
    assert_eq!(list.tagged("you").count(), 1);
    assert_eq!(list.tagged("chaser").count(), world.chasers.len());
}

#[test]
fn a_seat_that_is_away_is_neither_chased_nor_touched_and_one_alone_plays_alone() {
    // Players 3 and 4 are away throughout and are never touched; player 2
    // is away from frame 120 to frame 300, and its dot is back after.
    let (world, events) = run(
        "wait:600 | wait:120 away:180 wait:300 | away:600 | away:600",
        Tuning::default(),
    );
    assert!(world.players[1].here);
    let hurt_away = events
        .iter()
        .any(|event| matches!(event, Event::Hurt { on, .. } if *on >= 2));
    assert!(!hurt_away, "a seat that was away was touched");
    // Played alone, the other three seats are away.
    let mut world = World::new(1, Tuning::default());
    world.step(&Input::NONE, &mut Vec::new());
    let here: Vec<bool> = world.players.iter().map(|dot| dot.here).collect();
    assert_eq!(here, [true, false, false, false]);
}
