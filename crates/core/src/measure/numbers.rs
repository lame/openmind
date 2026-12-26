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

/// How likely chance alone gives a chi-square of at least `x`, with this many free numbers.
pub fn chi_above(x: f64, free: u32) -> f64 {
    let half = x / 2.0;
    // The first two are known. Each one after that adds one part to the one two before it.
    let (mut sum, mut part, mut own) = if free % 2 == 1 {
        let part = (-half).exp() * (half / std::f64::consts::PI).sqrt() * 2.0;
        (2.0 * above(x.sqrt()), part, 1.0)
    } else {
        ((-half).exp(), (-half).exp() * half, 2.0)
    };
    while own < f64::from(free) {
        sum += part;
        own += 2.0;
        part *= x / own;
    }
    sum.min(1.0)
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
        for (x, free, wanted) in [
            (3.841_459, 1, 0.05),
            (5.991_465, 2, 0.05),
            (7.814_728, 3, 0.05),
            (9.487_729, 4, 0.05),
            (30.143_527, 19, 0.05),
            (10.827_566, 1, 0.001),
        ] {
            assert!(is_near(chi_above(x, free), wanted), "{x} {free}");
        }
        assert!(is_near(
            float(-9_007_199_254_740_991),
            -9_007_199_254_740_991.0
        ));
    }
}
