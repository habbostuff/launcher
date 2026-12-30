pub const STYLE: &str = "
.stack { gap: 6px; }
.tight { gap: 3px; }
.line { flex-direction: row; gap: 6px; align-items: center; }
.cells { flex-direction: row; gap: 6px; }
.share { flex-grow: 1; width: 0; }
.words { font-size: 12px; color: #000000; }
.note { font-size: 11px; color: #5a5a5a; }
.section { flex-direction: row; gap: 8px; align-items: center; }
.heading { font-size: 13px; color: #397a91; }
.rule { height: 2px; flex-grow: 1; background-color: #d6d5d3ff; }
.push { height: 28px; }
.link { font-size: 12px; color: #397a91; }
.setting { flex-direction: row; gap: 8px; align-items: center; min-height: 34px; padding: 3px 9px 3px 10px; --color: #e3e3e300; }
.tall { gap: 2px; padding: 5px 9px 7px 10px; --color: #e3e3e300; }
.name { font-size: 12px; color: #000000; }
.switch { width: 38px; height: 21px; }
.menu { width: 166px; height: 24px; }
.slide { width: 140px; height: 30px; }
.track { position: absolute; top: 11px; width: 140px; height: 8px; --color: #cccccc00; }
.filled { position: absolute; top: 11px; width: 140px; height: 8px; --color: #418db000; }
.knob { position: absolute; top: 6px; width: 14px; height: 18px; --color: #ffffff00; }
.amount { width: 44px; font-size: 12px; color: #333333; }
.field { padding: 3px 4px; --color: #ffffff00; }
.write { font-size: 12px; color: #000000; }
.hole { flex-direction: row; align-items: center; }
.side { flex-direction: row; }
.wall { width: 1px; height: 17px; background-color: #999999ff; }
.arrows { width: 13px; }
.arrow { width: 13px; height: 8px; align-items: center; justify-content: center; }
.between { width: 13px; height: 1px; background-color: #999999ff; }
.arrow-ground { position: absolute; width: 13px; height: 8px; background-color: #d9d9d9ff; }
.tip-of-it { width: 5px; height: 3px; }
.dot-ink { position: absolute; width: 1px; height: 1px; background-color: #333333ff; }
.dot { width: 17px; height: 17px; }
.tabs { flex-direction: row; gap: 4px; }
.tab-words { font-size: 12px; }
.aside { padding: 6px; --color: #f0f0f000; }
.box { gap: 6px; padding: 8px; --color: #e9e9e900; }
.whole { padding: 4px 8px; --color: #e3e3e300; }
.swatch { width: 44px; height: 22px; }
.bar { height: 14px; }
.card { gap: 6px; padding: 10px 10px 10px 10px; }
.room { padding: 12px 12px 12px 12px; gap: 6px; }
.badge { width: 20px; height: 20px; }
.owner { position: absolute; left: 9px; top: -29px; width: 20px; height: 20px; }
.slot { width: 40px; height: 40px; }
.slot-across { position: absolute; top: 1px; width: 40px; height: 38px; background-color: #6b6b6bff; }
.slot-down { position: absolute; left: 1px; width: 38px; height: 40px; background-color: #6b6b6bff; }
.slot-ground { position: absolute; left: 1px; top: 1px; width: 38px; height: 38px; background-color: #262626ff; }
.active-edge { background-color: #52b6e2ff; }
.active-ground { left: 2px; top: 2px; width: 36px; height: 36px; background-color: #204252ff; }
.slot-picture { position: absolute; width: 40px; height: 40px; }
.slot-number { position: absolute; left: 3px; top: 0px; width: 34px; height: 14px; font-size: 9px; color: #bebebe; }
.slot-count { position: absolute; height: 11px; top: 27px; background-color: #1a1a1ab8; }
.slot-digits { position: absolute; left: 0px; top: -2px; height: 14px; font-size: 9px; color: #ffffff; }
.none-left { color: #ff786e; }
.plus-across { position: absolute; left: 16px; top: 20px; width: 9px; height: 1px; background-color: #696969ff; }
.plus-down { position: absolute; left: 20px; top: 16px; width: 1px; height: 9px; background-color: #696969ff; }
.cell { width: 40px; height: 40px; --color: #cacaca00; }
.cell-number { color: #5a5a5a; }
.cell-count { position: absolute; top: 2px; height: 12px; background-color: #ffffffff; }
.cell-digits { color: #2f6982; }
.cell-gone { color: #c0392b; }
.plate { position: absolute; left: 7px; top: -31px; width: 24px; height: 24px; --color: #a9c9d700; }
";

pub const CARD_STYLE: &str = "
.words { font-size: 9px; color: #ffffff; }
.note { font-size: 9px; color: #c8c8c8; }
.heading { font-size: 9px; color: #ffffff; }
.name { font-size: 9px; color: #ffffff; }
.link { font-size: 9px; color: #ffffff; }
.amount { font-size: 9px; color: #ffffff; }
.strong { font-family: Volter Bold; }
.rule { height: 1px; background-color: #333333ff; }
.setting { --color: #66666600; }
.tall { --color: #66666600; }
.whole { --color: #66666600; }
.box { --color: #66666600; }
.edge { padding: 1px; }
.across { position: absolute; top: 1px; background-color: #6b6b6bff; }
.down { position: absolute; left: 1px; background-color: #6b6b6bff; }
.hole { background-color: #262626ff; }
.written { padding: 2px 3px 1px 3px; }
.wall { background-color: #6b6b6bff; }
.between { background-color: #6b6b6bff; }
.dot-ink { background-color: #d0d0d0ff; }
.quiet { height: 18px; }
.quiet-box { position: absolute; }
.quiet-across { position: absolute; top: 1px; background-color: #6b6b6bff; }
.quiet-down { position: absolute; left: 1px; background-color: #6b6b6bff; }
.quiet-ground { position: absolute; left: 1px; top: 1px; background-color: #262626ff; }
.quiet-write { position: absolute; left: 4px; top: 3px; }
.quiet-pen { position: absolute; top: 1px; }
.arrow-ground { background-color: #3a3a3aff; }
.write { font-size: 9px; color: #ffffff; }
";
pub const CARD_LETTERS: &str = "9";

pub const ROW_PADDING: i32 = 19;
pub const CARD_PADDING: i32 = 20;
pub const GAP: i32 = 6;
pub const WHOLE_PADDING: i32 = 16;
pub const BOX_PADDING: i32 = 16;
pub const BUTTON_PADDING: i32 = 28;
pub const TAB_PADDING: i32 = 20;
pub const LIST_BAR: i32 = 22;
pub const FRAME_PADDING: i32 = 32;
pub const LINE_HEIGHT: i32 = 16;
pub const CARD_LINE_HEIGHT: i32 = 12;
