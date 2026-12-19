//! Queries over the local database and the symbol maps, shared by the `dj` query commands
//! and the MCP server (docs/mcp.md). Every result is plain data that serializes to JSON.

use anyhow::{anyhow, bail, Context, Result};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::analysis::{self, AnalyzedFunction, FixedPrg, Function};
use crate::cache;
use crate::project::{Project, Status};
use crate::coverage::{self, Report};

/// How to add a symbol map, for what `function`, `frontier` and `gaps` say without one: dj rolls coverage
/// up into functions from the maps a project brings, and doesn't find functions itself.
pub const ADD_SYMBOLS: &str = "Add a [[symbols]] entry to config.toml (file = \"symbols/game.dbg\", format = \"ca65-dbg\"), or start a project with dj init --symbols FILE. Formats: ca65-dbg (cc65's .dbg), mesen-mlb (a Mesen label file), splat (symbol_addrs.txt), ld-map (a GNU ld map), elf, and csv (name,region,offset,size[,cpu_addr]). See docs/coverage.md#symbol-maps.";

/// A project opened for queries: the files, the database (read-only) and the symbol maps.
pub struct ProjectQueries {
    pub col: Project,
    pub conn: Connection,
    pub setup: String,
    pub rom: Option<Vec<u8>>,
    /// Every function in every symbol map, for names and containing-function lookups.
    pub funcs: Vec<Function>,
    /// PRG bytes (the ROM without its header), when the ROM is known.
    pub prg: Option<Vec<u8>>,
    /// Why there is no ROM, when one is set but can't be read.
    rom_problem: Option<String>,
    /// Where PRG sits in CPU space, when the ROM alone says so.
    fixed_prg: Option<FixedPrg>,
    /// The code region's instruction set, from the connector (6502 when nothing is recorded).
    cpu: Option<String>,
    report: Option<Report>,
}

impl ProjectQueries {
    /// Each segment's status (`Project::standing`), from the files and this database.
    pub fn standings(&self) -> Result<std::collections::BTreeMap<String, crate::project::Standing>> {
        let local = cache::local_passes(&self.conn, &self.col, &self.setup)?;
        Ok(self.col.segments.keys().map(|id| (id.clone(), self.col.standing(id, Some(local.get(id).copied().unwrap_or(crate::project::LocalPass::Missing))))).collect())
    }

    pub fn open(dir: &Path, rom: Option<&Path>) -> Result<ProjectQueries> {
        let col = Project::open(dir)?;
        let conn = cache::Cache::open_existing(&col)?;
        let setup: String = conn
            .query_row("SELECT setup FROM contents ORDER BY played_at DESC LIMIT 1", [], |r| r.get(0))
            .context("the local database is empty; run `dj verify` first")?;
        let rom_path = match rom {
            Some(r) => Some(r.to_path_buf()),
            None => col.settings()?.rom,
        };
        let (rom, rom_problem) = match rom_path {
            None => (None, None),
            Some(p) => match std::fs::read(&p) {
                Ok(bytes) => (Some(bytes), None),
                Err(e) => (None, Some(format!("the ROM at {} can't be read: {e}", p.display()))),
            },
        };
        let ann = crate::annotations::Annotations::load(&col.root)?;
        let facts = cache::setup_regions(&conn, &setup);
        let mut funcs: Vec<Function> = analysis::project_functions_with(&col, rom.as_deref(), &ann, &facts)?.into_iter().map(|(f, _)| f).collect();
        funcs.sort_by_key(|f| (f.region.clone(), f.offset));
        // The code region's bytes: where the connector says it lies in the ROM file, else
        // the first symbol map's header, else the format's default.
        let placed = facts.iter().find(|f| f.name == analysis::code_region(&facts)).and_then(|f| f.file_offset);
        let prg = rom.as_ref().map(|rom| {
            let header = match (placed, col.config.symbols.first()) {
                (Some(p), _) => p,
                (_, Some(s)) if s.rom_header.is_some() => s.rom_header.unwrap(),
                (None, Some(s)) => analysis::default_rom_header(&s.format, Some(rom)),
                (None, None) => analysis::default_rom_header("", Some(rom)),
            } as usize;
            rom[header.min(rom.len())..].to_vec()
        });
        let fixed_prg = rom.as_deref().and_then(FixedPrg::of_rom);
        let code = analysis::code_region(&facts);
        let cpu = facts.iter().find(|f| f.name == code).map_or(Some("6502".to_string()), |f| f.cpu.clone());
        Ok(ProjectQueries { col, conn, setup, rom, funcs, prg, rom_problem, fixed_prg, cpu, report: None })
    }

    /// The coverage report, worked out once per opened project.
    pub fn report(&mut self) -> Result<&Report> {
        self.col.need_coverage()?;
        if self.report.is_none() {
            self.report = Some(coverage::build_report(&self.col, &self.conn, self.rom.as_deref(), Some(&self.setup))?);
        }
        Ok(self.report.as_ref().unwrap())
    }

    fn analyzed(&mut self) -> Result<&[AnalyzedFunction]> {
        let rep = self.report()?;
        if !rep.symbols {
            bail!("this needs a symbol map. {ADD_SYMBOLS}");
        }
        Ok(&self.report.as_ref().unwrap().detail.analyzed)
    }

    /// Whether the symbol maps describe any code in PRG.
    pub fn has_symbols(&mut self) -> Result<bool> {
        Ok(self.report()?.symbols)
    }

    /// The PRG bytes, or why they aren't available.
    fn need_prg(&self) -> Result<Vec<u8>> {
        self.prg.clone().ok_or_else(|| match &self.rom_problem {
            Some(p) => anyhow!("{p}"),
            None => anyhow!("this needs the ROM (pass --rom once, or set it in .local/local.toml)"),
        })
    }

    /// The PRG bytes and the flags of what ran, for listing uncovered bytes without a symbol
    /// map. The connector's operand flags say which bytes an instruction that ran occupies;
    /// a core that sets none leaves it to the lengths the code region's decoder reads, so
    /// then only instruction sets with a decoder can do without symbols.
    fn need_flags(&mut self) -> Result<(Vec<u8>, Vec<u8>)> {
        let prg = self.need_prg()?;
        let flags = self.report()?.detail.prg.clone();
        if !analysis::has_operand_flags(&flags) && !self.cpu.as_deref().is_some_and(|c| self.col.decoders.get(c).is_some()) {
            bail!("this needs a symbol map. {ADD_SYMBOLS}");
        }
        Ok((prg, flags))
    }

    fn cpu_text(&self, offset: u64) -> Option<String> {
        self.fixed_prg.and_then(|m| m.cpu_of(offset)).map(|c| cpu_text(c))
    }

    /// Resolves an address: `PRG:0x1F3A` (a region offset), `0x1F3A` (a PRG offset),
    /// `$C123` or `cpu:0xC123` (a CPU address, through the symbol maps), or a symbol
    /// name, optionally `name+0x10`.
    pub fn resolve(&self, what: &str) -> Result<Addr> {
        let what = what.trim();
        let cpu = what.strip_prefix('$').or_else(|| what.strip_prefix("cpu:")).or_else(|| what.strip_prefix("CPU:"));
        if let Some(c) = cpu {
            let c = parse_num_hex(c)?;
            let hits: Vec<&Function> = self.funcs.iter().filter(|f| f.cpu_addr.is_some_and(|b| c >= b && c < b + f.size.max(1))).collect();
            let Some(f) = hits.first() else {
                return match self.fixed_prg.and_then(|m| m.offset_of(c)) {
                    Some(off) => Ok(self.addr("PRG", off)),
                    None => Err(anyhow!("CPU address ${c:04X} is not inside any function in the symbol maps; give a ROM offset (PRG:0x1234) instead")),
                };
            };
            let offset = f.offset + (c - f.cpu_addr.unwrap());
            let mut a = self.addr(&f.region, offset);
            if hits.len() > 1 {
                a.note = Some(format!("${c:04X} is in {} banks; using {}. Pass a ROM offset to pick another.", hits.len(), a.symbol.clone().unwrap_or_default()));
            }
            return Ok(a);
        }
        if let Ok((region, offset)) = crate::player::parse_region_offset(what) {
            return Ok(self.addr(&region, offset));
        }
        if what.starts_with("0x") || what.starts_with("0X") {
            return Ok(self.addr("PRG", parse_num_hex(what)?));
        }
        let (name, plus) = match what.split_once('+') {
            Some((n, p)) => (n.trim(), parse_num(p.trim())?),
            None => (what, 0),
        };
        let f = self.funcs.iter().find(|f| f.name == name).ok_or_else(|| {
            let close: Vec<&str> = self.funcs.iter().filter(|f| f.name.to_lowercase().contains(&name.to_lowercase())).map(|f| f.name.as_str()).take(5).collect();
            if close.is_empty() {
                anyhow!("{what} is not an address (PRG:0x1234, 0x1234, $C123) or a symbol in the project's symbol maps")
            } else {
                anyhow!("no symbol {name}; similar: {}", close.join(", "))
            }
        })?;
        Ok(self.addr(&f.region.clone(), f.offset + plus))
    }

    /// Describes `region:offset` with its CPU address and containing symbol, when known.
    pub fn addr(&self, region: &str, offset: u64) -> Addr {
        let f = self.function_at(region, offset);
        Addr {
            region: region.to_string(),
            offset,
            text: format!("{region}:{offset:#x}"),
            cpu: f.and_then(|f| f.cpu_addr.map(|c| cpu_text(c + (offset - f.offset)))).or_else(|| if region == "PRG" { self.cpu_text(offset) } else { None }),
            symbol: f.map(|f| if offset == f.offset { f.name.clone() } else { format!("{}+{:#x}", f.name, offset - f.offset) }),
            note: None,
        }
    }

    pub fn function_at(&self, region: &str, offset: u64) -> Option<&Function> {
        self.funcs.iter().filter(|f| f.region == region && offset >= f.offset && offset < f.offset + f.size.max(1)).min_by_key(|f| f.size)
    }

    fn short(&self, id: &str) -> String {
        id[..8.min(id.len())].to_string()
    }

    fn title(&self, id: &str) -> String {
        self.col.segments.get(id).map(|r| r.title().to_string()).unwrap_or_default()
    }

    fn nearest_snapshot(&self, keys: &std::collections::BTreeMap<String, (Option<String>, Status)>, id: &str, frame: u64) -> Result<Option<u64>> {
        let Some(k) = keys.get(id).and_then(|(k, _)| k.clone()) else { return Ok(None) };
        let n: Option<i64> = self.conn.query_row("SELECT max(frame) FROM frames WHERE content = ?1 AND frame <= ?2", rusqlite::params![k, frame as i64], |r| r.get(0))?;
        Ok(n.map(|n| n as u64))
    }

    /// Segments that run `region` `start..=end`, best first.
    pub fn hits(&self, region: &str, start: u64, end: u64, limit: usize, cursor: usize) -> Result<Page<SegmentHit>> {
        self.col.need_coverage()?;
        let hits = coverage::first_hits_in(&self.col, &self.conn, &self.setup, region, start, end)?;
        let keys = cache::current_keys(&self.conn, &self.col, &self.setup)?;
        let total = hits.len();
        let mut items = vec![];
        for h in hits.into_iter().skip(cursor).take(limit) {
            items.push(SegmentHit {
                segment: h.id.clone(),
                short: self.short(&h.id),
                title: self.title(&h.id),
                frame: h.frame,
                at: self.addr(region, h.offset).text,
                depth: h.depth,
                status: h.status.label().to_string(),
                counts: h.status != Status::Dirty && !self.col.is_draft(&h.id),
                nearest_snapshot: self.nearest_snapshot(&keys, &h.id, h.frame)?,
            });
        }
        Ok(Page::new(items, total, cursor))
    }

    /// `xref`: which segments first run this address, and at which frame.
    pub fn xref(&self, what: &str, limit: usize, cursor: usize) -> Result<Xref> {
        let address = self.resolve(what)?;
        let hits = self.hits(&address.region, address.offset, address.offset, limit, cursor)?;
        Ok(Xref { address, hits })
    }

    /// The headline numbers of the coverage report.
    /// Each counted segment's share of the coverage, in tree order.
    pub fn segment_shares(&mut self) -> Result<Vec<SegmentShare>> {
        self.report()?;
        let rep = self.report.as_ref().unwrap();
        Ok(rep.segments.iter().map(|r| SegmentShare { segment: r.id.clone(), short: self.short(&r.id), title: r.title.clone(), depth: r.depth, poked: r.poked, ticks: r.ticks, own: r.own, new_vs_ancestors: r.new_vs_ancestors, unique: r.unique }).collect())
    }

    /// The fewest segments that together run everything the counted ones do, as
    /// "short-id title". It can be long, so `summary` leaves it out.
    pub fn smallest_set(&mut self) -> Result<Vec<String>> {
        self.report()?;
        let rep = self.report.as_ref().unwrap();
        Ok(rep.smallest_set.iter().map(|id| format!("{} {}", self.short(id), self.title(id))).collect())
    }

    /// Writes one row per uncovered block of every function that isn't fully covered.
    pub fn write_gaps_csv(&mut self, path: &Path) -> Result<usize> {
        if !self.has_symbols()? {
            bail!("a CSV of uncovered blocks needs a symbol map. {ADD_SYMBOLS}");
        }
        let rep = self.report.as_ref().unwrap();
        coverage::write_gaps_csv(rep, path)?;
        Ok(rep.functions.iter().filter(|f| f.blocks_covered < f.blocks).map(|f| f.uncovered_blocks.len()).sum())
    }

    pub fn summary(&mut self) -> Result<Summary> {
        self.report()?;
        let rep = self.report.as_ref().unwrap();
        let t = &rep.totals;
        let pct = |a: usize, b: usize| if b == 0 { 0.0 } else { (a as f64 * 1000.0 / b as f64).round() / 10.0 };
        Ok(Summary {
            setup: rep.setup.clone(),
            symbols: rep.symbols,
            instructions: Ratio { covered: t.instructions_covered, total: t.instructions, percent: pct(t.instructions_covered, t.instructions) },
            blocks: Ratio { covered: t.blocks_covered, total: t.blocks, percent: pct(t.blocks_covered, t.blocks) },
            functions: Ratio { covered: t.functions_entered, total: t.functions, percent: pct(t.functions_entered, t.functions) },
            by_play_alone: Ratio { covered: t.played_only_instructions_covered, total: t.instructions, percent: pct(t.played_only_instructions_covered, t.instructions) },
            unreachable_instructions: t.unreachable_instructions,
            data_bytes: t.data_bytes,
            annotated_functions: t.annotated_functions,
            annotation_warnings: rep.annotation_warnings.iter().map(|w| w.text(&self.col)).collect(),
            executed_outside_symbols: t.executed_outside_symbols,
            segments: rep.segments.len(),
            segments_left_out: LeftOut { dirty: t.dirty_segments, unplayed: t.unplayed_segments, unsaved: t.unsaved_segments },
            unsaved_would_add: t.unsaved_new,
            if_cleaned: t.if_cleaned,
            executed_bytes_by_region: t.executed_bytes_by_region.clone(),
            functions_never_entered: rep.functions.iter().filter(|f| f.instructions_covered == 0).count(),
            functions_partly_covered: rep.functions.iter().filter(|f| f.instructions_covered > 0 && f.blocks_covered < f.blocks).count(),
            top_segments: {
                let mut r: Vec<_> = rep.segments.iter().filter(|r| r.unique > 0).collect();
                r.sort_by_key(|r| std::cmp::Reverse(r.unique));
                r.iter().take(5).map(|r| format!("{} {} (+{} only it runs)", &r.id[..8], r.title, r.unique)).collect()
            },
            notes: rep.notes.clone(),
        })
    }

    /// Marks what coverage.toml calls data or unreachable as taken, so it isn't a gap.
    fn mark_annotated(&mut self, exec: &mut [bool]) -> Result<()> {
        let d = &self.report()?.detail;
        for (a, b) in d.data.iter().chain(&d.unreachable) {
            for o in *a..=*b {
                if let Some(e) = exec.get_mut(o as usize) {
                    *e = true;
                }
            }
        }
        Ok(())
    }

    /// `dj connector-check`: the connector's flags in the database against the decoder,
    /// inside the symbol maps' functions (skipping annotated data and unreachable code).
    pub fn connector_check(&mut self) -> Result<analysis::ConformanceReport> {
        self.analyzed()?;
        let d = &self.report.as_ref().unwrap().detail;
        let skip: Vec<(u64, u64)> = d.data.iter().chain(&d.unreachable).copied().collect();
        Ok(analysis::check_flags(&d.analyzed, &d.prg, &skip))
    }

    /// Uncovered PRG with no symbol map to divide it up: the runs of bytes no instruction that
    /// ran occupies, largest first (`sort` doesn't apply: nearness needs functions). Data
    /// shows up here too.
    pub fn uncovered_ranges(&mut self, _sort: GapSort, limit: usize, cursor: usize) -> Result<Page<UncoveredRange>> {
        let (prg, flags) = self.need_flags()?;
        let cpu = self.cpu.clone();
        let (mut exec, from_flags) = match cpu.as_deref().and_then(|c| self.col.decoders.get(c)) {
            // A plugin decodes the lengths in a worker.
            Some(crate::decode::DecoderRef::Plugin(p)) if !analysis::has_operand_flags(&flags) => (p.executed_bytes(&prg, &flags)?, false),
            dec => analysis::executed_bytes(dec.and_then(|d| d.built_in()), &prg, &flags),
        };
        let region = self.report()?.detail.region.clone();
        self.mark_annotated(&mut exec)?;
        let mut rows: Vec<UncoveredRange> = analysis::uncovered_ranges(&exec)
            .into_iter()
            .map(|(start, end)| UncoveredRange { at: format!("{region}:{start:#x}"), end: format!("{region}:{:#x}", end - 1), cpu: self.cpu_text(start), bytes: end - start })
            .collect();
        rows.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.at.cmp(&b.at)));
        let total = rows.len();
        let how = if from_flags { String::new() } else { format!(" This core sets no operand flags, so the bytes each instruction occupies come from {} instruction lengths.", cpu.as_deref().unwrap_or("6502")) };
        let note = format!("no symbol map: these are {region} byte ranges that no instruction that ran occupies, largest first, and they include any data coverage.toml doesn't mark.{how} For gaps by function, add a symbol map: {ADD_SYMBOLS}");
        Ok(Page::new(rows.into_iter().skip(cursor).take(limit).collect(), total, cursor).with_note(note))
    }

    /// Uncovered code, one row per function that has any, ranked by `sort`.
    pub fn gaps(&mut self, sort: GapSort, only: GapFilter, limit: usize, cursor: usize) -> Result<Page<Gap>> {
        self.need_prg()?;
        self.analyzed()?;
        let rep = self.report.as_ref().unwrap();
        let d = &rep.detail;
        let mut rows = vec![];
        for f in &d.analyzed {
            let covered = f.instructions.iter().filter(|i| d.hit(i.offset)).count();
            if covered == f.instructions.len() || f.instructions.is_empty() {
                continue;
            }
            let entered = covered > 0;
            match only {
                GapFilter::All => {}
                GapFilter::Never if entered => continue,
                GapFilter::Partial if !entered => continue,
                _ => {}
            }
            let succ = f.successors.clone();
            let uncovered: Vec<usize> = (0..f.blocks.len()).filter(|i| !d.hit(f.blocks[*i].offset)).collect();
            let near: HashSet<u64> = f.blocks.iter().zip(&succ).filter(|(b, _)| d.hit(b.offset)).flat_map(|(_, s)| s.iter().copied()).filter(|o| !d.hit(*o)).collect();
            let biggest = uncovered.iter().map(|i| &f.blocks[*i]).filter(|b| near.contains(&b.offset)).max_by_key(|b| b.instructions.len());
            rows.push(Gap {
                function: f.func.name.clone(),
                at: format!("{}:{:#x}", f.func.region, f.func.offset),
                cpu: f.func.cpu_addr.map(|c| cpu_text(c)),
                instructions: f.instructions.len(),
                uncovered_instructions: f.instructions.len() - covered,
                blocks: f.blocks.len(),
                uncovered_blocks: uncovered.len(),
                entered,
                skipped_by_covered_branch: near.len(),
                best_frontier_block: biggest.map(|b| match b.cpu_addr {
                    Some(c) => cpu_text(c),
                    None => format!("{}:{:#x}", f.func.region, b.offset),
                }),
            });
        }
        match sort {
            GapSort::Size => rows.sort_by(|a, b| b.uncovered_instructions.cmp(&a.uncovered_instructions).then(a.at.cmp(&b.at))),
            GapSort::Nearness => rows.sort_by(|a, b| (b.skipped_by_covered_branch > 0).cmp(&(a.skipped_by_covered_branch > 0)).then(b.entered.cmp(&a.entered)).then(b.uncovered_instructions.cmp(&a.uncovered_instructions))),
        }
        let total = rows.len();
        Ok(Page::new(rows.into_iter().skip(cursor).take(limit).collect(), total, cursor))
    }

    /// One function in detail: its blocks, who enters it, and its covered callers.
    pub fn function(&mut self, what: &str, segments_limit: usize) -> Result<FunctionInfo> {
        if !self.has_symbols()? {
            bail!("this needs a symbol map. {ADD_SYMBOLS}");
        }
        let a = self.resolve(what)?;
        self.need_prg()?;
        self.analyzed()?;
        let rep = self.report.as_ref().unwrap();
        let d = &rep.detail;
        let f = d
            .analyzed
            .iter()
            .find(|f| a.region == f.func.region && a.offset >= f.func.offset && a.offset < f.func.offset + f.func.size.max(1))
            .ok_or_else(|| match d.annotated_functions.iter().find(|f| a.region == f.region && a.offset >= f.offset && a.offset < f.offset + f.size.max(1)) {
                Some(f) => anyhow!("{} is in {}, which coverage.toml marks wholly unreachable or data, so it isn't counted", a.text, f.name),
                None => anyhow!("{} is not inside a function the symbol maps describe", a.text),
            })?;
        let firsts = self.first_frames(&f.func.region, f.func.offset, f.func.offset + f.func.size)?;
        let succ = f.successors.clone();
        let blocks = f
            .blocks
            .iter()
            .zip(&succ)
            .map(|(b, s)| BlockRow {
                at: format!("{}:{:#x}", f.func.region, b.offset),
                cpu: b.cpu_addr.map(|c| cpu_text(c)),
                instructions: b.instructions.len(),
                covered: d.hit(b.offset),
                first_run: firsts.get(&b.offset).map(|(id, fr)| FirstRun { segment: id.clone(), short: self.short(id), title: self.title(id), frame: *fr }),
                next: s.iter().map(|o| f.blocks.iter().find(|b| b.offset == *o).and_then(|b| b.cpu_addr).map(|c| cpu_text(c)).unwrap_or_else(|| format!("{}:{o:#x}", f.func.region))).collect(),
            })
            .collect();
        let callers = self.callers(f);
        let info = FunctionInfo {
            note: None,
            name: f.func.name.clone(),
            at: format!("{}:{:#x}", f.func.region, f.func.offset),
            cpu: f.func.cpu_addr.map(|c| cpu_text(c)),
            size: f.func.size,
            instructions: f.instructions.len(),
            instructions_covered: f.instructions.iter().filter(|i| d.hit(i.offset)).count(),
            blocks,
            callers,
            entered_by: Page { items: vec![], total: 0, next_cursor: None, note: None },
        };
        let entry = (info.at.clone(), f.func.region.clone(), f.func.offset);
        let mut info = info;
        info.entered_by = self.hits(&entry.1, entry.2, entry.2, segments_limit, 0)?;
        Ok(info)
    }

    /// The first segment (best first) and frame to run each offset of `start..end`.
    fn first_frames(&self, region: &str, start: u64, end: u64) -> Result<HashMap<u64, (String, u64)>> {
        let keys = cache::current_keys(&self.conn, &self.col, &self.setup)?;
        let mut by_key: HashMap<String, (String, usize, bool)> = HashMap::new();
        for (id, (k, st)) in &keys {
            if let Some(k) = k {
                by_key.insert(k.clone(), (id.clone(), self.col.chain(id).map(|c| c.len()).unwrap_or(0), *st == Status::Dirty));
            }
        }
        let mut st = self.conn.prepare_cached("SELECT content, rom_offset, frame FROM first_hits WHERE region = ?1 AND rom_offset >= ?2 AND rom_offset < ?3")?;
        let rows = st.query_map(rusqlite::params![region, start as i64, end as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64, r.get::<_, i64>(2)? as u64)))?;
        let mut best: HashMap<u64, ((bool, usize, u64), String, u64)> = HashMap::new();
        for row in rows {
            let (content, off, frame) = row?;
            let Some((id, depth, dirty)) = by_key.get(&content) else { continue };
            let rank = (*dirty, *depth, frame);
            let e = best.entry(off).or_insert((rank, id.clone(), frame));
            if rank < e.0 {
                *e = (rank, id.clone(), frame);
            }
        }
        Ok(best.into_iter().map(|(o, (_, id, f))| (o, (id, f))).collect())
    }

    /// JSR and JMP sites anywhere in the analyzed code that target `f`'s entry.
    fn callers(&self, f: &AnalyzedFunction) -> Vec<Caller> {
        let Some(entry) = f.func.cpu_addr else { return vec![] };
        let d = &self.report.as_ref().unwrap().detail;
        let mut out = vec![];
        for g in &d.analyzed {
            for c in g.calls.iter().filter(|c| c.target == entry) {
                out.push(Caller {
                    function: g.func.name.clone(),
                    at: format!("{}:{:#x}", g.func.region, c.at),
                    cpu: g.func.cpu_addr.map(|a| cpu_text(a + (c.at - g.func.offset))),
                    kind: c.kind.into(),
                    covered: d.hit(c.at),
                });
            }
        }
        out.sort_by_key(|c| !c.covered);
        out
    }

    /// Where to start exploring toward uncovered code. For an address in an uncovered block,
    /// the covered blocks that branch or fall into it; for a function never entered, its
    /// covered callers; with no address, the largest such edges across the ROM.
    pub fn frontier(&mut self, what: Option<&str>, limit: usize, cursor: usize) -> Result<Page<FrontierEdge>> {
        if !self.has_symbols()? {
            bail!("this needs a symbol map. {ADD_SYMBOLS}");
        }
        self.need_prg()?;
        let target = what.map(|w| self.resolve(w)).transpose()?;
        self.analyzed()?;
        let rep = self.report.as_ref().unwrap();
        let d = &rep.detail;
        // (from function, from block, branch instruction offset, target block offset, target size, target function)
        let mut edges: Vec<(usize, usize, u64, u64, usize)> = vec![];
        let mut callers_of: Vec<usize> = vec![];
        for (fi, f) in d.analyzed.iter().enumerate() {
            if let Some(t) = &target {
                let inside = t.region == f.func.region && t.offset >= f.func.offset && t.offset < f.func.offset + f.func.size.max(1);
                if !inside {
                    continue;
                }
                if !f.instructions.iter().any(|i| d.hit(i.offset)) {
                    callers_of.push(fi);
                    continue;
                }
            }
            let succ = f.successors.clone();
            for (bi, (b, s)) in f.blocks.iter().zip(&succ).enumerate() {
                if !d.hit(b.offset) {
                    continue;
                }
                for o in s {
                    if d.hit(*o) {
                        continue;
                    }
                    if let Some(t) = &target {
                        // Only edges into the block that holds the address, or any block of the function when given its entry.
                        let tb = f.blocks.iter().rposition(|b| b.offset <= t.offset).unwrap_or(0);
                        if t.offset != f.func.offset && f.blocks[tb].offset != *o {
                            continue;
                        }
                    }
                    // Size: the uncovered blocks reachable from the target inside the function.
                    let size = uncovered_reach(f, &succ, *o, d);
                    edges.push((fi, bi, *b.instructions.last().unwrap_or(&b.offset), *o, size));
                }
            }
        }
        let mut out = vec![];
        for (fi, bi, branch, to, size) in &edges {
            let f = &d.analyzed[*fi];
            let b = &f.blocks[*bi];
            let tb = f.blocks.iter().find(|x| x.offset == *to);
            let cpu = |o: u64| f.func.cpu_addr.map(|c| cpu_text(c + (o - f.func.offset)));
            out.push(FrontierEdge {
                kind: "branch".into(),
                function: f.func.name.clone(),
                uncovered: tb.and_then(|x| x.cpu_addr).map(|c| cpu_text(c)).unwrap_or_else(|| format!("{}:{to:#x}", f.func.region)),
                uncovered_instructions: *size,
                from_block: b.cpu_addr.map(|c| cpu_text(c)).unwrap_or_else(|| format!("{}:{:#x}", f.func.region, b.offset)),
                branch: cpu(*branch).unwrap_or_else(|| format!("{}:{branch:#x}", f.func.region)),
                branch_at: format!("{}:{branch:#x}", f.func.region),
                reached_by: vec![],
            });
        }
        for fi in callers_of {
            let f = &d.analyzed[fi];
            for c in self.callers(f).into_iter().filter(|c| c.covered) {
                out.push(FrontierEdge {
                    kind: c.kind.to_lowercase(),
                    function: f.func.name.clone(),
                    uncovered: f.func.cpu_addr.map(|c| cpu_text(c)).unwrap_or_else(|| format!("{}:{:#x}", f.func.region, f.func.offset)),
                    uncovered_instructions: f.instructions.len(),
                    from_block: c.function.clone(),
                    branch: c.cpu.clone().unwrap_or_else(|| c.at.clone()),
                    branch_at: c.at.clone(),
                    reached_by: vec![],
                });
            }
        }
        out.sort_by(|a, b| b.uncovered_instructions.cmp(&a.uncovered_instructions).then(a.branch_at.cmp(&b.branch_at)));
        let total = out.len();
        let mut page: Vec<FrontierEdge> = out.into_iter().skip(cursor).take(limit).collect();
        for e in &mut page {
            let (region, off) = crate::player::parse_region_offset(&e.branch_at)?;
            e.reached_by = self.hits(&region, off, off, 3, 0)?.items;
        }
        if total == 0 && target.is_some() {
            bail!("no covered code leads directly into it: either it is covered already, or nothing that runs branches or calls there (an indirect jump, an interrupt or a table may reach it)");
        }
        Ok(Page::new(page, total, cursor))
    }
}

fn uncovered_reach(f: &AnalyzedFunction, succ: &[Vec<u64>], start: u64, d: &coverage::Detail) -> usize {
    let mut seen = HashSet::new();
    let mut stack = vec![start];
    let mut n = 0;
    while let Some(o) = stack.pop() {
        if !seen.insert(o) || d.hit(o) {
            continue;
        }
        if let Some(i) = f.blocks.iter().position(|b| b.offset == o) {
            n += f.blocks[i].instructions.len();
            stack.extend(succ[i].iter().copied());
        }
    }
    n
}

fn parse_num_hex(s: &str) -> Result<u64> {
    let s = s.trim();
    let h = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u64::from_str_radix(h, 16).map_err(|_| anyhow!("not a hex number: {s}"))
}

fn parse_num(s: &str) -> Result<u64> {
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u64::from_str_radix(h, 16).map_err(|_| anyhow!("not a number: {s}")),
        None => s.parse().map_err(|_| anyhow!("not a number: {s}")),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum GapSort {
    Size,
    Nearness,
}

impl std::str::FromStr for GapSort {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "size" => Ok(GapSort::Size),
            "nearness" | "near" => Ok(GapSort::Nearness),
            _ => bail!("sort is size or nearness"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum GapFilter {
    All,
    Never,
    Partial,
}

impl std::str::FromStr for GapFilter {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "all" => Ok(GapFilter::All),
            "never" | "never-entered" => Ok(GapFilter::Never),
            "partial" => Ok(GapFilter::Partial),
            _ => bail!("only is all, never or partial"),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Addr {
    pub region: String,
    pub offset: u64,
    /// `REGION:0xOFFSET`
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: usize,
    /// Pass as `cursor` for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<usize>,
    /// How to read these rows, when they aren't what they usually are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl<T> Page<T> {
    fn new(items: Vec<T>, total: usize, cursor: usize) -> Self {
        let next = cursor + items.len();
        Page { items, total, next_cursor: (next < total).then_some(next), note: None }
    }

    fn with_note(mut self, note: String) -> Self {
        self.note = Some(note);
        self
    }
}

#[derive(Serialize)]
pub struct SegmentHit {
    pub segment: String,
    pub short: String,
    pub title: String,
    /// First frame (inside the segment) that runs it.
    pub frame: u64,
    /// The exact offset that ran first (for a range).
    pub at: String,
    pub depth: usize,
    pub status: String,
    /// Dirty segments don't count toward coverage.
    pub counts: bool,
    /// Nearest snapshot at or before `frame` in the local database.
    pub nearest_snapshot: Option<u64>,
}

#[derive(Serialize)]
pub struct Xref {
    pub address: Addr,
    pub hits: Page<SegmentHit>,
}

#[derive(Serialize)]
pub struct Ratio {
    pub covered: usize,
    pub total: usize,
    pub percent: f64,
}

#[derive(Serialize)]
pub struct LeftOut {
    pub dirty: usize,
    pub unplayed: usize,
    /// Drafts, and segments with unsaved changes: they count once saved.
    pub unsaved: usize,
}

/// One segment's share of the coverage (`dj summary --segments`), in instructions, or in
/// opcode bytes without a symbol map.
#[derive(Serialize)]
pub struct SegmentShare {
    pub segment: String,
    pub short: String,
    pub title: String,
    pub depth: usize,
    /// It has `[WRITE]` lines, so what it runs isn't reached by play alone.
    pub poked: bool,
    pub ticks: Option<i64>,
    /// Run during its own frames.
    pub own: usize,
    /// ... that no segment above it ran.
    pub new_vs_ancestors: usize,
    /// ... that no other segment ran.
    pub unique: usize,
}

#[derive(Serialize)]
pub struct Summary {
    pub setup: String,
    pub symbols: bool,
    pub instructions: Ratio,
    pub blocks: Ratio,
    pub functions: Ratio,
    pub by_play_alone: Ratio,
    pub unreachable_instructions: usize,
    /// PRG bytes coverage.toml marks as data.
    pub data_bytes: usize,
    /// Functions left out because coverage.toml marks all of them unreachable or data.
    pub annotated_functions: usize,
    /// Code that ran where coverage.toml says none can.
    pub annotation_warnings: Vec<String>,
    pub executed_outside_symbols: usize,
    pub segments: usize,
    pub segments_left_out: LeftOut,
    /// Units (instructions, or opcode bytes) only unsaved segments run.
    pub unsaved_would_add: usize,
    /// Units only dirty segments ran, the last time each played.
    pub if_cleaned: usize,
    /// Opcode bytes run in each of the connector's regions.
    pub executed_bytes_by_region: std::collections::BTreeMap<String, usize>,
    pub functions_never_entered: usize,
    pub functions_partly_covered: usize,
    pub top_segments: Vec<String>,
    /// What the report wants said: no decoder for the code's CPU, which decoder plugin
    /// decoded it, a ROM in the wrong byte order, ...
    pub notes: Vec<String>,
}

#[derive(Serialize)]
pub struct Gap {
    pub function: String,
    pub at: String,
    pub cpu: Option<String>,
    pub instructions: usize,
    pub uncovered_instructions: usize,
    pub blocks: usize,
    pub uncovered_blocks: usize,
    /// Whether any of it runs.
    pub entered: bool,
    /// Uncovered blocks that covered code branches or falls into.
    pub skipped_by_covered_branch: usize,
    /// The largest of those, a good argument for `frontier`.
    pub best_frontier_block: Option<String>,
}

/// A run of PRG bytes no instruction that ran occupies, from `uncovered_ranges`.
#[derive(Serialize)]
pub struct UncoveredRange {
    pub at: String,
    /// Its last byte.
    pub end: String,
    pub cpu: Option<String>,
    pub bytes: u64,
}

#[derive(Serialize)]
pub struct FirstRun {
    pub segment: String,
    pub short: String,
    pub title: String,
    pub frame: u64,
}

#[derive(Serialize)]
pub struct BlockRow {
    pub at: String,
    pub cpu: Option<String>,
    pub instructions: usize,
    pub covered: bool,
    pub first_run: Option<FirstRun>,
    /// Blocks control can go to next, inside the function.
    pub next: Vec<String>,
}

#[derive(Serialize)]
pub struct Caller {
    pub function: String,
    pub at: String,
    pub cpu: Option<String>,
    pub kind: String,
    pub covered: bool,
}

#[derive(Serialize)]
pub struct FunctionInfo {
    /// How to read this, when it didn't come from a symbol map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub name: String,
    pub at: String,
    pub cpu: Option<String>,
    pub size: u64,
    pub instructions: usize,
    pub instructions_covered: usize,
    pub blocks: Vec<BlockRow>,
    pub callers: Vec<Caller>,
    pub entered_by: Page<SegmentHit>,
}

#[derive(Serialize)]
pub struct FrontierEdge {
    /// "branch" (a covered block that can branch or fall into uncovered code), or "jsr"/"jmp"
    /// (a covered call to a function that never runs).
    pub kind: String,
    pub function: String,
    pub uncovered: String,
    /// Uncovered instructions reachable from there inside the function.
    pub uncovered_instructions: usize,
    pub from_block: String,
    /// The branch or call instruction that decides it.
    pub branch: String,
    pub branch_at: String,
    /// Segments and frames that run that instruction: where to open a session.
    pub reached_by: Vec<SegmentHit>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::{Cache, CacheSettings, ContentRow, Recording};
    use crate::coverage::FLAG_OPCODE;

    /// A hydrated project with one segment and no symbol map, whose ROM is 32 KB of NROM:
    /// $8000 LDA #1; BNE $8007; INC $10; RTS; $8007 DEC $11; RTS. Only the LDA and BNE ran.
    fn project(name: &str, write_rom: bool) -> (std::path::PathBuf, ProjectQueries) {
        project_with(name, write_rom, 2)
    }

    fn project_with(name: &str, write_rom: bool, prg_banks: u8) -> (std::path::PathBuf, ProjectQueries) {
        project_full(name, write_rom, prg_banks, None, None)
    }

    /// `project`, with a coverage.toml (its annotations) and a CSV symbol map.
    fn project_full(name: &str, write_rom: bool, prg_banks: u8, annotations: Option<&str>, symbols: Option<&str>) -> (std::path::PathBuf, ProjectQueries) {
        let dir = std::env::temp_dir().join(format!("dj-query-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("segments")).unwrap();
        std::fs::create_dir_all(dir.join(".local")).unwrap();
        std::fs::write(dir.join("config.toml"), "format = 1\nname = \"t\"\n[rom]\nsha256 = \"\"\nfile = \"t.nes\"\n[core]\nname = \"c\"\nbuild = \"c\"\n[[ports]]\nport = 1\ndevice = \"JOYPAD\"\n[hash]\nregions = [\"RAM\"]\n").unwrap();
        if let Some(csv) = symbols {
            std::fs::write(dir.join("symbols.csv"), csv).unwrap();
            let mut c = std::fs::OpenOptions::new().append(true).open(dir.join("config.toml")).unwrap();
            std::io::Write::write_all(&mut c, b"[[symbols]]\nfile = \"symbols.csv\"\nformat = \"csv\"\n").unwrap();
        }
        std::fs::write(dir.join("coverage.toml"), annotations.unwrap_or("")).unwrap();
        let id = "11111111-1111-1111-1111-111111111111";
        std::fs::write(dir.join("segments").join(format!("{id}.segment")), format!("dj-segment 1\nid: {id}\nparent: none\ntitle: s\nframes: 1\nstart-hash: a\nend-hash: b\n---\n")).unwrap();
        let rom_path = dir.join("t.nes");
        if write_rom {
            let mut rom = b"NES\x1a".to_vec();
            rom.push(prg_banks);
            rom.resize(16, 0);
            rom.extend([0xA9, 0x01, 0xD0, 0x03, 0xE6, 0x10, 0x60, 0xC6, 0x11, 0x60]);
            rom.resize(16 + 0x8000, 0xFF);
            std::fs::write(&rom_path, rom).unwrap();
        }
        std::fs::write(dir.join(".local").join("local.toml"), format!("[rom]\npath = {:?}\n", rom_path.display().to_string())).unwrap();
        let col = Project::open(&dir).unwrap();
        let body = cache::body_hash(&col.segments[id], &crate::player::devices_at_start(&col, id).unwrap()).unwrap();
        let key = cache::content_key("setup", "a", &body);
        let mut flags = vec![0u8; 0x8000];
        flags[0] = FLAG_OPCODE;
        flags[2] = FLAG_OPCODE;
        let mut c = Cache::open(&col, "setup", &[], CacheSettings::resolve(None, None).unwrap()).unwrap();
        let row = ContentRow { key, segment_id: id.into(), start_hash: "a".into(), end_hash: "b".into(), body, frames: 1, ticks: None, coverage: true };
        let rec = Recording { coverage: vec![("PRG".into(), flags)], first_hits: vec![("PRG".into(), 0, 0), ("PRG".into(), 2, 0)], ..Default::default() };
        c.record(&row, &rec).unwrap();
        drop(c);
        let p = ProjectQueries::open(&dir, None).unwrap();
        (dir, p)
    }

    #[test]
    fn the_rom_loads_without_symbols() {
        let (dir, mut p) = project("rom", true);
        assert_eq!(p.prg.as_ref().map(|b| (b.len(), b[0])), Some((0x8000, 0xA9)));
        assert!(!p.has_symbols().unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rom_that_cant_be_read_says_so() {
        let (dir, mut p) = project("norom", false);
        let e = p.uncovered_ranges(GapSort::Size, 10, 0).err().unwrap().to_string();
        assert!(e.contains("can't be read") && e.contains("t.nes"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gaps_without_symbols_are_ranges() {
        let (dir, mut p) = project("gaps", true);
        let g = p.uncovered_ranges(GapSort::Nearness, 10, 0).unwrap();
        assert_eq!(g.total, 1);
        let r = &g.items[0];
        assert_eq!((r.at.as_str(), r.end.as_str(), r.cpu.as_deref(), r.bytes), ("PRG:0x4", "PRG:0x7fff", Some("$8004"), 0x7FFC));
        let v = serde_json::to_value(&g).unwrap();
        assert!(v["items"][0].get("ways_in").is_none());
        let note = g.note.unwrap();
        assert!(note.contains("no symbol map") && note.contains("[[symbols]]"), "{note}");
        // The fixture's core set no operand flags: lengths came from the 6502 table.
        assert!(note.contains("no operand flags"), "{note}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn function_and_frontier_need_symbols() {
        let (dir, mut p) = project("func", true);
        for e in [p.function("$8002", 5).err().unwrap(), p.frontier(None, 10, 0).err().unwrap(), p.frontier(Some("$8004"), 10, 0).err().unwrap(), p.gaps(GapSort::Size, GapFilter::All, 10, 0).err().unwrap()] {
            let e = e.to_string();
            assert!(e.contains("needs a symbol map") && e.contains("dj init --symbols") && e.contains("docs/coverage.md#symbol-maps"), "{e}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bankable_rom_has_no_cpu_addresses() {
        let (dir, mut p) = project_with("bank", true, 4);
        assert!(p.resolve("$8000").is_err());
        let g = p.uncovered_ranges(GapSort::Size, 10, 0).unwrap();
        assert_eq!(g.items[0].cpu, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn annotations_leave_data_out_without_symbols() {
        let ann = "[[unreachable]]\nrange = \"0x7-0x9\"\nwhy = \"dead\"\n[[data]]\nrange = \"0x100-0x7FFF\"\nwhy = \"tables\"\n";
        let (dir, mut p) = project_full("ann", true, 2, Some(ann), None);
        let s = p.summary().unwrap();
        assert_eq!((s.instructions.covered, s.instructions.total, s.unreachable_instructions, s.data_bytes), (2, 0x100 - 3, 3, 0x7F00));
        assert!(s.annotation_warnings.is_empty());
        // Neither is a gap.
        let g = p.uncovered_ranges(GapSort::Size, 10, 0).unwrap();
        let ranges: Vec<(&str, &str)> = g.items.iter().map(|r| (r.at.as_str(), r.end.as_str())).collect();
        assert_eq!(ranges, vec![("PRG:0xa", "PRG:0xff"), ("PRG:0x4", "PRG:0x6")]);
        let d = &p.report().unwrap().detail;
        assert_eq!(d.annotation_at(0x8).map(|e| e.why.as_str()), Some("dead"));
        assert!(d.is_data(0x100) && !d.is_data(0xFF));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn annotations_warn_when_code_runs_there() {
        let ann = "[[data]]\nrange = \"0x1000\"\n[[unreachable]]\nrange = \"PRG:0x2-0x3\"\n";
        let (dir, mut p) = project_full("warn", true, 2, Some(ann), None);
        let w = p.report().unwrap().annotation_warnings.clone();
        assert_eq!(w.len(), 1);
        let w = &w[0];
        assert_eq!((w.entry.as_str(), w.range.as_str(), w.at.as_str()), ("unreachable entry 1", "PRG:0x0002-0x0003", "PRG:0x0002"));
        assert_eq!(w.segments, vec!["11111111-1111-1111-1111-111111111111"]);
        assert_eq!(w.text(&p.col), "coverage.toml unreachable entry 1 (PRG:0x0002-0x0003) ran as code at PRG:0x0002 in \"s\"");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn annotations_with_symbols() {
        // f covers the whole routine; bytes 4-6 (INC $10; RTS) are declared data, and a
        // function is added at 7 (DEC $11; RTS), which cuts f short.
        let ann = "[[data]]\nrange = \"0x4-0x6\"\n[[function]]\nat = \"0x7\"\nname = \"tail\"\nwhy = \"the branch target\"\n";
        let (dir, mut p) = project_full("sym", true, 2, Some(ann), Some("name,region,offset,size,cpu\nf,PRG,0,A,8000\n"));
        let r = p.report().unwrap();
        assert!(r.symbols);
        let rows: Vec<(&str, &str, usize, usize)> = r.functions.iter().map(|f| (f.name.as_str(), f.offset.as_str(), f.instructions, f.instructions_covered)).collect();
        assert_eq!(rows, vec![("f", "0x0", 2, 2), ("tail", "0x7", 2, 0)]);
        assert_eq!((r.totals.instructions, r.totals.data_bytes), (4, 3));
        assert_eq!(r.totals.annotated_functions, 0);
        assert_eq!(p.resolve("tail").unwrap().offset, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Records connector facts for the fixture's setup, as a session would.
    fn record_regions(dir: &std::path::Path, regions: &str) {
        let conn = rusqlite::Connection::open(dir.join(".local").join("cache.db")).unwrap();
        let info = serde_json::json!({ "regions": regions }).to_string();
        conn.execute("UPDATE setups SET info = ?1 WHERE id = 'setup'", [info]).unwrap();
    }

    #[test]
    fn the_connector_places_symbols_and_picks_the_decoder() {
        let csv = "name,region,offset,size,cpu\nf,PRG,0,4,8000\n";
        // PRG from byte 16 as Mesen reports it: the same as the iNES default.
        let (dir, _) = project_full("facts", true, 2, None, Some(csv));
        record_regions(&dir, r#"[{"name":"RAM","size":2048,"cpu":"6502","has_data":false,"file_offset":null},{"name":"PRG","size":32768,"cpu":"6502","has_data":true,"file_offset":16}]"#);
        let mut p = ProjectQueries::open(&dir, None).unwrap();
        let r = p.report().unwrap();
        assert!(r.symbols && r.notes.is_empty());
        assert_eq!((r.detail.region.as_str(), r.totals.instructions), ("PRG", 2));
        // An instruction set with no decoder: no functions, and a note saying why.
        record_regions(&dir, r#"[{"name":"PRG","size":32768,"cpu":"z80","has_data":true,"file_offset":16}]"#);
        let mut p = ProjectQueries::open(&dir, None).unwrap();
        let r = p.report().unwrap();
        assert!(!r.symbols);
        assert!(r.notes.iter().any(|n| n.contains("no decoder for the z80")), "{:?}", r.notes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn connector_check_without_operand_flags() {
        // f is LDA #1; BNE: both ran, flagged as opcodes only.
        let (dir, mut p) = project_full("check", true, 2, None, Some("name,region,offset,size,cpu\nf,PRG,0,4,8000\n"));
        let r = p.connector_check().unwrap();
        assert!(!r.operand_flags);
        assert_eq!(r.instructions_checked, 2);
        assert!(r.opcode_not_at_start.is_empty() && r.operand_unexpected.is_empty() && r.operand_missing.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        // Without symbols there are no functions to check against.
        let (dir, mut p) = project("check2", true);
        assert!(p.connector_check().err().unwrap().to_string().contains("needs a symbol map"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wholly_annotated_functions_are_left_out() {
        // dead (7-9) is all unreachable, table (4-6) all data: only f counts.
        let ann = "[[unreachable]]\nrange = \"0x7-0x9\"\n[[data]]\nrange = \"0x4-0x6\"\n";
        let csv = "name,region,offset,size,cpu\nf,PRG,0,4,8000\ntable,PRG,4,3,8004\ndead,PRG,7,3,8007\n";
        let (dir, mut p) = project_full("whole", true, 2, Some(ann), Some(csv));
        let r = p.report().unwrap();
        assert_eq!(r.functions.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["f"]);
        assert_eq!((r.totals.functions, r.totals.functions_entered, r.totals.annotated_functions), (1, 1, 2));
        assert_eq!(r.detail.analyzed.len(), r.detail.unreachable_per_function.len());
        let s = p.summary().unwrap();
        assert_eq!((s.functions.covered, s.functions.total, s.annotated_functions), (1, 1, 2));
        assert!(p.function("dead", 5).err().unwrap().to_string().contains("wholly unreachable or data"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A CPU address as the queries print it: `$C123` for 16-bit CPUs, `$80001234` for wider ones.
fn cpu_text(a: u64) -> String {
    if a > 0xFFFF { format!("${a:08X}") } else { format!("${a:04X}") }
}

// ---- parity with comparison cores (docs/cli.md#parity, docs/mcp.md#parity) ----

/// A block (`REGION:0xOFFSET`) and its parity per comparison core (None: it never ran).
pub type BlockParity = (String, Vec<(String, Option<crate::parity::State>)>);

/// Instructions that ran, by parity.
#[derive(Serialize, Default, Clone, Copy, Debug, PartialEq)]
pub struct ParityCounts {
    pub failed: usize,
    pub failed_older_build: usize,
    pub parity: usize,
    pub untested: usize,
}

impl ParityCounts {
    fn add(&mut self, s: crate::parity::State) {
        use crate::parity::State::*;
        match s {
            Failed => self.failed += 1,
            FailedOlderBuild => self.failed_older_build += 1,
            Parity => self.parity += 1,
            Untested => self.untested += 1,
        }
    }

    /// Everything that ran has parity.
    pub fn complete(&self) -> bool {
        self.failed + self.failed_older_build + self.untested == 0
    }
}

#[derive(Serialize)]
pub struct ParityFunction {
    pub name: String,
    pub at: String,
    #[serde(flatten)]
    pub counts: ParityCounts,
}

/// A failure kept for a comparison core.
#[derive(Serialize, Clone)]
pub struct FailureRow {
    pub id: i64,
    pub segment: String,
    pub short: String,
    pub title: String,
    pub frame: u64,
    /// Where in the frame the verdict came: a breakpoint's name, "the frame end", "a write".
    /// Empty when it wasn't a verdict, and for failures kept before this was recorded.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
    /// The last jump before it (where the comparison core was told the baseline's state
    /// had been replaced): the run to reproduce starts there.
    pub jump_segment: String,
    pub jump_frame: u64,
    /// How many frames from there on were pre-roll, not judged.
    pub preroll: u64,
    pub reason: String,
    pub build: String,
    /// It failed with the build there is now (else an older one).
    pub current_build: bool,
    /// Unix seconds.
    pub created: i64,
    /// What differed (the first [`FAILURE_DIFFS`]; `parity_explain` gives them all).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diffs: Vec<DiffRow>,
    /// How many things differed in all.
    pub diffs_total: u64,
}

/// Differences listed with each failure.
pub const FAILURE_DIFFS: usize = 10;

/// One thing that differed on a failing frame, for reading.
#[derive(Serialize, Clone, Debug)]
pub struct DiffRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub len: u64,
    /// The original's bytes, in hex (cut to 64 bytes).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub expected: String,
    /// The comparison core's bytes.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub actual: String,
    /// All of it in a line.
    pub text: String,
}

impl DiffRow {
    pub fn of(d: &crate::compare::Diff) -> DiffRow {
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02X}")).collect::<String>();
        DiffRow {
            label: d.label.clone(),
            region: d.region.clone(),
            address: d.address.map(|a| format!("{a:#06x}")),
            symbol: d.symbol.clone(),
            len: d.len,
            expected: hex(&d.expected),
            actual: hex(&d.actual),
            text: d.describe(),
        }
    }
}

#[derive(Serialize)]
pub struct ParityReport {
    pub compare: String,
    pub build: String,
    pub symbols: bool,
    /// Why there are no counts (nothing recorded yet, no coverage connector), if there aren't.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage_problem: Option<String>,
    /// What the counts count: "instructions", or "opcode bytes" without a symbol map.
    pub unit: &'static str,
    pub counts: ParityCounts,
    pub functions_run: usize,
    pub functions_with_parity: usize,
    /// Functions that ran, most failed (then most unchecked) first.
    pub functions: Vec<ParityFunction>,
    /// Newest first.
    pub failures: Vec<FailureRow>,
}

impl ProjectQueries {
    /// Comparison core `name`'s results, against its library as it is now.
    pub fn parity_results(&self, name: &str) -> Result<crate::parity::Results> {
        let build = crate::parity::current_build(&self.col, name)?;
        crate::parity::Results::load(&self.conn, name, &build)
    }

    fn failure_row(&self, r: &crate::parity::Results, f: &crate::parity::Failure) -> FailureRow {
        FailureRow {
            id: f.id,
            segment: f.segment.clone(),
            short: self.short(&f.segment),
            title: if self.col.segments.contains_key(&f.segment) { self.title(&f.segment) } else { "(segment gone)".into() },
            frame: f.frame,
            at: f.at.clone(),
            jump_segment: f.synced.0.clone(),
            jump_frame: f.synced.1,
            preroll: f.preroll,
            reason: f.reason.clone(),
            build: f.build.clone(),
            current_build: r.is_current(f),
            created: f.created,
            diffs: f.diffs.list.iter().take(FAILURE_DIFFS).map(DiffRow::of).collect(),
            diffs_total: f.diffs.total,
        }
    }

    /// Parity with comparison core `name`: counts overall and per function, and the failures.
    pub fn parity_report(&mut self, name: &str, limit: usize) -> Result<ParityReport> {
        let r = self.parity_results(name)?;
        let mut counts = ParityCounts::default();
        let mut funcs: Vec<ParityFunction> = vec![];
        let (symbols, coverage_problem) = match self.report() {
            Ok(rep) if rep.symbols => {
                for f in rep.detail.analyzed.iter().filter(|f| f.func.region == crate::parity::REGION) {
                    let mut c = ParityCounts::default();
                    for ins in &f.instructions {
                        if let Some(st) = r.state(ins.offset, &rep.detail.prg) {
                            c.add(st);
                            counts.add(st);
                        }
                    }
                    if c != ParityCounts::default() {
                        funcs.push(ParityFunction { name: f.func.name.clone(), at: format!("{}:{:#x}", f.func.region, f.func.offset), counts: c });
                    }
                }
                (true, None)
            }
            Ok(rep) => {
                // No symbol map: opcode bytes.
                let len = [&r.passed, &rep.detail.prg].iter().map(|v| v.len()).chain(r.failures.iter().map(|f| f.flags.len())).max().unwrap_or(0);
                for o in 0..len as u64 {
                    if let Some(st) = r.state(o, &rep.detail.prg) {
                        counts.add(st);
                    }
                }
                (false, None)
            }
            Err(e) => (false, Some(format!("{e:#}"))),
        };
        funcs.sort_by_key(|f| std::cmp::Reverse((f.counts.failed, f.counts.failed_older_build, f.counts.untested)));
        let functions_run = funcs.len();
        let functions_with_parity = funcs.iter().filter(|f| f.counts.complete()).count();
        funcs.truncate(limit);
        let failures = r.failures.iter().rev().map(|f| self.failure_row(&r, f)).collect();
        Ok(ParityReport {
            compare: name.to_string(),
            build: r.build.clone(),
            symbols,
            coverage_problem,
            unit: if symbols { "instructions" } else { "opcode bytes" },
            counts,
            functions_run,
            functions_with_parity,
            functions: funcs,
            failures,
        })
    }

    /// Failures kept for `name`, newest first: only those whose failing frame ran `addr` (an
    /// address, or a function: any of its instructions), and with `old`, only those from an
    /// older build (true) or this one (false).
    pub fn parity_failures(&mut self, name: &str, addr: Option<&str>, old: Option<bool>) -> Result<Vec<FailureRow>> {
        let r = self.parity_results(name)?;
        let offsets: Option<Vec<u64>> = match addr {
            None => None,
            Some(w) => {
                let a = self.resolve(w)?;
                if a.region != crate::parity::REGION {
                    bail!("parity is kept for {} code; {} is in {}", crate::parity::REGION, a.text, a.region);
                }
                // A function's start means the whole function.
                let whole = self.report().ok().and_then(|rep| rep.detail.analyzed.iter().find(|f| f.func.region == a.region && f.func.offset == a.offset).map(|f| f.instructions.iter().map(|i| i.offset).collect()));
                Some(whole.unwrap_or_else(|| vec![a.offset]))
            }
        };
        Ok(r.failures
            .iter()
            .rev()
            .filter(|f| old.is_none_or(|o| o != r.is_current(f)))
            .filter(|f| offsets.as_ref().is_none_or(|os| os.iter().any(|o| crate::parity::Results::failure_ran(f, *o))))
            .map(|f| self.failure_row(&r, f))
            .collect())
    }

    /// The comparison cores with results here: (name, results). Cores whose library isn't on
    /// this machine are left out (their build can't be known).
    pub fn parity_cores(&self) -> Vec<(String, crate::parity::Results)> {
        self.col.config.compare.iter().filter_map(|c| self.parity_results(&c.name).ok().filter(|r| !r.is_empty()).map(|r| (c.name.clone(), r))).collect()
    }

    /// Each block of the function at `what`, with its parity per comparison core with results:
    /// the worst state of its instructions that ran (None: none ran).
    pub fn block_parity(&mut self, what: &str) -> Result<Vec<BlockParity>> {
        let cores = self.parity_cores();
        if cores.is_empty() {
            return Ok(vec![]);
        }
        let a = self.resolve(what)?;
        let rep = self.report()?;
        let Some(f) = rep.detail.analyzed.iter().find(|f| a.region == f.func.region && a.offset >= f.func.offset && a.offset < f.func.offset + f.func.size.max(1)) else { return Ok(vec![]) };
        Ok(f.blocks
            .iter()
            .map(|b| {
                let per = cores.iter().map(|(n, r)| (n.clone(), b.instructions.iter().filter_map(|o| r.state(*o, &rep.detail.prg)).max())).collect();
                (format!("{}:{:#x}", f.func.region, b.offset), per)
            })
            .collect())
    }
}

