use vm_core::op::*;
use vm_core::{
    Config, Context, Engine, EngineError, Fault, Fault::*, Image, ImageError, LoadError, Loader, MAGIC, Memory,
    NATIVE_SPECIFIC_BASE, Runtime, Status, TARGET_ANY, VERSION, read_image,
};

fn image(target: u16, mem_len: u32, words: &[i32], data: &[u8]) -> Vec<u8> {
    let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut bytes = MAGIC.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(target.to_le_bytes());
    bytes.extend(mem_len.to_le_bytes());
    bytes.extend((code.len() as u32).to_le_bytes());
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(code);
    bytes.extend(data);
    bytes
}

fn prog(words: &[i32]) -> Image<'static> {
    Image::parse(image(TARGET_ANY, MEM_LEN as u32, words, &[]).leak()).unwrap()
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

const TARGET: u16 = 7;
const RECORD: i32 = NATIVE_SPECIFIC_BASE;
const FAIL: i32 = NATIVE_SPECIFIC_BASE + 1;

impl Runtime for Rt {
    const TARGET: u16 = TARGET;

    fn allocate(&mut self) -> Memory<'static> {
        Memory {
            stack: vec![0; STACK_LEN].leak(),
            call_stack: vec![0; CALL_DEPTH].leak(),
            mem: vec![0; MEM_LEN].leak(),
        }
    }

    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), Fault> {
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

fn run(words: &[i32]) -> (Result<Status, EngineError>, Context<'static>, Rt) {
    let mut rt = Rt::default();
    let mut ctx = Context::new(rt.allocate());
    Engine::load(&mut ctx, &rt, &prog(words)).unwrap();
    let res = engine(INSTR_SLICE).run(&mut ctx, &mut rt);
    (res, ctx, rt)
}

#[test]
fn faults_halt_instead_of_panicking() {
    let mem_end = MEM_LEN as i32;
    let cases: &[(&[i32], usize, Fault)] = &[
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

    for &(words, pc, fault) in cases {
        let (res, mut ctx, mut rt) = run(words);
        assert_eq!(res, Err(EngineError { pc, fault }), "{words:?}");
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

    Engine::load(&mut ctx, &rt, &prog(&[PSH, 1, PSH, 2, ADD, HLT])).unwrap();
    assert_eq!(engine(2).run(&mut ctx, &mut rt), Ok(Status::Yielded));
    assert_eq!((ctx.pc, stack(&ctx)), (4, &[1, 2][..]));
    assert_eq!(engine(2).run(&mut ctx, &mut rt), Ok(Status::Halted));
    assert_eq!(stack(&ctx), [3]);
}

#[test]
fn parse_rejects_bad_images() {
    let ok = image(TARGET_ANY, 4, &[HLT], &[1]);
    let with = |at: usize, byte: u8| {
        let mut bytes = ok.clone();
        bytes[at] = byte;
        bytes
    };
    let cases: [(Vec<u8>, ImageError); 6] = [
        (ok[..10].to_vec(), ImageError::BadImage),
        (with(0, b'X'), ImageError::BadImage),
        (with(4, 2), ImageError::BadVersion(2)),
        (with(12, 3), ImageError::BadImage),
        ([&ok[..], &[0]].concat(), ImageError::BadImage),
        (image(TARGET_ANY, 1, &[HLT], &[1, 2]), ImageError::BadImage),
    ];

    assert!(Image::parse(&ok).is_ok());
    assert_eq!(Image::len(ok.first_chunk().unwrap()), Ok(ok.len()));
    for (bytes, error) in cases {
        assert_eq!(Image::parse(&bytes).err(), Some(error), "{bytes:?}");
    }
}

struct Flash(Vec<u8>);

impl Loader for Flash {
    type Error = &'static str;

    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error> {
        let src = self
            .0
            .get(offset as usize..)
            .and_then(|s| s.get(..buf.len()))
            .ok_or("out of bounds")?;
        buf.copy_from_slice(src);
        Ok(())
    }
}

#[test]
fn read_image_reads_only_the_image() {
    let bytes = image(TARGET_ANY, 4, &[HLT], &[1]);
    // a partition is larger than its image, and erased flash reads as 0xFF
    let mut flash = Flash([&bytes[..], &[0xFF; 32]].concat());
    let mut buf = [0; 64];
    assert_eq!(read_image(&mut flash, &mut buf), Ok(&bytes[..]));

    let mut small = [0; 8];
    let need = bytes.len();
    assert_eq!(
        read_image(&mut flash, &mut small),
        Err(LoadError::Image(ImageError::TooLarge { need, have: 8 }))
    );
    assert_eq!(
        read_image(&mut Flash(vec![0xFF; 32]), &mut buf),
        Err(LoadError::Image(ImageError::BadImage))
    );
    assert_eq!(
        read_image(&mut Flash(vec![]), &mut buf),
        Err(LoadError::Loader("out of bounds"))
    );
}

#[test]
fn load_checks_target_and_memory_then_copies_data() {
    let mut rt = Rt::default();
    let mut ctx = Context::new(rt.allocate());
    let load = |ctx: &mut Context<'static>, rt: &Rt, bytes: Vec<u8>| {
        Engine::load(ctx, rt, &Image::parse(bytes.leak()).unwrap())
    };

    assert_eq!(
        load(&mut ctx, &rt, image(TARGET + 1, 4, &[HLT], &[])),
        Err(ImageError::WrongTarget(TARGET + 1))
    );
    assert_eq!(
        load(&mut ctx, &rt, image(TARGET, MEM_LEN as u32 + 1, &[HLT], &[])),
        Err(ImageError::MemTooSmall {
            need: MEM_LEN as u32 + 1,
            have: MEM_LEN
        })
    );
    assert_eq!(engine(INSTR_SLICE).run(&mut ctx, &mut rt), Ok(Status::Halted));

    load(&mut ctx, &rt, image(TARGET, 8, &[PSH, 4, PSH, -1, MSTORE32, HLT], &[])).unwrap();
    engine(INSTR_SLICE).run(&mut ctx, &mut rt).unwrap();
    load(
        &mut ctx,
        &rt,
        image(TARGET, 8, &[PSH, 0, MLOAD32, PSH, 4, MLOAD32, HLT], &[1, 2, 3, 4]),
    )
    .unwrap();
    engine(INSTR_SLICE).run(&mut ctx, &mut rt).unwrap();
    assert_eq!(stack(&ctx), [0x0403_0201, 0]);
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
