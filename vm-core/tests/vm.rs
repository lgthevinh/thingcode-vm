use vm_core::op::*;
use vm_core::{Engine, Error, ErrorKind, ErrorKind::*, MEM_LEN, NativeFn, Natives, STACK_LEN, Status, Vm, program};

const NONE: Natives<()> = Natives {
    common: &[],
    specific: &[],
};

/// Loads and runs a native-free program to its first stop.
fn run(prog: &[u8]) -> (Result<Status, Error>, Vm<'_, ()>) {
    let mut vm = Vm::new(NONE);
    vm.load(prog).unwrap();
    (vm.run(&mut ()), vm)
}

fn stack_after(prog: &[u8]) -> Vec<i32> {
    let (res, vm) = run(prog);
    assert_eq!(res, Ok(Status::Halted));
    vm.engine().stack().to_vec()
}

fn fault(prog: &[u8]) -> Error {
    run(prog).0.unwrap_err()
}

#[test]
fn arithmetic() {
    assert_eq!(stack_after(program![PSH, 2, PSH, 3, ADD, HLT]), [5]);
    assert_eq!(stack_after(program![PSH, 2, PSH, 3, SUB, HLT]), [-1]);
    assert_eq!(stack_after(program![PSH, -4, PSH, 3, MUL, HLT]), [-12]);
    assert_eq!(stack_after(program![PSH, -7, PSH, 2, DIV, HLT]), [-3]);
    assert_eq!(stack_after(program![PSH, -7, PSH, 2, MOD, HLT]), [-1]);
}

#[test]
fn arithmetic_wraps() {
    assert_eq!(stack_after(program![PSH, i32::MAX, PSH, 1, ADD, HLT]), [i32::MIN]);
    assert_eq!(stack_after(program![PSH, i32::MIN, PSH, -1, DIV, HLT]), [i32::MIN]);
    assert_eq!(stack_after(program![PSH, i32::MIN, PSH, -1, MOD, HLT]), [0]);
}

#[test]
fn divide_by_zero() {
    assert_eq!(
        fault(program![PSH, 1, PSH, 0, DIV, HLT]),
        Error { pc: 4, kind: DivByZero }
    );
    assert_eq!(fault(program![PSH, 1, PSH, 0, MOD, HLT]).kind, DivByZero);
}

#[test]
fn comparisons() {
    let cases = [
        (GT, [0, 0, 1]),
        (GTE, [0, 1, 1]),
        (LT, [1, 0, 0]),
        (LTE, [1, 1, 0]),
        (EQ, [0, 1, 0]),
        (NEQ, [1, 0, 1]),
    ];
    for (op, want) in cases {
        for (a, expect) in [1, 2, 3].into_iter().zip(want) {
            let prog = vm_core::encode::<24>(&[PSH, a, PSH, 2, op, HLT]);
            assert_eq!(stack_after(&prog), [expect], "op {op} a {a}");
        }
    }
}

#[test]
fn globals() {
    let (_, vm) = run(program![PSH, 7, GSTORE, 255, GLOAD, 255, HLT]);
    assert_eq!(vm.engine().stack(), [7]);
    assert_eq!(vm.engine().globals()[255], 7);

    assert_eq!(
        fault(program![GLOAD, 256]),
        Error {
            pc: 0,
            kind: BadGlobal(256)
        }
    );
    assert_eq!(fault(program![PSH, 1, GSTORE, -1]).kind, BadGlobal(-1));
}

#[test]
fn jumps() {
    assert_eq!(stack_after(program![JMP, 4, PSH, 1, PSH, 2, HLT]), [2]);
    assert_eq!(stack_after(program![PSH, 0, JNZ, 6, PSH, 1, HLT]), [1]);
    assert_eq!(stack_after(program![PSH, 5, JNZ, 6, PSH, 1, HLT]), Vec::<i32>::new());
    assert_eq!(fault(program![JMP, -1]).kind, PcOutOfRange);
    assert_eq!(
        fault(program![JMP, 100]),
        Error {
            pc: 100,
            kind: PcOutOfRange
        }
    );
}

#[test]
fn call_and_ret() {
    assert_eq!(stack_after(program![CALL, 3, HLT, PSH, 9, RET]), [9]);
    assert_eq!(
        fault(program![RET]),
        Error {
            pc: 0,
            kind: CallUnderflow
        }
    );
    // a function that calls itself forever
    assert_eq!(fault(program![CALL, 0]).kind, CallOverflow);
}

#[test]
fn stack_bounds() {
    assert_eq!(
        fault(program![ADD]),
        Error {
            pc: 0,
            kind: StackUnderflow
        }
    );
    let (res, vm) = run(program![PSH, 1, JMP, 0]);
    assert_eq!(res.unwrap_err().kind, StackOverflow);
    assert_eq!(vm.engine().stack().len(), STACK_LEN);
}

#[test]
fn running_off_the_end() {
    assert_eq!(
        fault(program![PSH, 1]),
        Error {
            pc: 2,
            kind: PcOutOfRange
        }
    );
    assert_eq!(fault(program![PSH]).kind, PcOutOfRange);
}

#[test]
fn bad_opcode_and_static() {
    assert_eq!(
        fault(program![99]),
        Error {
            pc: 0,
            kind: BadOpcode(99)
        }
    );
    assert_eq!(fault(program![INVOKE_STATIC]).kind, NotImplemented);
}

#[test]
fn bad_program_length() {
    let mut vm = Vm::new(NONE);
    assert_eq!(vm.load(&[0, 0, 0]), Err(BadProgram));
    assert_eq!(vm.run(&mut ()), Ok(Status::Halted));
}

#[test]
fn memory() {
    assert_eq!(
        stack_after(program![PSH, 10, PSH, 0x1ff, MSTORE8, PSH, 10, MLOAD8, HLT]),
        [0xff]
    );
    assert_eq!(
        stack_after(program![
            PSH, 1, PSH, -2, MSTORE32, PSH, 1, MLOAD32, PSH, 1, MLOAD8, HLT
        ]),
        [-2, 0xfe]
    );
    assert_eq!(stack_after(program![PSH, MEM_LEN as i32 - 4, MLOAD32, HLT]), [0]);
    assert_eq!(
        fault(program![PSH, MEM_LEN as i32 - 3, MLOAD32]).kind,
        BadMem {
            ptr: MEM_LEN as i32 - 3,
            len: 4
        }
    );
    assert_eq!(fault(program![PSH, -1, MLOAD8]).kind, BadMem { ptr: -1, len: 1 });
}

#[test]
fn wait_resumes() {
    let mut vm = Vm::new(NONE);
    vm.load(program![PSH, 200, WAIT, PSH, -5, WAIT, PSH, 1, HLT]).unwrap();
    assert_eq!(vm.run(&mut ()), Ok(Status::Waiting(200)));
    assert_eq!(vm.run(&mut ()), Ok(Status::Waiting(0)));
    assert_eq!(vm.run(&mut ()), Ok(Status::Halted));
    assert_eq!(vm.engine().stack(), [1]);
    assert_eq!(vm.run(&mut ()), Ok(Status::Halted));
}

#[test]
fn load_clears_state() {
    let mut vm = Vm::new(NONE);
    vm.load(program![PSH, 1, GSTORE, 0, PSH, 0, PSH, 7, MSTORE8, PSH, 3, HLT])
        .unwrap();
    vm.run(&mut ()).unwrap();
    vm.load(program![GLOAD, 0, PSH, 0, MLOAD8, HLT]).unwrap();
    vm.run(&mut ()).unwrap();
    assert_eq!(vm.engine().stack(), [0, 0]);
}

/// Records each native call as (name, args).
#[derive(Default)]
struct Recorder(Vec<(&'static str, Vec<i32>)>);

impl Recorder {
    fn call(&mut self, name: &'static str, args: Vec<i32>) -> Result<(), ErrorKind> {
        self.0.push((name, args));
        Ok(())
    }
}

const MOTOR: i32 = 0x8000;
const SERVO: i32 = 0x8001;
const BUZZ: i32 = 0x8003;
const LED: i32 = 0x8004;

fn two(e: &mut Engine) -> Result<Vec<i32>, ErrorKind> {
    let b = e.pop()?;
    let a = e.pop()?;
    Ok(vec![a, b])
}

const SPECIFIC: &[NativeFn<Recorder>] = &[
    |e, r| r.call("motor", two(e)?),
    |e, r| r.call("servo", two(e)?),
    |_, _| Err(NativeFailed),
    |e, r| r.call("buzz", vec![e.pop()?]),
    |e, r| r.call("led", two(e)?),
];

fn run_with_natives(prog: &[u8]) -> (Recorder, Vec<u32>) {
    let mut vm = Vm::new(Natives {
        common: &[],
        specific: SPECIFIC,
    });
    vm.load(prog).unwrap();
    let mut rec = Recorder::default();
    let mut waits = Vec::new();
    while let Status::Waiting(ms) = vm.run(&mut rec).unwrap() {
        waits.push(ms);
    }
    (rec, waits)
}

#[test]
fn natives() {
    let mut vm = Vm::new(Natives {
        common: &[],
        specific: SPECIFIC,
    });
    vm.load(program![INVOKE_NATIVE, 0x8002]).unwrap();
    assert_eq!(
        vm.run(&mut Recorder::default()),
        Err(Error {
            pc: 0,
            kind: NativeFailed
        })
    );
    vm.load(program![INVOKE_NATIVE, 0x8005]).unwrap();
    assert_eq!(vm.run(&mut Recorder::default()).unwrap_err().kind, BadNative(0x8005));
    vm.load(program![INVOKE_NATIVE, 0]).unwrap();
    assert_eq!(vm.run(&mut Recorder::default()).unwrap_err().kind, BadNative(0));
    vm.load(program![INVOKE_NATIVE, 0x10000]).unwrap();
    assert_eq!(vm.run(&mut Recorder::default()).unwrap_err().kind, BadNative(0x10000));
}

/// docs/example_programs/prog1.md
#[test]
fn prog1_multiply_until_over_1000() {
    #[rustfmt::skip]
    let (res, vm) = run(program![
        PSH, 10, GSTORE, 0, GLOAD, 0, PSH, 1000, GT, JNZ, 20,
        GLOAD, 0, PSH, 5, MUL, GSTORE, 0, JMP, 4, HLT,
    ]);
    assert_eq!(res, Ok(Status::Halted));
    assert_eq!(vm.engine().pc(), 21);
    assert_eq!(vm.engine().stack(), []);
    assert_eq!(vm.engine().globals()[0], 1250);
}

/// docs/example_programs/prog2.md
#[test]
fn prog2_beep_and_blink() {
    #[rustfmt::skip]
    let (rec, waits) = run_with_natives(program![
        PSH, 3, GSTORE, 0,
        PSH, 1, PSH, 100, INVOKE_NATIVE, LED,
        PSH, 50, INVOKE_NATIVE, BUZZ,
        PSH, 200, WAIT,
        PSH, 1, PSH, 0, INVOKE_NATIVE, LED,
        PSH, 0, INVOKE_NATIVE, BUZZ,
        PSH, 200, WAIT,
        GLOAD, 0, PSH, 1, SUB, GSTORE, 0,
        GLOAD, 0, JNZ, 4,
        HLT,
    ]);
    assert_eq!(waits, [200; 6]);
    let blink = [
        ("led", vec![1, 100]),
        ("buzz", vec![50]),
        ("led", vec![1, 0]),
        ("buzz", vec![0]),
    ];
    assert_eq!(rec.0, [blink.clone(), blink.clone(), blink].concat());
}

/// docs/example_programs/prog3.md
#[test]
fn prog3_drive_and_sweep() {
    #[rustfmt::skip]
    let (rec, waits) = run_with_natives(program![
        PSH, 1, PSH, 60, INVOKE_NATIVE, MOTOR,
        PSH, 2, PSH, 60, INVOKE_NATIVE, MOTOR,
        PSH, 1000, WAIT,
        CALL, 62,
        PSH, 0, GSTORE, 0,
        PSH, 1, GLOAD, 0, INVOKE_NATIVE, SERVO,
        PSH, 300, WAIT,
        GLOAD, 0, PSH, 30, ADD, GSTORE, 0,
        GLOAD, 0, PSH, 180, LTE, JNZ, 21,
        PSH, 1, PSH, 90, INVOKE_NATIVE, SERVO,
        PSH, 50, INVOKE_NATIVE, BUZZ,
        PSH, 100, WAIT,
        PSH, 0, INVOKE_NATIVE, BUZZ,
        HLT,
        PSH, 1, PSH, 0, INVOKE_NATIVE, MOTOR,
        PSH, 2, PSH, 0, INVOKE_NATIVE, MOTOR,
        RET,
    ]);

    let mut want = vec![
        ("motor", vec![1, 60]),
        ("motor", vec![2, 60]),
        ("motor", vec![1, 0]),
        ("motor", vec![2, 0]),
    ];
    want.extend((0..=180).step_by(30).map(|a| ("servo", vec![1, a])));
    want.extend([("servo", vec![1, 90]), ("buzz", vec![50]), ("buzz", vec![0])]);
    assert_eq!(rec.0, want);

    let mut want_waits = vec![1000];
    want_waits.extend([300; 7]);
    want_waits.push(100);
    assert_eq!(waits, want_waits);
}
