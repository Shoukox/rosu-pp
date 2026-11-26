use crate::{
    any::{HitResultGenerator, hitresult_generator::OsuTools},
    taiko::{InspectTaikoPerformance, Taiko, TaikoHitResults},
};

// Port of `TaikoSimulateCommand.generateHitResults` in osu-tools.
impl HitResultGenerator<Taiko> for OsuTools {
    fn generate_hitresults(inspect: InspectTaikoPerformance<'_>) -> TaikoHitResults {
        let total_result_count = inspect.total_hits();
        let count_miss = inspect.misses();
        let relevant_result_count = total_result_count - count_miss;

        let (count_great, count_good) = match (inspect.n300, inspect.n100) {
            (_, Some(count_good)) => {
                let count_good = count_good.min(relevant_result_count);

                (relevant_result_count - count_good, count_good)
            }
            (Some(count_great), None) => {
                let count_great = count_great.min(relevant_result_count);

                (count_great, relevant_result_count - count_great)
            }
            (None, None) => {
                let accuracy = inspect.acc.unwrap_or(1.0);

                // * Let Great=2, Good=1, Miss=0. The total should be this.
                let target_total =
                    (accuracy * f64::from(relevant_result_count) * 2.0).round_ties_even() as i64;

                let count_great = (target_total - i64::from(relevant_result_count))
                    .clamp(0, i64::from(relevant_result_count))
                    as u32;

                (count_great, relevant_result_count - count_great)
            }
        };

        TaikoHitResults {
            n300: count_great,
            n100: count_good,
            misses: count_miss,
        }
    }
}
