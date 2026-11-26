use crate::{
    any::{HitResultGenerator, hitresult_generator::OsuTools},
    osu::{InspectOsuPerformance, Osu, OsuHitResults},
};

// Port of `OsuSimulateCommand.generateHitResults` in osu-tools.
impl HitResultGenerator<Osu> for OsuTools {
    fn generate_hitresults(inspect: InspectOsuPerformance<'_>) -> OsuHitResults {
        let (slider_end_hits, large_tick_hits, small_tick_hits) = inspect.tick_hits();

        let total_result_count = inspect.total_hits();
        let mut count_miss = inspect.misses();

        let (count_great, count_good, count_meh) =
            if inspect.n100.is_some() || inspect.n50.is_some() {
                let count_good = inspect.n100.unwrap_or(0);
                let count_meh = inspect.n50.unwrap_or(0);
                let count_great =
                    total_result_count.saturating_sub(count_good + count_meh + count_miss);

                (count_great, count_good, count_meh)
            } else {
                let accuracy = inspect.acc.unwrap_or(1.0);

                // * Total result count excluding countMiss
                let relevant_result_count = total_result_count - count_miss;

                // * Accuracy excluding countMiss. We need that because we're trying to achieve target accuracy without touching countMiss
                // * So it's better to pretened that there were 0 misses in the 1st place
                let mut relevant_accuracy =
                    accuracy * f64::from(total_result_count) / f64::from(relevant_result_count);

                // * Clamp accuracy to account for user trying to break the algorithm by inputting impossible values
                relevant_accuracy = f64::clamp(relevant_accuracy, 0.0, 1.0);

                let relevant_result_count = f64::from(relevant_result_count);

                let (count_good, count_meh) = if relevant_accuracy >= 0.25 {
                    // * Main curve. Zero 50s if accuracy is 100%, one 50 per 9 100s if accuracy is 75% (excluding misses), 4 50s per 9 100s if accuracy is 50%
                    let ratio50_to100 = f64::powf(1.0 - (relevant_accuracy - 0.25) / 0.75, 2.0);

                    // * Derived from the formula: Accuracy = (6 * c300 + 2 * c100 + c50) / (6 * totalHits), assuming that c50 = c100 * ratio50to100
                    let count100_estimate = 6.0 * relevant_result_count * (1.0 - relevant_accuracy)
                        / (5.0 * ratio50_to100 + 4.0);

                    // * Get count50 according to c50 = c100 * ratio50to100
                    let count50_estimate = count100_estimate * ratio50_to100;

                    // * Round it to get int number of 100s
                    let count_good = count100_estimate.round_ties_even();

                    // * Get number of 50s as difference between total mistimed hits and count100
                    let count_meh =
                        (count100_estimate + count50_estimate).round_ties_even() - count_good;

                    (count_good as u32, count_meh as u32)
                } else if relevant_accuracy >= 1.0 / 6.0 {
                    // * Derived from the formula: Accuracy = (6 * c300 + 2 * c100 + c50) / (6 * totalHits), assuming that c300 = 0
                    let count100_estimate =
                        6.0 * relevant_result_count * relevant_accuracy - relevant_result_count;

                    // * We only had 100s and 50s in that scenario so rest of the hits are 50s
                    let count50_estimate = relevant_result_count - count100_estimate;

                    // * Round it to get int number of 100s
                    let count_good = count100_estimate.round_ties_even();

                    // * Get number of 50s as difference between total mistimed hits and count100
                    let count_meh =
                        (count100_estimate + count50_estimate).round_ties_even() - count_good;

                    (count_good as u32, count_meh as u32)
                } else {
                    // * Derived from the formula: Accuracy = (6 * c300 + 2 * c100 + c50) / (6 * totalHits), assuming that c300 = c100 = 0
                    let count50_estimate = 6.0 * relevant_result_count * relevant_accuracy;

                    // * Round it to get int number of 50s
                    let count_meh = count50_estimate.round_ties_even() as u32;

                    // * Fill the rest results with misses overwriting initial countMiss
                    count_miss = total_result_count.saturating_sub(count_meh);

                    // * We have 0 100s, because we can't start adding 100s again after reaching "only 50s" point
                    (0, count_meh)
                };

                // * Rest of the hits are 300s
                let count_great =
                    total_result_count.saturating_sub(count_good + count_meh + count_miss);

                (count_great, count_good, count_meh)
            };

        OsuHitResults {
            large_tick_hits,
            small_tick_hits,
            slider_end_hits,
            n300: count_great,
            n100: count_good,
            n50: count_meh,
            misses: count_miss,
        }
    }
}
