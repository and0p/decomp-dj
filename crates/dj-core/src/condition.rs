//! Conditions for run-until calls and search jobs (docs/mcp.md#conditions).
//!
//! A small expression language over memory and coverage:
//!
//! ```text
//! RAM:0x44 >= 2                 a byte of a memory region, as the core stores it
//! u16(RAM:0x10) > 1000          a value in the console's byte order: u8 s8 u16 s16 u32 s32 f32
//! ran(PRG:0x1F3A)               that ROM byte ran as an opcode since the call started
//! frame >= 300                  frames since the call started
//! tick >= 12                    game logic ticks since the call started (the project's [tick])
//! RAM:0x44 == 2 && !(RAM:0x45 & 0x80)
//! ```
//!
//! Operators, loosest first: `||`, `&&`, comparisons (`== != < <= > >=`), `|`, `&`, `+ -`,
//! and the prefix `!` and `-`. Numbers are decimal or `0x` hex; true is 1, false is 0.
//!
//! A typed read (`s32(RAM:0x1599A8)`) reads the value the console's CPU would see at that
//! address: in its byte order, through the core's way of storing the region
//! ([`Layout`]). `f32` is rounded down to a whole number, since values are integers.

use anyhow::{anyhow, bail, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(i64),
    /// A bare `REGION:ADDR` is one byte as the core stores it (`kind` None); a typed read
    /// is a value as the console sees it.
    Mem { region: String, addr: u64, kind: Option<Kind> },
    Ran { region: String, offset: u64 },
    Frame,
    Tick,
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
}

/// The type of a typed read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    U8,
    S8,
    U16,
    S16,
    U32,
    S32,
    F32,
}

impl Kind {
    const ALL: [(&'static str, Kind); 7] = [("u8", Kind::U8), ("s8", Kind::S8), ("u16", Kind::U16), ("s16", Kind::S16), ("u32", Kind::U32), ("s32", Kind::S32), ("f32", Kind::F32)];

    pub fn from_name(s: &str) -> Option<Kind> {
        Kind::ALL.iter().find(|(n, _)| *n == s).map(|(_, k)| *k)
    }
    pub fn name(self) -> &'static str {
        Kind::ALL.iter().find(|(_, k)| *k == self).unwrap().0
    }
    pub fn size(self) -> u64 {
        match self {
            Kind::U8 | Kind::S8 => 1,
            Kind::U16 | Kind::S16 => 2,
            Kind::U32 | Kind::S32 | Kind::F32 => 4,
        }
    }
    /// The value of `size()` bytes, most significant first.
    fn value(self, be: &[u8]) -> f64 {
        let u = be.iter().fold(0u64, |v, b| v << 8 | *b as u64);
        match self {
            Kind::U8 | Kind::U16 | Kind::U32 => u as f64,
            Kind::S8 => u as u8 as i8 as f64,
            Kind::S16 => u as u16 as i16 as f64,
            Kind::S32 => u as u32 as i32 as f64,
            Kind::F32 => f32::from_bits(u as u32) as f64,
        }
    }
}

/// How a core stores a memory region, for typed reads: the console's byte order, and
/// whether the core keeps the region in words of the host's byte order (the N64's RDRAM in
/// 32-bit words, the Genesis's 68000 RAM in 16-bit ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub big_endian: bool,
    /// Bytes per host-order word; 1 when the bytes are in the console's order.
    pub word: u64,
}

impl Layout {
    pub const BYTES_LE: Layout = Layout { big_endian: false, word: 1 };

    /// Where the console's byte `addr` is in the core's copy of the region.
    pub fn stored(&self, addr: u64) -> u64 {
        if self.word > 1 && cfg!(target_endian = "little") {
            addr ^ (self.word - 1)
        } else {
            addr
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitOr,
    BitAnd,
    Add,
    Sub,
}

/// What evaluating needs from the emulator.
pub trait Env {
    fn byte(&mut self, region: &str, addr: u64) -> Result<u8>;
    fn ran(&mut self, region: &str, offset: u64) -> bool;
    fn frame(&self) -> u64;
    /// Logic ticks since the call started; None when the project counts none.
    fn tick(&self) -> Option<u64> {
        None
    }
    /// How the core stores `region`, for typed reads.
    fn layout(&self, _region: &str) -> Layout {
        Layout::BYTES_LE
    }
}

/// A typed read at the console's address `addr`, as a float (exact for every kind).
pub fn read_typed(env: &mut dyn Env, region: &str, addr: u64, kind: Kind) -> Result<f64> {
    let l = env.layout(region);
    let n = kind.size();
    let mut be = Vec::with_capacity(n as usize);
    for i in 0..n {
        // Most significant byte first.
        let a = if l.big_endian { addr + i } else { addr + n - 1 - i };
        be.push(env.byte(region, l.stored(a))?);
    }
    Ok(kind.value(&be))
}

impl Expr {
    pub fn parse(s: &str) -> Result<Expr> {
        let toks = lex(s)?;
        let mut p = Parser { t: toks, i: 0 };
        let e = p.or()?;
        if p.i < p.t.len() {
            bail!("unexpected `{}` in the condition", p.t[p.i]);
        }
        Ok(e)
    }

    pub fn eval(&self, env: &mut dyn Env) -> Result<i64> {
        Ok(match self {
            Expr::Num(n) => *n,
            Expr::Mem { region, addr, kind: None } => env.byte(region, *addr)? as i64,
            Expr::Mem { region, addr, kind: Some(k) } => {
                let v = read_typed(env, region, *addr, *k)?;
                // NaN becomes 0; infinities saturate.
                v.floor() as i64
            }
            Expr::Ran { region, offset } => env.ran(region, *offset) as i64,
            Expr::Frame => env.frame() as i64,
            Expr::Tick => env.tick().ok_or_else(|| anyhow!("`tick` needs the project to count logic ticks: a [tick] section in config.toml (docs/config.md)"))? as i64,
            Expr::Not(e) => (e.eval(env)? == 0) as i64,
            Expr::Neg(e) => -e.eval(env)?,
            Expr::Bin(op, a, b) => {
                let x = a.eval(env)?;
                if *op == Op::Or && x != 0 {
                    return Ok(1);
                }
                if *op == Op::And && x == 0 {
                    return Ok(0);
                }
                let y = b.eval(env)?;
                match op {
                    Op::Or | Op::And => (y != 0) as i64,
                    Op::Eq => (x == y) as i64,
                    Op::Ne => (x != y) as i64,
                    Op::Lt => (x < y) as i64,
                    Op::Le => (x <= y) as i64,
                    Op::Gt => (x > y) as i64,
                    Op::Ge => (x >= y) as i64,
                    Op::BitOr => x | y,
                    Op::BitAnd => x & y,
                    Op::Add => x + y,
                    Op::Sub => x - y,
                }
            }
        })
    }

    /// Every memory reference in the expression, to report the values seen.
    pub fn memory_refs(&self, out: &mut Vec<Expr>) {
        match self {
            Expr::Mem { .. } => {
                if !out.contains(self) {
                    out.push(self.clone())
                }
            }
            Expr::Not(e) | Expr::Neg(e) => e.memory_refs(out),
            Expr::Bin(_, a, b) => {
                a.memory_refs(out);
                b.memory_refs(out);
            }
            _ => {}
        }
    }

    /// Every `ran(...)` target.
    pub fn ran_refs(&self, out: &mut Vec<(String, u64)>) {
        match self {
            Expr::Ran { region, offset } => out.push((region.clone(), *offset)),
            Expr::Not(e) | Expr::Neg(e) => e.ran_refs(out),
            Expr::Bin(_, a, b) => {
                a.ran_refs(out);
                b.ran_refs(out);
            }
            _ => {}
        }
    }

    /// The value as a float: a typed read keeps its fraction (`f32`), anything else is
    /// `eval`'s whole number. For reporting values, not for conditions.
    pub fn eval_f64(&self, env: &mut dyn Env) -> Result<f64> {
        match self {
            Expr::Mem { region, addr, kind: Some(k) } => read_typed(env, region, *addr, *k),
            _ => Ok(self.eval(env)? as f64),
        }
    }

    /// Whether the expression uses `tick`.
    pub fn uses_tick(&self) -> bool {
        match self {
            Expr::Tick => true,
            Expr::Not(e) | Expr::Neg(e) => e.uses_tick(),
            Expr::Bin(_, a, b) => a.uses_tick() || b.uses_tick(),
            _ => false,
        }
    }

    /// Whether the expression uses `ran(...)`.
    pub fn uses_ran(&self) -> bool {
        let mut v = vec![];
        self.ran_refs(&mut v);
        !v.is_empty()
    }

    pub fn text(&self) -> String {
        match self {
            Expr::Num(n) => n.to_string(),
            Expr::Mem { region, addr, kind: None } => format!("{region}:{addr:#x}"),
            Expr::Mem { region, addr, kind: Some(k) } => format!("{}({region}:{addr:#x})", k.name()),
            Expr::Ran { region, offset } => format!("ran({region}:{offset:#x})"),
            Expr::Frame => "frame".into(),
            Expr::Tick => "tick".into(),
            Expr::Not(e) => format!("!{}", e.text()),
            Expr::Neg(e) => format!("-{}", e.text()),
            Expr::Bin(op, a, b) => {
                let o = match op {
                    Op::Or => "||",
                    Op::And => "&&",
                    Op::Eq => "==",
                    Op::Ne => "!=",
                    Op::Lt => "<",
                    Op::Le => "<=",
                    Op::Gt => ">",
                    Op::Ge => ">=",
                    Op::BitOr => "|",
                    Op::BitAnd => "&",
                    Op::Add => "+",
                    Op::Sub => "-",
                };
                format!("({} {o} {})", a.text(), b.text())
            }
        }
    }

    /// For a comparison against a constant, how far the left side is from making it true
    /// (0 when true): lets a search rank attempts. None when there is no such measure.
    pub fn distance(&self, env: &mut dyn Env) -> Option<i64> {
        match self {
            Expr::Bin(op, a, b) => {
                let (x, y) = (a.eval(env).ok()?, b.eval(env).ok()?);
                Some(match op {
                    Op::Ge => (y - x).max(0),
                    Op::Gt => (y + 1 - x).max(0),
                    Op::Le => (x - y).max(0),
                    Op::Lt => (x + 1 - y).max(0),
                    Op::Eq => (x - y).abs(),
                    Op::And => a.distance(env).unwrap_or(0) + b.distance(env).unwrap_or(0),
                    Op::Or => a.distance(env).unwrap_or(i64::MAX).min(b.distance(env).unwrap_or(i64::MAX)),
                    _ => return None,
                })
            }
            _ => None,
        }
    }
}

fn lex(s: &str) -> Result<Vec<String>> {
    let mut out = vec![];
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        if ["||", "&&", "==", "!=", "<=", ">="].contains(&two.as_str()) {
            out.push(two);
            i += 2;
            continue;
        }
        if "()<>!+-|&,".contains(ch) {
            out.push(ch.to_string());
            i += 1;
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' || ch == '$' {
            let st = i;
            // A word, with REGION:0xADDR kept together.
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$' || c[i] == ':' || c[i] == '.') {
                i += 1;
            }
            out.push(c[st..i].iter().collect());
            continue;
        }
        bail!("unexpected `{ch}` in the condition");
    }
    Ok(out)
}

struct Parser {
    t: Vec<String>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&str> {
        self.t.get(self.i).map(|s| s.as_str())
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == Some(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            bail!("expected `{s}` in the condition")
        }
    }
    fn bin(&mut self, ops: &[(&str, Op)], next: fn(&mut Parser) -> Result<Expr>) -> Result<Expr> {
        let mut e = next(self)?;
        'outer: loop {
            for (t, op) in ops {
                if self.eat(t) {
                    let r = next(self)?;
                    e = Expr::Bin(*op, Box::new(e), Box::new(r));
                    continue 'outer;
                }
            }
            return Ok(e);
        }
    }
    fn or(&mut self) -> Result<Expr> {
        self.bin(&[("||", Op::Or)], Parser::and)
    }
    fn and(&mut self) -> Result<Expr> {
        self.bin(&[("&&", Op::And)], Parser::cmp)
    }
    fn cmp(&mut self) -> Result<Expr> {
        self.bin(&[("==", Op::Eq), ("!=", Op::Ne), ("<=", Op::Le), (">=", Op::Ge), ("<", Op::Lt), (">", Op::Gt)], Parser::bits)
    }
    fn bits(&mut self) -> Result<Expr> {
        self.bin(&[("|", Op::BitOr), ("&", Op::BitAnd)], Parser::sum)
    }
    fn sum(&mut self) -> Result<Expr> {
        self.bin(&[("+", Op::Add), ("-", Op::Sub)], Parser::unary)
    }
    fn unary(&mut self) -> Result<Expr> {
        if self.eat("!") {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.atom()
    }
    fn atom(&mut self) -> Result<Expr> {
        let t = self.peek().ok_or_else(|| anyhow!("the condition ends too soon"))?.to_string();
        self.i += 1;
        if t == "(" {
            let e = self.or()?;
            self.expect(")")?;
            return Ok(e);
        }
        let lower = t.to_ascii_lowercase();
        if lower == "frame" {
            return Ok(Expr::Frame);
        }
        if lower == "tick" {
            return Ok(Expr::Tick);
        }
        let kind = Kind::from_name(&lower);
        if lower == "ran" || kind.is_some() {
            self.expect("(")?;
            let inner = self.peek().ok_or_else(|| anyhow!("{t}( needs an address"))?.to_string();
            self.i += 1;
            self.expect(")")?;
            let (region, addr) = region_addr(&inner)?;
            return Ok(match kind {
                None => Expr::Ran { region, offset: addr },
                Some(k) => Expr::Mem { region, addr, kind: Some(k) },
            });
        }
        if t.contains(':') {
            let (region, addr) = region_addr(&t)?;
            return Ok(Expr::Mem { region, addr, kind: None });
        }
        Ok(Expr::Num(num(&t)?))
    }
}

fn num(s: &str) -> Result<i64> {
    let r = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).or_else(|| s.strip_prefix('$')) {
        Some(h) => i64::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.map_err(|_| anyhow!("`{s}` is not a number, a memory reference (RAM:0x44, s32(RAM:0x10)) or ran(...)"))
}

fn region_addr(s: &str) -> Result<(String, u64)> {
    let (r, a) = s.split_once(':').ok_or_else(|| anyhow!("expected REGION:0xADDR, got {s}"))?;
    let a = a.trim();
    let h = a.strip_prefix("0x").or_else(|| a.strip_prefix("0X")).or_else(|| a.strip_prefix('$')).unwrap_or(a);
    Ok((r.trim().to_ascii_uppercase(), u64::from_str_radix(h, 16).map_err(|_| anyhow!("not a hex address: {a}"))?))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct E(Vec<u8>, u64);
    struct Words(Vec<u8>, Layout);
    impl Env for Words {
        fn byte(&mut self, _r: &str, a: u64) -> Result<u8> {
            Ok(self.0[a as usize])
        }
        fn ran(&mut self, _r: &str, _o: u64) -> bool {
            false
        }
        fn frame(&self) -> u64 {
            0
        }
        fn layout(&self, _r: &str) -> Layout {
            self.1
        }
    }
    impl Env for E {
        fn byte(&mut self, _r: &str, a: u64) -> Result<u8> {
            Ok(self.0[a as usize])
        }
        fn ran(&mut self, _r: &str, o: u64) -> bool {
            o == 7
        }
        fn frame(&self) -> u64 {
            self.1
        }
    }

    #[test]
    fn evaluates() {
        let mut e = E(vec![0, 2, 0x34, 0x12, 0x80], 10);
        let t = |s: &str, e: &mut E| Expr::parse(s).unwrap().eval(e).unwrap();
        assert_eq!(t("RAM:0x1 >= 2", &mut e), 1);
        assert_eq!(t("RAM:1 == 3 || RAM:1 == 2", &mut e), 1);
        assert_eq!(t("u16(RAM:0x2) == 0x1234", &mut e), 1);
        assert_eq!(t("!(RAM:0x4 & 0x80)", &mut e), 0);
        assert_eq!(t("ran(PRG:0x7) && frame > 5", &mut e), 1);
        assert_eq!(t("RAM:1 + 1 - 3", &mut e), 0);
        assert!(Expr::parse("RAM:0x1 >=").is_err());
        assert_eq!(Expr::parse("RAM:0x1 >= 5").unwrap().distance(&mut e), Some(3));
        // Little-endian bytes: typed reads as before.
        assert_eq!(t("s16(RAM:0x3) == 0x8012", &mut e), 0);
        assert_eq!(t("u16(RAM:0x3) == 0x8012", &mut e), 1);
        assert_eq!(t("s8(RAM:0x4) == -128 && u8(RAM:4) == 128", &mut e), 1);
        assert_eq!(Expr::parse("s32(RAM:0x10) > 3").unwrap().text(), "(s32(RAM:0x10) > 3)");
        assert!(Expr::parse("u64(RAM:0)").is_err());
        // No ticks counted: an error that says how to get them.
        assert!(Expr::parse("tick >= 2").unwrap().eval(&mut e).unwrap_err().to_string().contains("[tick]"));
    }

    /// The N64's RDRAM as Mupen64Plus keeps it: 32-bit words in the host's byte order.
    #[test]
    fn big_endian_words() {
        let words: [u32; 3] = [0x8015_9990, 0xFFFF_FFFE, 1.5f32.to_bits()];
        let mut bytes = vec![];
        for w in words {
            bytes.extend(if cfg!(target_endian = "little") { w.to_le_bytes() } else { w.to_be_bytes() });
        }
        let mut e = Words(bytes, Layout { big_endian: true, word: 4 });
        let v = |s: &str, e: &mut Words| Expr::parse(s).unwrap().eval(e).unwrap();
        assert_eq!(v("u32(RAM:0)", &mut e), 0x8015_9990);
        assert_eq!(v("u8(RAM:0)", &mut e), 0x80);
        assert_eq!(v("u8(RAM:3)", &mut e), 0x90);
        assert_eq!(v("u16(RAM:0)", &mut e), 0x8015);
        assert_eq!(v("u16(RAM:2)", &mut e), 0x9990);
        assert_eq!(v("s32(RAM:4)", &mut e), -2);
        assert_eq!(v("s16(RAM:6)", &mut e), -2);
        assert_eq!(v("f32(RAM:8)", &mut e), 1);
        assert_eq!(Expr::parse("f32(RAM:8)").unwrap().eval_f64(&mut e).unwrap(), 1.5);
        // A bare byte is as stored, not as the console sees it.
        let stored = if cfg!(target_endian = "little") { 0x90 } else { 0x80 };
        assert_eq!(v("RAM:0", &mut e), stored);
        // 16-bit words (the Genesis).
        let mut g = Words(vec![0x34, 0x12, 0x78, 0x56], Layout { big_endian: true, word: 2 });
        if cfg!(target_endian = "little") {
            assert_eq!(v("u16(RAM:0)", &mut g), 0x1234);
            assert_eq!(v("u32(RAM:0)", &mut g), 0x1234_5678);
        }
    }
}
