//! Whom a limit counts.

use std::net::IpAddr;

/// One household has a whole range of the newer addresses, so they count as one. An older address
/// that is written like a newer one is the same.
pub fn household(address: IpAddr) -> String {
    match address.to_canonical() {
        IpAddr::V6(address) => {
            let [one, two, three, four, ..] = address.segments();
            format!("{one:x}:{two:x}:{three:x}:{four:x}")
        }
        IpAddr::V4(address) => address.to_string(),
    }
}

/// Whoever asks for one address at a time. Whole ranges of the newer addresses are cheap, and each has
/// thousands of households, so here such a range counts as one.
pub fn range_of(address: &str) -> String {
    match address
        .parse()
        .map(|address: IpAddr| address.to_canonical())
    {
        Ok(IpAddr::V6(address)) => {
            let [one, two, three, ..] = address.segments();
            format!("{one:x}:{two:x}:{three:x}")
        }
        Ok(IpAddr::V4(address)) => address.to_string(),
        Err(_) => address.to_owned(),
    }
}

/// What is no address counts as it is written.
pub fn household_of(address: &str) -> String {
    address
        .parse()
        .map_or_else(|_| address.to_owned(), household)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_household_counts_as_one() {
        for (address, counts_as) in [
            ("192.0.2.7", "192.0.2.7"),
            ("::ffff:192.0.2.7", "192.0.2.7"),
            ("2001:db8:1:2::7", "2001:db8:1:2"),
            ("2001:db8:1:2:ffff::9", "2001:db8:1:2"),
            ("2001:db8:1:3::7", "2001:db8:1:3"),
            ("", ""),
        ] {
            assert_eq!(household_of(address), counts_as, "{address}");
        }
    }

    #[test]
    fn a_range_that_one_can_rent_counts_as_one() {
        for (address, counts_as) in [
            ("192.0.2.7", "192.0.2.7"),
            ("::ffff:192.0.2.7", "192.0.2.7"),
            ("2001:db8:1:2::7", "2001:db8:1"),
            ("2001:db8:1:ffff::7", "2001:db8:1"),
            ("2001:db8:2:2::7", "2001:db8:2"),
            ("", ""),
        ] {
            assert_eq!(range_of(address), counts_as, "{address}");
        }
    }
}
