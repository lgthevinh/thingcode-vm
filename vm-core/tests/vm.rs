use vm_core::op::*;
use vm_core::{Config, Context, Engine, Error, ErrorKind, ErrorKind::*, Memory, NATIVE_SPECIFIC_BASE, Runtime, Status};

fn prog(words: &[i32]) -> &'static [u8] {
    words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>().leak()
}

const STACK_LEN: usize = 4;
const CALL_DEPTH: usize = 4;
const MEM_LEN: usize = 64;
const INSTR_SLICE: u32 = 1000;

fn engine(instr_slice: u32) -> Engine {
    Engine::new(Config { instr_slice })
}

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

    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), ErrorKind> {
        match id {
            RECORD => {
                let arg = Engine::pop(ctx)?;
                self.0.push((id, arg));
                Ok(())
            }
            FAIL => Err(NativeFailed),
            _ => Err(BadNative(id)),
        }
    }
}

fn stack<'c>(ctx: &'c Context) -> &'c [i32] {
    &ctx.memory.stack[..ctx.sp]
}

fn run(words: &[i32]) -> (Result<Status, Error>, Context<'static>, Rt) {
    let mut rt = Rt::default();
    let mut ctx = Context::new(rt.allocate());
    Engine::load(&mut ctx, prog(words)).unwrap();
    let res = engine(INSTR_SLICE).run(&mut ctx, &mut rt);
    (res, ctx, rt)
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
        let (res, mut ctx, mut rt) = run(words);
        assert_eq!(res, Err(Error { pc, kind }), "{words:?}");
        assert_eq!(
            engine(INSTR_SLICE).run(&mut ctx, &mut rt),
            Ok(Status::Halted),
            "{words:?} not halted"
        );
    }
}

#[test]
fn overflow_wraps() {
    for (words, want) in [
        ([PSH, i32::MAX, PSH, 1, ADD], i32::MIN),
        ([PSH, i32::MIN, PSH, -1, DIV], i32::MIN),
        ([PSH, i32::MIN, PSH, -1, MOD], 0),
    ] {
        let (res, ctx, _) = run(&[&words[..], &[HLT]].concat());
        assert_eq!(res, Ok(Status::Halted));
        assert_eq!(stack(&ctx), [want]);
    }
}

#[test]
fn wait_yields_and_resumes() {
    let (res, mut ctx, mut rt) = run(&[PSH, 200, WAIT, PSH, -5, WAIT, PSH, 7, HLT]);
    assert_eq!(res, Ok(Status::Waiting(200)));
    assert_eq!(engine(INSTR_SLICE).run(&mut ctx, &mut rt), Ok(Status::Waiting(0)));
    assert_eq!(engine(INSTR_SLICE).run(&mut ctx, &mut rt), Ok(Status::Halted));
    assert_eq!(stack(&ctx), [7]);
}

#[test]
fn instr_slice_yields_and_resumes() {
    let (res, mut ctx, mut rt) = run(&[JMP, 0]);
    assert_eq!(res, Ok(Status::Yielded));

    Engine::load(&mut ctx, prog(&[PSH, 1, PSH, 2, ADD, HLT])).unwrap();
    assert_eq!(engine(2).run(&mut ctx, &mut rt), Ok(Status::Yielded));
    assert_eq!((ctx.pc, stack(&ctx)), (4, &[1, 2][..]));
    assert_eq!(engine(2).run(&mut ctx, &mut rt), Ok(Status::Halted));
    assert_eq!(stack(&ctx), [3]);
}

#[test]
fn load_validates_and_clears() {
    let mut rt = Rt::default();
    let mut ctx = Context::new(rt.allocate());
    assert_eq!(Engine::load(&mut ctx, &[0, 0, 0]), Err(BadProgram));
    assert_eq!(engine(INSTR_SLICE).run(&mut ctx, &mut rt), Ok(Status::Halted));

    Engine::load(&mut ctx, prog(&[PSH, 0, PSH, -1, MSTORE32, PSH, 3, HLT])).unwrap();
    engine(INSTR_SLICE).run(&mut ctx, &mut rt).unwrap();
    Engine::load(&mut ctx, prog(&[PSH, 0, MLOAD32, HLT])).unwrap();
    engine(INSTR_SLICE).run(&mut ctx, &mut rt).unwrap();
    assert_eq!(stack(&ctx), [0]);
}

#[test]
fn call_memory_and_native() {
    #[rustfmt::skip]
    let (res, ctx, rt) = run(&[
        PSH, 8, PSH, -2, MSTORE32,
        CALL, 8,
        HLT,
        PSH, 8, MLOAD32,
        INVOKE_NATIVE, RECORD,
        RET,
    ]);
    assert_eq!(res, Ok(Status::Halted));
    assert_eq!(ctx.pc, 8);
    assert_eq!(rt.0, [(RECORD, -2)]);
}

#[test]
fn prog1_multiply_until_over_1000() {
    #[rustfmt::skip]
    let (res, ctx, _) = run(&[
        PSH, 0, PSH, 10, MSTORE32,
        PSH, 0, MLOAD32, PSH, 1000, GT, JNZ, 24,
        PSH, 0, PSH, 0, MLOAD32, PSH, 5, MUL, MSTORE32,
        JMP, 5,
        PSH, 0, MLOAD32, HLT,
    ]);
    assert_eq!(res, Ok(Status::Halted));
    assert_eq!(ctx.pc, 28);
    assert_eq!(stack(&ctx), [1250]);
}
