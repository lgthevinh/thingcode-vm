use vm_core::op::*;
use vm_core::{Engine, Error, ErrorKind, ErrorKind::*, Memory, NATIVE_SPECIFIC_BASE, Runtime, Status, Vm};

fn prog(words: &[i32]) -> &'static [u8] {
    words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>().leak()
}

const STACK_LEN: usize = 4;
const CALL_DEPTH: usize = 4;
const MEM_LEN: usize = 64;

#[derive(Default)]
struct Rt(Vec<(i32, i32)>);

const RECORD: i32 = NATIVE_SPECIFIC_BASE;
const FAIL: i32 = NATIVE_SPECIFIC_BASE + 1;

impl Runtime for Rt {
    fn allocate(&mut self) -> Memory<'static> {
        Memory {
            stack: vec![0; STACK_LEN].leak(),
            call_stack: vec![0; CALL_DEPTH].leak(),
            mem: vec![0; MEM_LEN].leak(),
        }
    }

    fn invoke(&mut self, id: i32, e: &mut Engine) -> Result<(), ErrorKind> {
        match id {
            RECORD => {
                let arg = e.pop()?;
                self.0.push((id, arg));
                Ok(())
            }
            FAIL => Err(NativeFailed),
            _ => Err(BadNative(id)),
        }
    }
}

fn run(words: &[i32]) -> (Result<Status, Error>, Vm<'static>, Rt) {
    let mut rt = Rt::default();
    let mut vm = Vm::new(&mut rt);
    vm.load(prog(words)).unwrap();
    let res = vm.run(&mut rt);
    (res, vm, rt)
}

#[test]
fn faults_halt_instead_of_panicking() {
    let mem_end = MEM_LEN as i32;
    let cases: &[(&[i32], usize, ErrorKind)] = &[
        (&[ADD], 0, StackUnderflow),
        (&[PSH, 1, PSH, 1, PSH, 1, PSH, 1, PSH, 1], 8, StackOverflow),
        (&[CALL, 0], 0, CallOverflow),
        (&[PSH, 1], 2, PcOutOfRange),
        (&[PSH], 0, PcOutOfRange),
        (&[JMP, -1], 0, PcOutOfRange),
        (&[RET], 0, CallUnderflow),
        (
            &[PSH, mem_end - 3, MLOAD32],
            2,
            BadMem {
                ptr: mem_end - 3,
                len: 4,
            },
        ),
        (&[PSH, -1, PSH, 0, MSTORE8], 4, BadMem { ptr: -1, len: 1 }),
        (&[PSH, 1, PSH, 0, DIV], 4, DivByZero),
        (&[PSH, 1, PSH, 0, MOD], 4, DivByZero),
        (&[99], 0, BadOpcode(99)),
        (&[INVOKE_STATIC], 0, NotImplemented),
        (&[INVOKE_NATIVE, 0x10000], 0, BadNative(0x10000)),
        (&[INVOKE_NATIVE, FAIL + 1], 0, BadNative(FAIL + 1)),
        (&[INVOKE_NATIVE, FAIL], 0, NativeFailed),
    ];

    for &(words, pc, kind) in cases {
        let (res, mut vm, mut rt) = run(words);
        assert_eq!(res, Err(Error { pc, kind }), "{words:?}");
        assert_eq!(vm.run(&mut rt), Ok(Status::Halted), "{words:?} not halted");
    }
}

#[test]
fn overflow_wraps() {
    for (words, want) in [
        ([PSH, i32::MAX, PSH, 1, ADD], i32::MIN),
        ([PSH, i32::MIN, PSH, -1, DIV], i32::MIN),
        ([PSH, i32::MIN, PSH, -1, MOD], 0),
    ] {
        let (res, vm, _) = run(&[&words[..], &[HLT]].concat());
        assert_eq!(res, Ok(Status::Halted));
        assert_eq!(vm.engine().stack(), [want]);
    }
}

#[test]
fn wait_yields_and_resumes() {
    let (res, mut vm, mut rt) = run(&[PSH, 200, WAIT, PSH, -5, WAIT, PSH, 7, HLT]);
    assert_eq!(res, Ok(Status::Waiting(200)));
    assert_eq!(vm.run(&mut rt), Ok(Status::Waiting(0)));
    assert_eq!(vm.run(&mut rt), Ok(Status::Halted));
    assert_eq!(vm.engine().stack(), [7]);
}

#[test]
fn load_validates_and_clears() {
    let mut rt = Rt::default();
    let mut vm = Vm::new(&mut rt);
    assert_eq!(vm.load(&[0, 0, 0]), Err(BadProgram));
    assert_eq!(vm.run(&mut rt), Ok(Status::Halted));

    vm.load(prog(&[PSH, 0, PSH, -1, MSTORE32, PSH, 3, HLT])).unwrap();
    vm.run(&mut rt).unwrap();
    vm.load(prog(&[PSH, 0, MLOAD32, HLT])).unwrap();
    vm.run(&mut rt).unwrap();
    assert_eq!(vm.engine().stack(), [0]);
}

#[test]
fn call_memory_and_native() {
    #[rustfmt::skip]
    let (res, vm, rt) = run(&[
        PSH, 8, PSH, -2, MSTORE32,
        CALL, 8,
        HLT,
        PSH, 8, MLOAD32,
        INVOKE_NATIVE, RECORD,
        RET,
    ]);
    assert_eq!(res, Ok(Status::Halted));
    assert_eq!(vm.engine().pc(), 8);
    assert_eq!(rt.0, [(RECORD, -2)]);
}

#[test]
fn prog1_multiply_until_over_1000() {
    #[rustfmt::skip]
    let (res, vm, _) = run(&[
        PSH, 0, PSH, 10, MSTORE32,
        PSH, 0, MLOAD32, PSH, 1000, GT, JNZ, 24,
        PSH, 0, PSH, 0, MLOAD32, PSH, 5, MUL, MSTORE32,
        JMP, 5,
        PSH, 0, MLOAD32, HLT,
    ]);
    assert_eq!(res, Ok(Status::Halted));
    assert_eq!(vm.engine().pc(), 28);
    assert_eq!(vm.engine().stack(), [1250]);
}
