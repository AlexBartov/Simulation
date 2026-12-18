//! A free fall followed by ballistic flights between instantaneous impacts.
//! Height is the clearance between the bottom of a ball and the floor.
const GRAVITY: f64 = 9.81;
const HEIGHT: f64 = 10.0;

fn contacts(restitution: f64) -> Vec<f64> {
    let fall = (2.0 * HEIGHT / GRAVITY).sqrt();
    let mut hits = vec![fall];
    let mut flight = 2.0 * fall * restitution;
    // Stop at contact once the next apex would be below one centimetre.
    while GRAVITY * flight * flight / 8.0 >= 0.01 {
        hits.push(hits.last().unwrap() + flight);
        flight *= restitution;
    }
    hits
}

fn height(t: f64, hits: &[f64]) -> f64 {
    let next = hits.partition_point(|&hit| hit <= t);
    if next == 0 {
        return (HEIGHT - 0.5 * GRAVITY * t * t).max(0.0);
    }
    if next == hits.len() {
        return 0.0;
    }
    0.5 * GRAVITY * (t - hits[next - 1]) * (hits[next] - t)
}

pub fn recording() -> Vec<Vec<f64>> {
    let blue = contacts(0.60);
    let orange = contacts(0.75);
    let end = blue.last().unwrap().max(*orange.last().unwrap());
    let mut times: Vec<_> = (0..(end * 120.0).ceil() as usize)
        .map(|i| i as f64 / 120.0)
        .collect();
    // Include every collision exactly. Linear interpolation must never bridge
    // the two sides of an impact and turn it into a bounce above the floor.
    times.extend_from_slice(&blue);
    times.extend_from_slice(&orange);
    times.sort_by(f64::total_cmp);
    times.dedup();
    let left = times.iter().map(|&t| height(t, &blue)).collect();
    let right = times.iter().map(|&t| height(t, &orange)).collect();
    vec![times, left, right]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Example;

    #[test]
    fn balls_hit_the_floor_and_lose_energy() {
        let mut p = Example::TwoBalls.open().unwrap();
        assert_eq!(p.time, 0.0);
        assert_eq!(p.positions()[&1].y, 10.0);
        assert_eq!(p.positions()[&2].y, 10.0);
        assert!(p.times().windows(2).all(|pair| pair[0] < pair[1]));
        for (id, e) in [(1, 0.60), (2, 0.75)] {
            let hits = contacts(e);
            for &t in &hits {
                assert!(p.times().binary_search_by(|v| v.total_cmp(&t)).is_ok());
                p.time = t;
                assert_eq!(p.positions()[&id].y, 0.0);
            }
            p.time = (hits[0] + hits[1]) / 2.0;
            assert!((p.positions()[&id].y as f64 - HEIGHT * e * e).abs() < 0.001);
            p.time = p.range().1;
            assert_eq!(p.positions()[&id].y, 0.0);
        }
    }
}
