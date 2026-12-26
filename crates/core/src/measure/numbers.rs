//! The few functions of statistics that the standard library does not have.
#![expect(clippy::float_arithmetic, reason = "chances are no whole numbers")]

/// How likely a normal number is to be above `z`. Right to about one part in ten million of the
/// answer, also far out. The approximation is known as `erfcc`.
pub fn above(z: f64) -> f64 {
    let x = z.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.5 * x);
    let parts = [
        0.170_872_77,
        -0.822_152_23,
        1.488_515_87,
        -1.135_203_98,
        0.278_868_07,
        -0.186_288_06,
        0.096_784_18,
        0.374_091_96,
        1.000_023_68,
        -1.265_512_23,
    ];
    let sum = parts.iter().fold(0.0, |sum, part| sum * t + part);
    let tail = 0.5 * t * (sum - x * x).exp();
    if z >= 0.0 { tail } else { 1.0 - tail }
}

/// The `z` that a normal number is above with this chance.
pub fn z_for(chance: f64) -> f64 {
    let (mut low, mut high) = (-40.0, 40.0);
    for _ in 0..80 {
        let middle = f64::midpoint(low, high);
        if above(middle) > chance {
            low = middle;
        } else {
            high = middle;
        }
    }
    f64::midpoint(low, high)
}

/// The logarithm of the gamma function above 0. Moved up to where Stirling's series is exact enough.
pub fn ln_gamma(x: f64) -> f64 {
    let (mut x, mut moved) = (x, 0.0);
    while x < 10.0 {
        moved += x.ln();
        x += 1.0;
    }
    let around = 1.0 / (12.0 * x) - 1.0 / (360.0 * x.powi(3)) + 1.0 / (1_260.0 * x.powi(5));
    let half_ln_of_circle = 0.5 * std::f64::consts::TAU.ln();
    (x - 0.5) * x.ln() - x + half_ln_of_circle + around - moved
}

/// Exact up to 2^53, which is more than any number here.
pub fn float(number: i64) -> f64 {
    let size = number.unsigned_abs();
    let part = |bits: u64| u32::try_from(bits).map_or(0.0, f64::from);
    let size = part(size >> 32) * 4_294_967_296.0 + part(size & u64::from(u32::MAX));
    if number < 0 { -size } else { size }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_near(found: f64, wanted: f64) -> bool {
        (found / wanted - 1.0).abs() < 1e-5
    }

    /// From tables.
    #[test]
    fn they_agree_with_the_tables() {
        for (z, wanted) in [
            (0.0, 0.5),
            (1.0, 0.158_655_25),
            (1.96, 0.024_997_90),
            (-1.96, 0.975_002_1),
            (5.0, 2.866_516e-7),
        ] {
            assert!(is_near(above(z), wanted), "{z} {}", above(z));
        }
        assert!(is_near(z_for(0.025), 1.959_964));
        assert!(is_near(z_for(0.95), -1.644_854));
        for (x, wanted) in [
            (0.5, 0.572_364_943),
            (5.0, 24.0_f64.ln()),
            (100.0, 359.134_205_370),
        ] {
            assert!(is_near(ln_gamma(x), wanted), "{x} {}", ln_gamma(x));
        }
        assert!(is_near(
            float(-9_007_199_254_740_991),
            -9_007_199_254_740_991.0
        ));
    }
}
