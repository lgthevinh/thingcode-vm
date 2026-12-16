//! Thingcode opcodes. Values are only appended, an existing value never changes.

pub const HLT: i32 = 0;
pub const PSH: i32 = 1;
pub const ADD: i32 = 2;
pub const SUB: i32 = 3;
pub const MUL: i32 = 4;
pub const DIV: i32 = 5;
pub const MOD: i32 = 6;
pub const GLOAD: i32 = 7;
pub const GSTORE: i32 = 8;
pub const JMP: i32 = 9;
pub const JNZ: i32 = 10;
pub const GT: i32 = 11;
pub const GTE: i32 = 12;
pub const LT: i32 = 13;
pub const LTE: i32 = 14;
pub const EQ: i32 = 15;
pub const NEQ: i32 = 16;
pub const CALL: i32 = 17;
pub const RET: i32 = 18;
pub const WAIT: i32 = 19;
pub const INVOKE_STATIC: i32 = 20;
pub const INVOKE_NATIVE: i32 = 21;
pub const MLOAD8: i32 = 22;
pub const MSTORE8: i32 = 23;
pub const MLOAD32: i32 = 24;
pub const MSTORE32: i32 = 25;
