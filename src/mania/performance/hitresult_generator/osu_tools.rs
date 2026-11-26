use crate::{
    any::{HitResultGenerator, hitresult_generator::OsuTools},
    mania::{InspectManiaPerformance, Mania, ManiaHitResults},
};

// Port of `ManiaSimulateCommand.generateHitResults` in osu-tools.
impl HitResultGenerator<Mania> for OsuTools {
    fn generate_hitresults(inspect: InspectManiaPerformance<'_>) -> ManiaHitResults {
        // * One judgement per normal note. Two judgements per hold note (head + tail).
        let total_hits = inspect.total_hits();
        let count_miss = inspect.misses();

        if inspect.n50.is_some()
            || inspect.n100.is_some()
            || inspect.n200.is_some()
            || inspect.n300.is_some()
        {
            let n300 = inspect.n300.unwrap_or(0);
            let n200 = inspect.n200.unwrap_or(0);
            let n100 = inspect.n100.unwrap_or(0);
            let n50 = inspect.n50.unwrap_or(0);

            return ManiaHitResults {
                n320: total_hits.saturating_sub(count_miss + n50 + n100 + n200 + n300),
                n300,
                n200,
                n100,
                n50,
                misses: count_miss,
            };
        }

        let accuracy = inspect.acc.unwrap_or(1.0);
        let perfect_value: i64 = if inspect.is_classic() { 60 } else { 61 };

        // * Let Great = 60, Good = 40, Ok = 20, Meh = 10, Miss = 0, Perfect = 61 or 60 depending on CL. The total should be this.
        let target_total =
            (accuracy * f64::from(total_hits) * perfect_value as f64).round_ties_even() as i64;

        // * Start by assuming every non miss is a meh
        // * This is how much increase is needed by the rest
        let mut remaining_hits = i64::from(total_hits - count_miss);
        let mut delta = i64::max(target_total - (10 * remaining_hits), 0);

        // * Each perfect increases total by 50 (CL) or 51 (no CL) (perfect - meh = 50 or 51)
        let perfects = i64::min(delta / (perfect_value - 10), remaining_hits);
        delta -= perfects * (perfect_value - 10);
        remaining_hits -= perfects;

        // * Each great increases total by 50 (great - meh = 50)
        let greats = i64::min(delta / 50, remaining_hits);
        delta -= greats * 50;
        remaining_hits -= greats;

        // * Each good increases total by 30 (good - meh = 30)
        let goods = i64::min(delta / 30, remaining_hits);
        delta -= goods * 30;
        remaining_hits -= goods;

        // * Each ok increases total by 10 (ok - meh = 10)
        let oks = i64::min(delta / 10, remaining_hits);
        remaining_hits -= oks;

        // * Everything else is a meh, as initially assumed
        let mehs = remaining_hits;

        ManiaHitResults {
            n320: perfects as u32,
            n300: greats as u32,
            n200: goods as u32,
            n100: oks as u32,
            n50: mehs as u32,
            misses: count_miss,
        }
    }
}
