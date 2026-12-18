//! The collector settings built into an executable, as Scala Native's `GarbageCollectorConfig`
//! builds them: defaults of the environment variables the collector reads when the program starts.

use crate::R;

/// The smallest maximum heap the collector starts with: `MIN_HEAP_SIZE` of Scala Native's
/// `gc/immix_commix/Constants.h`.
const MIN_MAX_HEAP_SIZE: u64 = 1 << 20;

/// The collector settings of the `--gc-*` options.
#[derive(clap::Args)]
pub struct GcOptions {
    /// The initial heap size when GC_INITIAL_HEAP_SIZE is unset: bytes, or a number with the
    /// suffix K, M or G.
    #[arg(long, value_name = "SIZE", value_parser = parse_size)]
    gc_initial_heap_size: Option<u64>,
    /// The maximum heap size when GC_MAXIMUM_HEAP_SIZE is unset, at least 1M: bytes, or a number
    /// with the suffix K, M or G.
    #[arg(long, value_name = "SIZE", value_parser = parse_size)]
    gc_max_heap_size: Option<u64>,
    /// The fraction of the run time collections may take before the heap grows, when
    /// GC_TIME_RATIO is unset; between 0 and 1.
    #[arg(long, value_name = "RATIO", value_parser = parse_ratio)]
    gc_time_ratio: Option<f64>,
    /// The fraction of the heap above which a free heap stops growing, when GC_MAX_FREE_RATIO is
    /// unset; between 0 and 1.
    #[arg(long, value_name = "RATIO", value_parser = parse_ratio)]
    gc_max_free_ratio: Option<f64>,
}

impl GcOptions {
    /// Determines the C compiler's `-D` options that build the settings into the executable
    /// (`c/gc_config.c`). Refuses a maximum heap size below 1M or below the initial one, as
    /// Scala Native's build does.
    pub fn defines(&self) -> R<Vec<String>> {
        if let Some(max) = self.gc_max_heap_size {
            if max < MIN_MAX_HEAP_SIZE {
                return Err(format!("--gc-max-heap-size {max} is less than the minimum of 1M"));
            }
            if let Some(initial) = self.gc_initial_heap_size.filter(|&initial| initial > max) {
                return Err(format!(
                    "--gc-initial-heap-size {initial} is greater than --gc-max-heap-size {max}"
                ));
            }
        }

        let sizes =
            [("INITIAL_HEAP_SIZE", self.gc_initial_heap_size), ("MAX_HEAP_SIZE", self.gc_max_heap_size)];
        let ratios = [("TIME_RATIO", self.gc_time_ratio), ("MAX_FREE_RATIO", self.gc_max_free_ratio)];
        let sizes =
            sizes.into_iter().filter_map(|(name, size)| Some(format!("-DSCIVOLO_GC_{name}={}ULL", size?)));
        let ratios =
            ratios.into_iter().filter_map(|(name, ratio)| Some(format!("-DSCIVOLO_GC_{name}={}", ratio?)));
        Ok(sizes.chain(ratios).collect())
    }
}

/// Parses a size as the collector parses its environment variables: digits with an optional
/// suffix K, M or G in either case.
fn parse_size(text: &str) -> R<u64> {
    let invalid = || format!("{text} is not a size: digits with an optional suffix K, M or G");
    let (digits, shift) = match text.char_indices().last().ok_or_else(invalid)? {
        (at, 'k' | 'K') => (&text[..at], 10),
        (at, 'm' | 'M') => (&text[..at], 20),
        (at, 'g' | 'G') => (&text[..at], 30),
        _ => (text, 0),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    let number: u64 = digits.parse().map_err(|_| invalid())?;
    number.checked_mul(1 << shift).ok_or_else(invalid)
}

/// Parses a fraction between 0 and 1.
fn parse_ratio(text: &str) -> R<f64> {
    match text.parse::<f64>() {
        Ok(ratio) if (0.0..=1.0).contains(&ratio) => Ok(ratio),
        _ => Err(format!("{text} is not a number between 0 and 1")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_parse_as_the_collector_parses_them() {
        assert_eq!(parse_size("4096"), Ok(4096));
        assert_eq!(parse_size("64k"), Ok(64 << 10));
        assert_eq!(parse_size("1G"), Ok(1 << 30));
        for invalid in ["", "M", "-1", "1.5M", "1MB", " 1", "99999999999999999999G"] {
            assert!(parse_size(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn settings_become_defines_and_inconsistent_sizes_are_refused() {
        let options = |initial, max, ratio| GcOptions {
            gc_initial_heap_size: initial,
            gc_max_heap_size: max,
            gc_time_ratio: ratio,
            gc_max_free_ratio: None,
        };
        let defines = options(Some(1 << 20), Some(1 << 30), Some(0.1)).defines().unwrap();
        let expected = [
            "-DSCIVOLO_GC_INITIAL_HEAP_SIZE=1048576ULL",
            "-DSCIVOLO_GC_MAX_HEAP_SIZE=1073741824ULL",
            "-DSCIVOLO_GC_TIME_RATIO=0.1",
        ];
        assert_eq!(defines, expected);
        assert!(options(None, Some(1 << 19), None).defines().is_err());
        assert!(options(Some(2 << 20), Some(1 << 20), None).defines().is_err());
        assert!(parse_ratio("1.5").is_err() && parse_ratio("NaN").is_err());
    }
}
