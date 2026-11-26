use crate::{
    any::{HitResultGenerator, hitresult_generator::OsuTools},
    catch::{Catch, CatchHitResults, performance::inspect::InspectCatchPerformance},
};

// Port of `CatchSimulateCommand.generateHitResults` in osu-tools.
impl HitResultGenerator<Catch> for OsuTools {
    fn generate_hitresults(inspect: InspectCatchPerformance<'_>) -> CatchHitResults {
        let attrs = inspect.attrs;

        let max_combo = attrs.n_fruits + attrs.n_droplets;
        let max_tiny_droplets = attrs.n_tiny_droplets;
        let max_droplets = attrs.n_droplets;
        let max_fruits = attrs.n_fruits;

        let count_miss = inspect.misses();

        // * Either given or max value minus misses
        let count_droplets = inspect.droplets.map_or_else(
            || max_droplets.saturating_sub(count_miss),
            |n| n.min(max_droplets),
        );

        // * Max value minus whatever misses are left. Negative if impossible missCount
        let fruit_misses = count_miss.saturating_sub(max_droplets - count_droplets);
        let count_fruits = max_fruits.saturating_sub(fruit_misses);

        let count_tiny_droplets = match inspect.tiny_droplets {
            Some(n) => n.min(max_tiny_droplets),
            None => {
                let accuracy = inspect.acc.unwrap_or(1.0);

                // * Either given or the max amount of "hit" hit objects with respect to accuracy minus the already calculated fruits and drops.
                let relevant_result_count = max_combo + max_tiny_droplets - count_miss;
                let hits = (accuracy * f64::from(relevant_result_count)).round_ties_even() as i64;

                (hits - i64::from(count_fruits) - i64::from(count_droplets))
                    .clamp(0, i64::from(max_tiny_droplets)) as u32
            }
        };

        // * Whatever droplets are left
        let count_tiny_misses = max_tiny_droplets - count_tiny_droplets;

        CatchHitResults {
            fruits: count_fruits,
            droplets: count_droplets,
            tiny_droplets: count_tiny_droplets,
            tiny_droplet_misses: count_tiny_misses,
            misses: count_miss,
        }
    }
}
