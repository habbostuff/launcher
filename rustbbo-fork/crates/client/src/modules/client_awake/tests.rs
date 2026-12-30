use proto::messages::{RoomUnit, UnitKind};
use room::heightmap::FloorMap;

use super::*;
use crate::engine::Engine;
use crate::host::{Event, Me};
use crate::modules::game_avatar::Unit;
use crate::modules::game_room::RoomView;

const ME: i32 = 7;
const INDEX: i32 = 3;
/// The length and the number of the message.
const HEADER: usize = 6;

fn pip() -> RoomUnit {
    RoomUnit {
        web_id: ME,
        name: "Pip".into(),
        motto: String::new(),
        figure: String::new(),
        index: INDEX,
        x: 1,
        y: 1,
        z: 0.0,
        direction: 2,
        kind: UnitKind::User,
        sex: "M".into(),
        group_id: 0,
        group_name: String::new(),
        achievement_score: 0,
        moderator: false,
        collectibles: Default::default(),
        badges_rank: 0,
        room_group_role: 0,
        pet: None,
        rentable: None,
    }
}

fn in_a_room() -> Engine {
    let mut engine = Engine::new(Default::default(), |modules| {
        modules.register::<Awake>();
    });
    engine.modules.load(&mut engine.state, "client_awake").expect("the module");
    engine.state.me = Some(Me { id: ME, ..Me::default() });
    engine.state.room = Some(RoomView::arena(9, FloorMap::parse("xxxxx\rx000x\rx000x\r", false, -1)));
    engine.state.units.insert(INDEX, Unit::new(pip(), 0.0));
    engine
}

fn sent_after(engine: &mut Engine, seconds: f32) -> Vec<(String, Vec<u8>)> {
    engine.modules.update(&mut engine.state, seconds);
    let mut sent = Vec::new();
    engine.modules.bus.outbox.drain(|name, body| sent.push((name.to_owned(), body[HEADER..].to_vec())));
    sent
}

fn numbers(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_be_bytes()).collect()
}

#[test]
fn nothing_is_sent_until_the_player_asks_for_it() {
    let mut engine = in_a_room();
    assert!(sent_after(&mut engine, 1.0).is_empty() && sent_after(&mut engine, 600.0).is_empty());
}

#[test]
fn it_sends_one_sign_a_minute_until_it_is_turned_off() {
    let mut engine = in_a_room();
    assert!(engine.state.habits.switch_awake());
    assert!(sent_after(&mut engine, 1.0).is_empty() && sent_after(&mut engine, 59.0).is_empty());
    let sign = vec![("AvatarExpression".to_owned(), numbers(&[0]))];
    assert_eq!(sent_after(&mut engine, 1.5), sign);
    assert!(sent_after(&mut engine, 30.0).is_empty());
    assert_eq!(sent_after(&mut engine, 31.0), sign);
    assert!(!engine.state.habits.switch_awake());
    assert!(sent_after(&mut engine, 600.0).is_empty());
}

#[test]
fn whoever_dances_goes_on_dancing() {
    let mut engine = in_a_room();
    engine.state.units.map.get_mut(&INDEX).expect("the player").dance = Some(2);
    assert_eq!(sign(&engine.state), Some(Sign::Step(5, 3)));
    engine.state.units.map.get_mut(&INDEX).expect("the player").posture = Some(POSTURE_SIT.into());
    assert_eq!(sign(&engine.state), Some(Sign::Expression));
}

#[test]
fn it_goes_on_in_the_next_room() {
    let mut engine = in_a_room();
    engine.state.habits.switch_awake();
    engine.modules.emit(&mut engine.state, Event::RoomLeft);
    let room = engine.state.room.take();
    assert!(sent_after(&mut engine, 1.0).is_empty() && sent_after(&mut engine, 600.0).is_empty());
    engine.state.room = room;
    assert!(sent_after(&mut engine, 1.0).is_empty());
    assert_eq!(sent_after(&mut engine, 61.0), vec![("AvatarExpression".to_owned(), numbers(&[0]))]);
}

#[test]
fn whoever_only_watches_the_room_sends_nothing() {
    let mut engine = in_a_room();
    engine.state.me = None;
    engine.state.habits.switch_awake();
    sent_after(&mut engine, 1.0);
    assert!(sent_after(&mut engine, 61.0).is_empty());
}
