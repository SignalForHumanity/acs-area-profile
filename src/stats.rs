//! Census Bureau approximation formulas for derived ACS estimates.
//!
//! References: ACS General Handbook (2020), chapter 8, "Calculating Measures
//! of Error for Derived Estimates", and the ACS Accuracy of the Data worked
//! examples. All margins of error (MOE) are at the 90 % confidence level, as
//! published by the Bureau.

/// Z value for the 90 % confidence level used by the ACS.
pub const Z90: f64 = 1.645;

/// One published estimate and its margin of error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Component {
    pub estimate: f64,
    pub moe: f64,
}

/// An estimate with its approximated margin of error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub value: f64,
    pub moe: f64,
}

/// Sum (or difference) of components. `signs` holds +1.0 or -1.0 for each
/// component and only affects the estimate; the MOE of a sum or difference
/// is the root of the sum of squared MOEs.
///
/// Zero-estimate rule (ACS Handbook ch. 8): when several of the component
/// estimates are zero, only the largest MOE among the zero estimates is
/// included, so that many empty cells do not inflate the MOE.
pub fn aggregate(parts: &[(Component, f64)]) -> Estimate {
    let mut value = 0.0;
    let mut sq = 0.0;
    let mut max_zero_moe: f64 = 0.0;
    for (c, sign) in parts {
        value += c.estimate * sign;
        if c.estimate == 0.0 {
            max_zero_moe = max_zero_moe.max(c.moe);
        } else {
            sq += c.moe * c.moe;
        }
    }
    sq += max_zero_moe * max_zero_moe;
    Estimate {
        value,
        moe: sq.sqrt(),
    }
}

/// Proportion `num / den` where the numerator is a subset of the
/// denominator. Returns `None` when the denominator is zero.
///
/// MOE(p) = sqrt(MOE_num^2 - p^2 * MOE_den^2) / den. When the value under
/// the root is negative, the Bureau says to use the ratio formula instead:
/// MOE(r) = sqrt(MOE_num^2 + r^2 * MOE_den^2) / den.
pub fn proportion(num: Estimate, den: Estimate) -> Option<Estimate> {
    if den.value <= 0.0 {
        return None;
    }
    let p = num.value / den.value;
    let radicand = num.moe * num.moe - p * p * den.moe * den.moe;
    let moe = if radicand < 0.0 {
        (num.moe * num.moe + p * p * den.moe * den.moe).sqrt() / den.value
    } else {
        radicand.sqrt() / den.value
    };
    Some(Estimate { value: p, moe })
}

/// Coefficient of variation in percent: standard error / estimate.
/// `None` when the estimate is zero.
pub fn cv_percent(e: Estimate) -> Option<f64> {
    if e.value == 0.0 {
        None
    } else {
        Some(e.moe / Z90 / e.value.abs() * 100.0)
    }
}

/// Plain-language reliability label, using the thresholds Esri publishes
/// for ACS estimates: CV under 12 % high, 12-40 % medium, over 40 % low.
pub fn reliability(cv: Option<f64>) -> &'static str {
    match cv {
        None => "n/a",
        Some(c) if c < 12.0 => "high",
        Some(c) if c <= 40.0 => "medium",
        Some(_) => "low",
    }
}

/// Result of interpolating a median from a binned distribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Median {
    Value(f64),
    /// The median falls in the open-ended top bin; only its lower bound is known.
    AtLeast(f64),
    NoData,
}

/// Median by linear interpolation within the bin that holds the middle
/// observation. `lower_bounds[i]` is the lower edge of bin `i`; the upper
/// edge is the next lower bound, and the last bin is open-ended.
pub fn interpolated_median(lower_bounds: &[f64], counts: &[f64]) -> Median {
    assert_eq!(lower_bounds.len(), counts.len());
    let total: f64 = counts.iter().sum();
    if total <= 0.0 {
        return Median::NoData;
    }
    let half = total / 2.0;
    let mut cum = 0.0;
    for (i, &c) in counts.iter().enumerate() {
        if c > 0.0 && cum + c >= half {
            if i + 1 == counts.len() {
                return Median::AtLeast(lower_bounds[i]);
            }
            let lo = lower_bounds[i];
            let hi = lower_bounds[i + 1];
            return Median::Value(lo + (half - cum) / c * (hi - lo));
        }
        cum += c;
    }
    Median::NoData
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(estimate: f64, moe: f64) -> (Component, f64) {
        (Component { estimate, moe }, 1.0)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn sum_is_root_sum_of_squares() {
        let e = aggregate(&[c(100.0, 30.0), c(200.0, 40.0)]);
        assert_eq!(e.value, 300.0);
        assert!(close(e.moe, 50.0));
    }

    #[test]
    fn difference_uses_same_moe_formula() {
        let e = aggregate(&[
            c(500.0, 30.0),
            (
                Component {
                    estimate: 100.0,
                    moe: 40.0,
                },
                -1.0,
            ),
        ]);
        assert_eq!(e.value, 400.0);
        assert!(close(e.moe, 50.0));
    }

    #[test]
    fn zero_estimates_contribute_only_largest_moe() {
        // Three zero cells with MOEs 11, 17 and 14: only 17 counts.
        let e = aggregate(&[c(120.0, 24.0), c(0.0, 11.0), c(0.0, 17.0), c(0.0, 14.0)]);
        assert_eq!(e.value, 120.0);
        assert!(close(e.moe, (24.0f64 * 24.0 + 17.0 * 17.0).sqrt()));
    }

    #[test]
    fn all_zero_gives_largest_moe() {
        let e = aggregate(&[c(0.0, 11.0), c(0.0, 17.0)]);
        assert_eq!(e.value, 0.0);
        assert!(close(e.moe, 17.0));
    }

    #[test]
    fn proportion_formula() {
        // p = 0.25; sqrt(40^2 - 0.0625 * 60^2) / 400 = sqrt(1375) / 400
        let p = proportion(
            Estimate {
                value: 100.0,
                moe: 40.0,
            },
            Estimate {
                value: 400.0,
                moe: 60.0,
            },
        )
        .unwrap();
        assert!(close(p.value, 0.25));
        assert!(close(p.moe, 1375f64.sqrt() / 400.0));
    }

    #[test]
    fn proportion_falls_back_to_ratio_formula() {
        // p = 0.9; 10^2 - 0.81 * 100^2 < 0, so use the + form.
        let p = proportion(
            Estimate {
                value: 900.0,
                moe: 10.0,
            },
            Estimate {
                value: 1000.0,
                moe: 100.0,
            },
        )
        .unwrap();
        assert!(close(p.moe, (100.0f64 + 0.81 * 10000.0).sqrt() / 1000.0));
    }

    #[test]
    fn proportion_of_zero_denominator_is_none() {
        let z = Estimate {
            value: 0.0,
            moe: 5.0,
        };
        assert!(proportion(z, z).is_none());
    }

    #[test]
    fn cv_and_labels() {
        let e = Estimate {
            value: 1000.0,
            moe: 164.5,
        };
        let cv = cv_percent(e).unwrap();
        assert!(close(cv, 10.0));
        assert_eq!(reliability(Some(cv)), "high");
        assert_eq!(reliability(Some(12.0)), "medium");
        assert_eq!(reliability(Some(40.0)), "medium");
        assert_eq!(reliability(Some(40.1)), "low");
        assert_eq!(
            reliability(cv_percent(Estimate {
                value: 0.0,
                moe: 3.0
            })),
            "n/a"
        );
    }

    #[test]
    fn median_interpolates_within_bin() {
        // 100 households: 30 in [0,10k), 40 in [10k,20k), 30 in 20k+.
        // Half = 50, 20 into the second bin of 40 -> 10k + 0.5 * 10k.
        let m = interpolated_median(&[0.0, 10_000.0, 20_000.0], &[30.0, 40.0, 30.0]);
        assert_eq!(m, Median::Value(15_000.0));
    }

    #[test]
    fn median_in_open_top_bin() {
        let m = interpolated_median(&[0.0, 10_000.0, 20_000.0], &[10.0, 10.0, 80.0]);
        assert_eq!(m, Median::AtLeast(20_000.0));
    }

    #[test]
    fn median_skips_empty_bins_and_handles_no_data() {
        let m = interpolated_median(&[0.0, 10.0, 20.0, 30.0], &[50.0, 0.0, 50.0, 0.0]);
        assert_eq!(m, Median::Value(10.0));
        assert_eq!(
            interpolated_median(&[0.0, 10.0], &[0.0, 0.0]),
            Median::NoData
        );
    }
}
