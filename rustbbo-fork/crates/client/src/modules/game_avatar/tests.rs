use glam::DVec3;
use proto::messages::UnitKind;
use proto::wire::{Reader, Writer};
use room::motion::Move;

use super::{Unit, Units};

fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    out[6..].to_vec()
}

fn feed(units: &mut Units, name: &str, now_ms: f64, f: impl FnOnce(&mut Writer)) {
    let b = body(f);
    units.handle(name, &mut Reader::new(&b), now_ms, &mut Default::default(), None).unwrap();
}

pub(super) fn standing_unit() -> Unit {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(0).int(0).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    units.map.remove(&5).unwrap()
}

#[test]
fn a_status_marked_as_keeping_its_place_does_not_interrupt_a_slide() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    let unit = units.map.get_mut(&5).unwrap();
    let step = Move { animation_time: Some(1000), ..Move::to(Some(DVec3::new(7.0, 4.0, 0.0))) };
    unit.motion.move_to(DVec3::new(3.0, 4.0, 0.0), step, 100);
    let status = |units: &mut Units, now_ms: f64, status: &str| {
        feed(units, "UserUpdate", now_ms, |w| {
            w.int(1).int(5).int(7).int(4).str("0.0").int(4).int(2).int(0).str(status).int(0);
        });
        let unit = units.map.get_mut(&5).unwrap();
        unit.motion.update(350);
        unit.motion.position()
    };
    assert_eq!(status(&mut units, 200.0, "/wf/"), DVec3::new(4.0, 4.0, 0.0));
    assert_eq!(units.map[&5].body, 90);
    assert_eq!(status(&mut units, 300.0, "//"), DVec3::new(7.0, 4.0, 0.0));
}

#[test]
fn walking_with_jumping_power_draws_an_arc() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    feed(&mut units, "UserUpdate", 1000.0, |w| {
        w.int(1).int(5).int(3).int(4).str("0.0").int(2).int(2).int(100).str("/mv 4,4,0.0/").int(0);
    });
    let unit = units.map.get_mut(&5).unwrap();
    unit.motion.update(1251);
    assert!(unit.motion.position().z > 0.2, "{:?}", unit.motion.position());
}

#[test]
fn pet_units_follow_statuses_figures_and_gestures() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    let pet = units.map[&5].pet.as_ref().unwrap();
    assert!(pet.object.riding);
    assert_eq!((pet.object.figure.palette_id, pet.object.direction), (Some(2), 90));
    feed(&mut units, "UserUpdate", 100.0, |w| {
        w.int(1).int(5).int(3).int(4).str("0.0").int(4).int(2).int(0).str("/sit 0.0/gst sml/").int(0);
    });
    let pet = &units.map[&5].pet.as_ref().unwrap().object;
    assert_eq!((pet.posture.as_str(), pet.gesture.as_str(), pet.head_direction, pet.direction), ("sit", "sml", Some(180), 90));
    feed(&mut units, "PetFigureUpdate", 200.0, |w| {
        w.int(5).int(77).int(0).int(6).str("ff00ff").int(0).int(1).int(2).int(3).int(4).bool(true).bool(false);
    });
    feed(&mut units, "UserUpdate", 300.0, |w| {
        w.int(1).int(5).int(3).int(4).str("0.0").int(2).int(2).int(0).str("/gst joy/").int(0);
    });
    let pet = &units.map[&5].pet.as_ref().unwrap().object;
    assert_eq!((pet.figure.palette_id, pet.figure.color, pet.riding), (Some(6), Some(0xFF00FF), false));
    assert_eq!(pet.figure.custom_parts.len(), 1);
    assert_eq!((pet.posture.as_str(), pet.gesture.as_str()), ("sit", "joy"), "a lone gesture keeps the posture");
}

#[test]
fn a_user_blocked_before_joining_shows_nothing_until_unblocked() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    units.map.get_mut(&5).unwrap().info.kind = proto::messages::UnitKind::User;
    let mut social = crate::session::social::Social::default();
    social.blocked.insert(77);
    units.mark_blocked(&social);
    assert!(units.map[&5].blocked && units.map[&5].info.name.is_empty() && units.map[&5].info.figure.is_empty());
    units.unblock(77);
    assert_eq!((units.map[&5].blocked, units.map[&5].info.name.as_str()), (false, "Rex"));
}

#[test]
fn somebody_hidden_keeps_the_name_and_marks_the_tile_only_while_standing() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    let mut hidden = crate::session::hidden::HiddenPeople::default();
    hidden.hide(77, "Rex", None);
    units.mark_hidden(&hidden, Some(9));
    assert!(!units.map[&5].is_hidden, "a pet with the same number is somebody else");
    units.map.get_mut(&5).unwrap().info.kind = UnitKind::User;
    units.mark_hidden(&hidden, Some(9));
    assert_eq!((units.map[&5].is_hidden, units.map[&5].info.name.as_str()), (true, "Rex"));
    assert_eq!(units.hidden_tiles().collect::<Vec<_>>(), [(3, 4)]);
    feed(&mut units, "UserUpdate", 1000.0, |w| {
        w.int(1).int(5).int(3).int(4).str("0.0").int(2).int(2).int(0).str("/mv 4,4,0.0/").int(0);
    });
    assert_eq!(units.hidden_tiles().count(), 0);
    units.mark_hidden(&hidden, Some(77));
    assert!(!units.map[&5].is_hidden, "nobody is hidden from themselves");
    let mut by_team = crate::session::hidden::HiddenPeople::default();
    by_team.take_out(&["REX".into()]);
    units.mark_hidden(&by_team, Some(9));
    assert!(units.map[&5].is_hidden, "the team hides by name");
    units.mark_hidden(&by_team, Some(77));
    assert!(!units.map[&5].is_hidden, "not even then from themselves");
    hidden.show(77, None);
    units.mark_hidden(&hidden, Some(9));
    assert!(!units.map[&5].is_hidden);
}

#[test]
fn a_user_is_found_when_they_enter_leave_or_return_with_another_index() {
    let enter = |units: &mut Units, index: i32, id: i32| {
        feed(units, "Users", 0.0, |w| {
            w.int(1).int(id).str("Rex").str("").str("0 2 ffffff").int(index).int(3).int(4).str("0.0").int(2).int(2);
            w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
        });
        units.map.get_mut(&index).unwrap().info.kind = UnitKind::User;
    };
    let mut units = Units::default();
    assert_eq!(units.index_of_user(7), None);
    enter(&mut units, 1, 9);
    enter(&mut units, 2, 7);
    assert_eq!((units.index_of_user(7), units.index_of_user(9), units.index_of_user(7)), (Some(2), Some(1), Some(2)));
    units.map.remove(&2);
    assert_eq!(units.index_of_user(7), None);
    enter(&mut units, 5, 7);
    assert_eq!(units.index_of_user(7), Some(5));
    enter(&mut units, 5, 9);
    assert_eq!(units.index_of_user(7), None);
    units.map.clear();
    assert_eq!(units.index_of_user(9), None);
}

#[test]
fn units_on_the_same_spot_go_behind_the_ones_that_came_before() {
    let enter = |units: &mut Units, index: i32| {
        feed(units, "Users", 0.0, |w| {
            w.int(1).int(index).str("Rex").str("").str("0 2 ffffff").int(index).int(3).int(4).str("0.0").int(2).int(2);
            w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
        });
    };
    let nearest_first = |units: &Units| {
        let mut found: Vec<(f64, i32)> = units.map.iter().map(|(&index, unit)| (unit.arrival.behind_earlier(700.0), index)).collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, index)| index).collect::<Vec<_>>()
    };
    let mut units = Units::default();
    for index in [8, 2, 5, 8] {
        enter(&mut units, index);
    }
    assert_eq!(nearest_first(&units), [8, 2, 5]);
    units.map.remove(&8);
    enter(&mut units, 8);
    assert_eq!(nearest_first(&units), [2, 5, 8]);
}

#[test]
fn the_six_seven_gesture_plays_for_its_time() {
    let mut units = Units::default();
    feed(&mut units, "Users", 0.0, |w| {
        w.int(1).int(77).str("Rex").str("").str("0 2 ffffff").int(5).int(3).int(4).str("0.0").int(2).int(2);
        w.int(0).int(9).str("Owner").int(0).bool(false).bool(true).bool(false).bool(false).bool(false).bool(false).int(3).str("");
    });
    feed(&mut units, "Expression", 1000.0, |w| {
        w.int(5).int(67);
    });
    let actions = &mut units.map.get_mut(&5).unwrap().actions;
    let gesture = |now_ms: f64, actions: &mut super::actions::UnitActions| {
        actions.tick(now_ms);
        actions.expression().map(|expression| expression.action())
    };
    assert_eq!(gesture(1990.0, actions), Some(("dance", "sixseven")));
    assert_eq!(gesture(1991.0, actions), None);
}

const SEATED: i32 = 5;

type Told = (&'static str, fn(&mut Units));

fn arrives(units: &mut Units, now_ms: f64) {
    feed(units, "Users", now_ms, |w| {
        w.int(1).int(77).str("Pip").str("").str("hd-180-1").int(SEATED).int(3).int(4).str("0.0").int(2).int(1);
        w.str("m").int(0).int(0).str("").str("").int(0).bool(false).str("").str("").int(0).int(0).int(0);
    });
}

fn is_told(units: &mut Units, now_ms: f64, status: &str) {
    feed(units, "UserUpdate", now_ms, |w| {
        w.int(1).int(SEATED).int(3).int(4).str("0.0").int(4).int(4).int(0).str(status).int(0);
    });
}

fn seated() -> Units {
    let mut units = Units::default();
    arrives(&mut units, 0.0);
    is_told(&mut units, 100.0, "/sit 1.0 0/");
    units
}

#[test]
fn who_walks_ahead_to_a_seat_stays_seated_when_it_is_told_to_keep_its_place() {
    let mut units = Units::default();
    arrives(&mut units, 0.0);
    let walk = |units: &mut Units, now_ms: f64| {
        let unit = units.map.get_mut(&SEATED).unwrap();
        unit.motion.update(now_ms as i64);
        unit.walk_on(now_ms);
    };
    walk(&mut units, 1000.0);
    units.map.get_mut(&SEATED).unwrap().plan_ahead(vec![DVec3::new(4.0, 4.0, 0.0)], 1000.0);
    is_told(&mut units, 1100.0, "/mv 4,4,0.0/");
    walk(&mut units, 1600.0);
    is_told(&mut units, 1700.0, "/wf/sit 1.0 0/");
    walk(&mut units, 1720.0);
    assert_eq!(units.map[&SEATED].posture.as_deref(), Some("sit"));
}

#[test]
fn nothing_that_is_not_a_posture_makes_somebody_stand_up() {
    let told: [Told; 8] = [
        ("carries", |units| feed(units, "CarryObject", 200.0, |w| _ = w.int(SEATED).int(9))),
        ("uses", |units| feed(units, "UseObject", 200.0, |w| _ = w.int(SEATED).int(9))),
        ("waves", |units| feed(units, "Expression", 200.0, |w| _ = w.int(SEATED).int(1))),
        ("freezes", |units| feed(units, "AvatarEffect", 200.0, |w| _ = w.int(SEATED).int(218).int(0))),
        ("shows a sign", |units| is_told(units, 200.0, "/sign 16/")),
        ("keeps its place", |units| is_told(units, 200.0, "/wf/sit 1.0 0/")),
        ("keeps its seat", |units| is_told(units, 200.0, "/sit 1.0 0/sign 16/")),
        ("is told again", |units| arrives(units, 200.0)),
    ];
    let stands_up = |tell: fn(&mut Units)| {
        let mut units = seated();
        tell(&mut units);
        units.map[&SEATED].posture.as_deref() != Some("sit")
    };
    let wrong: Vec<&str> = told.into_iter().filter(|(_, tell)| stands_up(*tell)).map(|(what, _)| what).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn who_is_turned_on_a_seat_takes_a_side_that_can_be_drawn_seated() {
    let mut units = seated();
    let unit = units.map.get_mut(&SEATED).unwrap();
    let sides = |unit: &mut Unit, body: i32, head: i32| {
        (unit.body, unit.head) = (body, head);
        unit.facing()
    };
    assert_eq!(sides(unit, 180, 180), (180, 180));
    assert_eq!(sides(unit, 135, 135), (180, 135), "the head turns on a chair");
    assert_eq!(sides(unit, 315, 0), (0, 0));
    unit.can_stand_up = true;
    assert_eq!(sides(unit, 45, 45), (90, 90));
    unit.posture = Some("std".into());
    assert_eq!(sides(unit, 45, 135), (45, 135));
}
