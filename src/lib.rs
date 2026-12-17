//! Read numeric signals from CSV and sample them at an absolute time.
//!
//! The input must have a plain header and unquoted, comma-separated fields.
//! Timestamps can repeat at a jump but must never decrease.

/// One scalar measurement over time, including both sides of any jumps.
#[derive(Debug)]
pub struct Track {
    times: Vec<f64>,
    values: Vec<f64>,
}

/// How to evaluate the interval between consecutive samples.
#[derive(Clone, Copy, Debug)]
pub enum Mode {
    /// Interpolate between the surrounding measurements.
    Linear,
    /// Keep the most recent measurement until the next sample.
    Hold,
}

impl Track {
    /// Read two named columns. Header matching ignores case and outer whitespace.
    /// Empty lines are skipped. Errors in data rows include the source line number.
    pub fn from_csv(text: &str, time: &str, value: &str) -> Result<Self, String> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let header = lines.next().ok_or("missing header")?;
        let names: Vec<_> = header.split(',').map(str::trim).collect();
        let index = |name: &str| {
            let mut found = names
                .iter()
                .enumerate()
                .filter(|(_, s)| s.eq_ignore_ascii_case(name));
            match (found.next(), found.next()) {
                (Some((i, _)), None) => Ok(i),
                (None, _) => Err(format!("missing column {name}")),
                _ => Err(format!("ambiguous column {name}")),
            }
        };
        let (ti, vi) = (index(time)?, index(value)?);
        let mut track = Self {
            times: Vec::new(),
            values: Vec::new(),
        };
        for (i, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let row = i + 2;
            let fields: Vec<_> = line.split(',').map(str::trim).collect();
            if fields.len() != names.len() {
                return Err(format!("line {row}: wrong column count"));
            }
            let number = |j: usize| {
                fields[j]
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("line {row}: invalid number in {}", names[j]))
            };
            let (t, v) = (number(ti)?, number(vi)?);
            if let Some(&prev) = track.times.last() {
                if t < prev || !(t - prev).is_finite() {
                    return Err(format!("line {row}: invalid time interval"));
                }
            }
            track.times.push(t);
            track.values.push(v);
        }
        if track.times.is_empty() {
            return Err("no samples".into());
        }
        Ok(track)
    }

    /// Clamp outside the recorded interval. At a jump, return the last value
    /// with this timestamp. Just before the jump, use its first value as target.
    pub fn sample(&self, t: f64, mode: Mode) -> Option<f64> {
        Sample::at(&self.times, t, mode)?.read(&self.values)
    }
}

/// A time lookup that can be reused for all channels on the same clock.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    left: usize,
    right: usize,
    fraction: f64,
}

impl Sample {
    /// The caller validates a finite, nondecreasing clock once on import.
    pub fn at(times: &[f64], t: f64, mode: Mode) -> Option<Self> {
        if times.is_empty() || !t.is_finite() {
            return None;
        }
        let hi = times.partition_point(|&s| s <= t);
        let lo = hi.saturating_sub(1);
        if hi == 0 || hi == times.len() || t == times[lo] || matches!(mode, Mode::Hold) {
            return Some(Self {
                left: lo,
                right: lo,
                fraction: 0.0,
            });
        }
        Some(Self {
            left: lo,
            right: hi,
            fraction: (t - times[lo]) / (times[hi] - times[lo]),
        })
    }

    pub fn read(self, values: &[f64]) -> Option<f64> {
        let a = *values.get(self.left)?;
        let b = *values.get(self.right)?;
        Some((1.0 - self.fraction) * a + self.fraction * b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(csv: &str) -> Track {
        Track::from_csv(csv, "TIME", "y").unwrap()
    }

    #[test]
    fn arbitrary_order_and_irregular_spacing() {
        let a = track("\u{feff}x, y, TIME\r\n0, 3, 5\r\n1, 7, 6\r\n2, 15, 10\r\n");
        assert_eq!(a.sample(8., Mode::Linear), Some(11.));
        assert_eq!(a.sample(5.5, Mode::Linear), Some(5.));
        assert_eq!(a.sample(8., Mode::Hold), Some(7.));
        assert_eq!(a.sample(8., Mode::Linear), Some(11.));
    }

    #[test]
    fn same_time_at_three_refresh_rates() {
        let a = track("time,y\n0,5\n1,3\n2,-2");
        for fps in [25, 50, 100] {
            let frame = fps * 7 / 5;
            let y = a.sample(frame as f64 / fps as f64, Mode::Linear).unwrap();
            assert!((y - 1.).abs() < 1e-12);
        }
    }

    #[test]
    fn jump_and_endpoints() {
        let a = track("TIME,y\n0,0\n1,2\n1,8\n2,10");
        for (t, y) in [
            (-1., 0.),
            (0.5, 1.),
            (1., 8.),
            (1.5, 9.),
            (2., 10.),
            (4., 10.),
        ] {
            assert_eq!(a.sample(t, Mode::Linear), Some(y));
        }
    }

    #[test]
    fn close_times_remain_distinct() {
        let a = track("TIME,y\n1.9999999999999,3\n2,7");
        assert_eq!(a.sample(1.9999999999999, Mode::Linear), Some(3.));
        assert_eq!(a.sample(2., Mode::Linear), Some(7.));
    }

    #[test]
    fn one_sample() {
        let a = track("TIME,y\n42,3");
        assert_eq!(a.sample(0., Mode::Linear), Some(3.));
        assert_eq!(a.sample(99., Mode::Linear), Some(3.));
        assert_eq!(a.sample(f64::NAN, Mode::Linear), None);
    }

    #[test]
    fn rejects_bad_columns_and_rows() {
        for input in [
            "",
            "time,y",
            "t,y\n0,1",
            "time,y,Y\n0,1,1",
            "time,y\n0",
            "time,y\n0,NaN",
            "time,y\ninf,1",
            "time,y\n1,3\n0,1",
        ] {
            assert!(Track::from_csv(input, "TIME", "y").is_err(), "{input}");
        }
    }
}
