use std::panic::{self, UnwindSafe};

use rosu_pp::{
    Beatmap,
    any::hitresult_generator::OsuTools,
    catch::{CatchPerformance, CatchPerformanceAttributes},
    mania::{ManiaPerformance, ManiaPerformanceAttributes},
    osu::{OsuPerformance, OsuPerformanceAttributes},
    taiko::{TaikoPerformance, TaikoPerformanceAttributes},
};

use self::common::*;

mod common;

include!("data/ext_refs.rs");
include!("data/ext_acc_refs.rs");
include!("data/ext_refs_mania.rs");
include!("data/ext_refs_catch.rs");
include!("data/ext_refs_taiko.rs");
include!("data/ext_score_refs_osu.rs");
include!("data/ext_score_refs_osu_stable.rs");
include!("data/ext_score_refs_taiko.rs");
include!("data/ext_score_refs_catch.rs");
include!("data/ext_score_refs_mania.rs");
include!("data/ext_score_refs_mania_stable.rs");

/// A non-SS play simulated by the C# CLI, see `scripts/gen_ext_score_refs.py`.
///
/// If `accuracy` is set, only accuracy, misses and combo are given to rosu-pp
/// and `stats` are the hitresults the C# CLI generated; otherwise `stats` are
/// given as-is.
pub struct ExtScoreRef {
    pub mods: u32,
    pub path: &'static str,
    pub lazer: bool,
    pub accuracy: Option<f64>,
    pub combo: Option<u32>,
    pub stats: &'static [(&'static str, u32)],
    pub legacy_total_score: Option<u32>,
    pub performance: &'static [(&'static str, Option<&'static str>)],
}

impl ExtScoreRef {
    fn stat(&self, key: &str) -> u32 {
        self.stats
            .iter()
            .find_map(|&(k, v)| (k == key).then_some(v))
            .unwrap_or(0)
    }

    fn ctx(&self) -> String {
        format!(
            "{}/{} acc={:?} combo={:?} {:?}",
            self.path, self.mods, self.accuracy, self.combo, self.stats
        )
    }
}

fn compare_opt(
    failures: &mut Vec<String>,
    ctx: &str,
    fname: &str,
    rv: Option<f64>,
    cv: Option<&str>,
) {
    let cv: Option<f64> = cv.map(|s| s.parse().unwrap());
    match (rv, cv) {
        (None, None) => {}
        (Some(a), Some(b)) if parity(a, b) => {}
        _ => failures.push(format!("{ctx}/{fname}: rs={rv:?} cs={cv:?}")),
    }
}

fn compare_stats(failures: &mut Vec<String>, ext: &ExtScoreRef, rosu: &[(&str, u32)]) {
    for &(key, rv) in rosu {
        let cv = ext.stat(key);

        if rv != cv {
            failures.push(format!("{}/stat {key}: rs={rv} cs={cv}", ext.ctx()));
        }
    }
}

fn assert_no_failures(failures: &[String], total: usize) {
    assert!(total > 0, "no references");
    assert!(
        failures.is_empty(),
        "{} mismatches in {total} plays:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn run_osu_score_gate(refs: &[ExtScoreRef]) {
    let mut failures = Vec::new();

    for ext in refs {
        let map = Beatmap::from_path(ext.path).unwrap();
        let mut perf = OsuPerformance::from(&map)
            .mods(ext.mods)
            .lazer(ext.lazer)
            .misses(ext.stat("miss"));

        if let Some(combo) = ext.combo {
            perf = perf.combo(combo);
        }

        if let Some(legacy_total_score) = ext.legacy_total_score {
            perf = perf.legacy_total_score(legacy_total_score);
        }

        let mut perf = match ext.accuracy {
            Some(acc) => perf.accuracy(acc).hitresult_generator::<OsuTools>(),
            None => perf
                .n300(ext.stat("great"))
                .n100(ext.stat("ok"))
                .n50(ext.stat("meh")),
        };

        let state = perf.generate_state().unwrap();
        let attrs = perf.calculate().unwrap();

        if ext.accuracy.is_some() {
            let hr = &state.hitresults;
            let mut stats = vec![
                ("great", hr.n300),
                ("ok", hr.n100),
                ("meh", hr.n50),
                ("miss", hr.misses),
            ];

            if ext.lazer {
                stats.push(("slider_tail_hit", hr.slider_end_hits));
                stats.push((
                    "large_tick_miss",
                    attrs.difficulty.n_large_ticks - hr.large_tick_hits,
                ));
            }

            compare_stats(&mut failures, ext, &stats);
        }

        for &(fname, val) in ext.performance {
            compare_opt(
                &mut failures,
                &ext.ctx(),
                fname,
                perf_opt_val(&attrs, fname),
                val,
            );
        }
    }

    assert_no_failures(&failures, refs.len());
}

/// osu!standard lazer plays with given accuracy and misses, see
/// `scripts/gen_ext_score_refs.py`.
#[test]
fn ext_score_osu() {
    run_osu_score_gate(EXT_SCORE_REFS_OSU);
}

/// osu!stable plays (Classic mod) with misses, imperfect hits, lost combo and,
/// mostly, a legacy total score, plus plays with given accuracy.
#[test]
fn ext_score_osu_stable() {
    run_osu_score_gate(EXT_SCORE_REFS_OSU_STABLE);
}

/// osu!taiko plays with oks, misses and lost combo, plus plays with given
/// accuracy.
#[test]
fn ext_score_taiko() {
    let mut failures = Vec::new();

    for ext in EXT_SCORE_REFS_TAIKO {
        let map = Beatmap::from_path(ext.path).unwrap();
        let mut perf = TaikoPerformance::from(&map)
            .mods(ext.mods)
            .misses(ext.stat("miss"));

        if let Some(combo) = ext.combo {
            perf = perf.combo(combo);
        }

        let mut perf = match ext.accuracy {
            Some(acc) => perf.accuracy(acc).hitresult_generator::<OsuTools>(),
            None => perf.n300(ext.stat("great")).n100(ext.stat("ok")),
        };

        let state = perf.generate_state().unwrap();
        let attrs = perf.calculate().unwrap();

        if ext.accuracy.is_some() {
            let hr = &state.hitresults;
            let stats = [("great", hr.n300), ("ok", hr.n100), ("miss", hr.misses)];
            compare_stats(&mut failures, ext, &stats);
        }

        for &(fname, val) in ext.performance {
            compare_opt(
                &mut failures,
                &ext.ctx(),
                fname,
                taiko_perf_val(&attrs, fname),
                val,
            );
        }
    }

    assert_no_failures(&failures, EXT_SCORE_REFS_TAIKO.len());
}

/// osu!catch plays with missed fruits, droplets and tiny droplets, plus plays
/// with given accuracy.
#[test]
fn ext_score_catch() {
    let mut failures = Vec::new();

    for ext in EXT_SCORE_REFS_CATCH {
        let map = Beatmap::from_path(ext.path).unwrap();
        let mut perf = CatchPerformance::from(&map)
            .mods(ext.mods)
            .misses(ext.stat("miss") + ext.stat("large_tick_miss"));

        if let Some(combo) = ext.combo {
            perf = perf.combo(combo);
        }

        let mut perf = match ext.accuracy {
            Some(acc) => perf.accuracy(acc).hitresult_generator::<OsuTools>(),
            None => perf
                .fruits(ext.stat("great"))
                .droplets(ext.stat("large_tick_hit"))
                .tiny_droplets(ext.stat("small_tick_hit"))
                .tiny_droplet_misses(ext.stat("small_tick_miss")),
        };

        let state = perf.generate_state().unwrap();
        let attrs = perf.calculate().unwrap();

        if ext.accuracy.is_some() {
            let hr = &state.hitresults;
            let stats = [
                ("great", hr.fruits),
                ("large_tick_hit", hr.droplets),
                ("small_tick_hit", hr.tiny_droplets),
                ("small_tick_miss", hr.tiny_droplet_misses),
                ("miss", hr.misses),
            ];
            compare_stats(&mut failures, ext, &stats);
        }

        for &(fname, val) in ext.performance {
            let rv = match fname {
                "pp" => Some(attrs.pp),
                _ => panic!("unknown performance field {fname}"),
            };
            compare_opt(&mut failures, &ext.ctx(), fname, rv, val);
        }
    }

    assert_no_failures(&failures, EXT_SCORE_REFS_CATCH.len());
}

fn run_mania_score_gate(refs: &[ExtScoreRef]) {
    let mut failures = Vec::new();

    for ext in refs {
        let map = Beatmap::from_path(ext.path).unwrap();
        let perf = ManiaPerformance::from(&map)
            .mods(ext.mods)
            .lazer(ext.lazer)
            .misses(ext.stat("miss"));

        let mut perf = match ext.accuracy {
            Some(acc) => perf.accuracy(acc).hitresult_generator::<OsuTools>(),
            None => perf
                .n320(ext.stat("perfect"))
                .n300(ext.stat("great"))
                .n200(ext.stat("good"))
                .n100(ext.stat("ok"))
                .n50(ext.stat("meh")),
        };

        let state = perf.generate_state().unwrap();
        let attrs = perf.calculate().unwrap();

        if ext.accuracy.is_some() {
            let hr = &state;
            let stats = [
                ("perfect", hr.n320),
                ("great", hr.n300),
                ("good", hr.n200),
                ("ok", hr.n100),
                ("meh", hr.n50),
                ("miss", hr.misses),
            ];
            compare_stats(&mut failures, ext, &stats);
        }

        for &(fname, val) in ext.performance {
            let rv = match fname {
                "pp" => Some(attrs.pp),
                "difficulty" => Some(attrs.pp_difficulty),
                _ => panic!("unknown performance field {fname}"),
            };
            compare_opt(&mut failures, &ext.ctx(), fname, rv, val);
        }
    }

    assert_no_failures(&failures, refs.len());
}

/// osu!mania lazer plays with every judgement, plus plays with given accuracy.
#[test]
fn ext_score_mania() {
    run_mania_score_gate(EXT_SCORE_REFS_MANIA);
}

/// osu!mania stable plays (Classic mod) with every judgement, plus plays with
/// given accuracy.
#[test]
fn ext_score_mania_stable() {
    run_mania_score_gate(EXT_SCORE_REFS_MANIA_STABLE);
}

/// Bit-exact taiko performance gate for full-combo SS plays.
#[test]
fn ext_taiko() {
    let mut failures = Vec::new();

    for ext in TAIKO_EXT_REFS {
        let map = Beatmap::from_path(ext.path).unwrap();
        let attrs = TaikoPerformance::from(&map)
            .mods(ext.mods)
            .calculate()
            .unwrap();
        let ctx = format!("{}/{}", ext.path, ext.mods);
        for &(fname, val) in ext.performance {
            compare_opt(
                &mut failures,
                &ctx,
                fname,
                taiko_perf_val(&attrs, fname),
                val,
            );
        }
    }

    assert!(
        failures.is_empty(),
        "{} mismatches:
{}",
        failures.len(),
        failures.join(
            "
"
        )
    );
}

fn taiko_perf_val(attrs: &TaikoPerformanceAttributes, fname: &str) -> Option<f64> {
    match fname {
        "pp" => Some(attrs.pp),
        "difficulty" => Some(attrs.pp_difficulty),
        "accuracy" => Some(attrs.pp_acc),
        "estimated_unstable_rate" => attrs.estimated_unstable_rate,
        _ => panic!("unknown performance field {fname}"),
    }
}

macro_rules! test_cases {
    ( $mode:ident: $path:ident {
        $( $( $mods:ident )+ => {
            $( $key:ident: $value:expr $( , )? )*
        } ;)*
    } ) => {
        let map = Beatmap::from_path(common::$path).unwrap();

        $(
            let mods = 0 $( + $mods )*;
            let (calc, expected) = test_cases!(@$mode { map, $( $key: $value, )* });
            let actual = calc.mods(mods).calculate().unwrap();
            run(&actual, &expected, mods);
        )*
    };
    ( @Taiko {
        $map: ident,
        pp: $pp:expr,
        pp_acc: $pp_acc:expr,
        pp_difficulty: $pp_difficulty:expr,
        estimated_unstable_rate: $estimated_unstable_rate:expr,
    }) => {
        (
            TaikoPerformance::from(&$map),
            TaikoPerformanceAttributes {
                pp: $pp,
                pp_acc: $pp_acc,
                pp_difficulty: $pp_difficulty,
                estimated_unstable_rate: $estimated_unstable_rate,
                ..Default::default()
            },
        )
    };
    ( @Catch {
        $map:ident,
        pp: $pp:expr,
    }) => {
        (
            CatchPerformance::from(&$map),
            CatchPerformanceAttributes {
                pp: $pp,
                ..Default::default()
            },
        )
    };
    ( @Mania {
        $map:ident,
        pp: $pp:expr,
        pp_difficulty: $pp_difficulty:expr,
    }) => {
        (
            ManiaPerformance::from(&$map),
            ManiaPerformanceAttributes {
                pp: $pp,
                pp_difficulty: $pp_difficulty,
                ..Default::default()
            },
        )
    };
}

#[test]
fn basic_taiko() {
    test_cases! {
        Taiko: TAIKO {
            NM => {
                pp: 130.26636361095524,
                pp_acc: 96.78147528038076,
                pp_difficulty: 33.48488833057447,
                estimated_unstable_rate: Some(146.32383579722838),
            };
            HD => {
                pp: 138.19467202359527,
                pp_acc: 104.04008592640932,
                pp_difficulty: 34.15458609718596,
                estimated_unstable_rate: Some(146.32383579722838),
            };
            HR => {
                pp: 166.70246243922367,
                pp_acc: 130.199707606265,
                pp_difficulty: 36.50275483295865,
                estimated_unstable_rate: Some(120.87621218031911),
            };
            DT => {
                pp: 265.5965861527287,
                pp_acc: 173.17170928637316,
                pp_difficulty: 92.42487686635559,
                estimated_unstable_rate: Some(97.54922386481893),
            };
        }
    };
}

#[test]
fn convert_taiko() {
    #[cfg(target_os = "windows")]
    test_cases! {
        Taiko: OSU {
            NM => {
                pp: 372.4458760719575,
                pp_acc: 219.22939331130095,
                pp_difficulty: 153.2164827606566,
                estimated_unstable_rate: Some(81.74165086164194),
            };
            HD => {
                pp: 373.2119584857609,
                pp_acc: 219.22939331130095,
                pp_difficulty: 153.9825651744599,
                estimated_unstable_rate: Some(81.74165086164194),
            };
            HR => {
                pp: 452.2496503558973,
                pp_acc: 257.68276454682626,
                pp_difficulty: 194.56688580907107,
                estimated_unstable_rate: Some(70.8427640800897),
            };
            DT => {
                pp: 769.13039895928,
                pp_acc: 383.9741667379375,
                pp_difficulty: 385.1562322213426,
                estimated_unstable_rate: Some(54.494433907761305),
            };
        }
    }
}

#[test]
fn basic_catch() {
    test_cases! {
        Catch: CATCH {
            NM => { pp: 112.72215339177879 };
            HD => { pp: 135.26658407013454 };
            HD HR => { pp: 231.1954012763412 };
            DT => { pp: 245.48176596381523 };
        }
    };
}

#[test]
fn convert_catch() {
    test_cases! {
        Catch: OSU {
            NM => { pp: 232.34402311853054 };
            HD => { pp: 256.159282164472 };
            HD HR => { pp: 327.3523805137957 };
            DT => { pp: 502.8408227990554 };
        }
    };
}

#[test]
fn basic_mania() {
    test_cases! {
        Mania: MANIA {
            NM => { pp: 108.92297471705167, pp_difficulty: 108.92297471705167 };
            EZ => { pp: 54.46148735852584, pp_difficulty: 108.92297471705167 };
            DT => { pp: 224.52717042937203, pp_difficulty: 224.52717042937203 };
        }
    };
}

#[test]
fn convert_mania() {
    test_cases! {
        Mania: OSU {
            NM => { pp: 101.39189449271568, pp_difficulty: 101.39189449271568 };
            EZ => { pp: 50.69594724635784, pp_difficulty: 101.39189449271568 };
            DT => { pp: 198.46891237015896, pp_difficulty: 198.46891237015896 };
        }
    };
}

fn run<A>(actual: &A, expected: &A, mods: u32)
where
    A: AssertEq,
    for<'a> &'a A: UnwindSafe,
{
    if panic::catch_unwind(|| actual.assert_eq(expected)).is_err() {
        panic!("Mods: {mods}");
    }
}

impl AssertEq for TaikoPerformanceAttributes {
    fn assert_eq(&self, expected: &Self) {
        let Self {
            difficulty: _,
            pp,
            pp_acc,
            pp_difficulty,
            estimated_unstable_rate,
        } = self;

        assert_eq_float(*pp, expected.pp);
        assert_eq_float(*pp_acc, expected.pp_acc);
        assert_eq_float(*pp_difficulty, expected.pp_difficulty);
        assert_eq_option(*estimated_unstable_rate, expected.estimated_unstable_rate);
    }
}

impl AssertEq for CatchPerformanceAttributes {
    fn assert_eq(&self, expected: &Self) {
        let Self { difficulty: _, pp } = self;

        assert_eq_float(*pp, expected.pp);
    }
}

impl AssertEq for ManiaPerformanceAttributes {
    fn assert_eq(&self, expected: &Self) {
        let Self {
            difficulty: _,
            pp,
            pp_difficulty,
        } = self;

        assert_eq_float(*pp_difficulty, expected.pp_difficulty);
        assert_eq_float(*pp, expected.pp);
    }
}

/// Bit-exact performance-attribute parity across 18 diverse osu!standard maps
/// (lazer, full-combo SS, 0 misses, 100% acc) x 7 mod combos, against C# refs.
/// Regenerate refs: `python scripts/gen_ext_refs.py scripts/manifest.txt tests/data/ext_refs.rs`.
#[test]
fn ext_osu() {
    let mut failures = Vec::new();

    for ext in EXT_REFS {
        let map = Beatmap::from_path(ext.path).unwrap();
        let attrs = OsuPerformance::from(&map)
            .lazer(true)
            .mods(ext.mods)
            .calculate()
            .unwrap();
        for (fname, val) in ext.performance {
            let cv: Option<f64> = val.map(|s| s.parse().unwrap());
            let rv = perf_opt_val(&attrs, fname);
            match (rv, cv) {
                (None, None) => {}
                (Some(a), Some(b)) if parity(a, b) => {}
                _ => failures.push(format!(
                    "{}/{}/{}: rs={rv:?} cs={cv:?}",
                    ext.path, ext.mods, fname
                )),
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} mismatches:
{}",
        failures.len(),
        failures.join(
            "
"
        )
    );
}

/// Bit-exact performance-attribute parity for non-full-combo lazer plays
/// (o/m/miss > 0, combo < max combo, accuracy < 100%) across the same 18 maps x
/// 7 mod combos as `ext_osu`. Each case pins the exact hit-result counts; both
/// sides derive the accuracy from them, so the miss/combo/acc-dependent paths
/// (`effective_miss_count`, `combo_based_estimated_miss_count`, the aim/speed
/// miss penalties, `speed_deviation`, the accuracy pp-component and the
/// flashlight combo scaling) all run and are compared bit-exactly.
/// Regenerate refs: `python scripts/gen_ext_acc_refs.py scripts/manifest.txt tests/data/ext_acc_refs.rs`.
#[test]
fn ext_acc_osu() {
    let mut failures = Vec::new();

    for ext in EXT_ACC_REFS {
        let map = Beatmap::from_path(ext.path).unwrap();
        let attrs = OsuPerformance::from(&map)
            .lazer(true)
            .mods(ext.mods)
            .n300(ext.n300)
            .n100(ext.n100)
            .n50(ext.n50)
            .misses(ext.misses)
            .large_tick_hits(ext.large_tick_hits)
            .slider_end_hits(ext.slider_end_hits)
            .combo(ext.combo)
            .calculate()
            .unwrap();
        for (fname, val) in ext.performance {
            let cv: Option<f64> = val.map(|s| s.parse().unwrap());
            let rv = perf_opt_val(&attrs, fname);
            match (rv, cv) {
                (None, None) => {}
                (Some(a), Some(b)) if parity(a, b) => {}
                _ => failures.push(format!(
                    "{}/{}/{}: rs={rv:?} cs={cv:?}",
                    ext.path, ext.mods, fname
                )),
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} mismatches:
{}",
        failures.len(),
        failures.join(
            "
"
        )
    );
}

/// Bit-exact performance-attribute parity for mania (lazer, full-combo SS, 0
/// misses, 100% acc) across 14 diverse mania maps x 7 mod combos, against C# refs.
/// Regenerate refs: `python scripts/gen_ext_refs.py mania scripts/manifest_mania.txt tests/data/ext_refs_mania.rs`.
#[test]
fn ext_mania() {
    let mut failures = Vec::new();

    for ext in MANIA_EXT_REFS {
        let map = Beatmap::from_path(ext.path).unwrap();
        let attrs = ManiaPerformance::from(&map)
            .lazer(true)
            .mods(ext.mods)
            .calculate()
            .unwrap();
        for (fname, val) in ext.performance {
            let cv: Option<f64> = val.map(|s| s.parse().unwrap());
            let rv = match *fname {
                "pp" => Some(attrs.pp),
                "difficulty" => Some(attrs.pp_difficulty),
                _ => panic!("unknown performance field {fname}"),
            };
            match (rv, cv) {
                (None, None) => {}
                (Some(a), Some(b)) if parity(a, b) => {}
                _ => failures.push(format!(
                    "{}/{}/{}: rs={rv:?} cs={cv:?}",
                    ext.path, ext.mods, fname
                )),
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} mismatches:
{}",
        failures.len(),
        failures.join(
            "
"
        )
    );
}

/// Bit-exact performance-attribute parity (full-combo SS, 0 misses, 100% acc)
/// across 13 diverse catch maps x 7 mod combos, against C# refs.
/// Regenerate refs: `python scripts/gen_ext_refs.py catch scripts/manifest_catch.txt tests/data/ext_refs_catch.rs`.
#[test]
fn ext_catch() {
    let mut failures = Vec::new();

    for ext in CATCH_EXT_REFS {
        let map = Beatmap::from_path(ext.path).unwrap();
        let attrs = CatchPerformance::from(&map)
            .mods(ext.mods)
            .calculate()
            .unwrap();
        for (fname, val) in ext.performance {
            let cv: Option<f64> = val.map(|s| s.parse().unwrap());
            let rv = match *fname {
                "pp" => Some(attrs.pp),
                _ => panic!("unknown performance field {fname}"),
            };
            match (rv, cv) {
                (None, None) => {}
                (Some(a), Some(b)) if parity(a, b) => {}
                _ => failures.push(format!(
                    "{}/{}/{}: rs={rv:?} cs={cv:?}",
                    ext.path, ext.mods, fname
                )),
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} mismatches:
{}",
        failures.len(),
        failures.join(
            "
"
        )
    );
}

/// Map a C# JSON performance key to the Rust `OsuPerformanceAttributes` value,
/// wrapped in `Option` so `None` refs (e.g. `score_based_estimated_miss_count`)
/// can be compared uniformly.
fn perf_opt_val(attrs: &OsuPerformanceAttributes, fname: &str) -> Option<f64> {
    match fname {
        "pp" => Some(attrs.pp),
        "accuracy" => Some(attrs.pp_acc),
        "aim" => Some(attrs.pp_aim),
        "flashlight" => Some(attrs.pp_flashlight),
        "speed" => Some(attrs.pp_speed),
        "reading" => Some(attrs.pp_reading),
        "effective_miss_count" => Some(attrs.effective_miss_count),
        "speed_deviation" => attrs.speed_deviation,
        "combo_based_estimated_miss_count" => Some(attrs.combo_based_estimated_miss_count),
        "score_based_estimated_miss_count" => attrs.score_based_estimated_miss_count,
        "aim_estimated_slider_breaks" => Some(attrs.aim_estimated_slider_breaks),
        "speed_estimated_slider_breaks" => Some(attrs.speed_estimated_slider_breaks),
        _ => panic!("unknown performance field {fname}"),
    }
}
