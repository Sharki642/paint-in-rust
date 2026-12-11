//! Kubische Bézier-Kurve → Linienzug.

pub type P = (f32, f32);

pub fn cubic_point(p0: P, p1: P, p2: P, p3: P, t: f32) -> P {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

/// Zerlegt die Kurve in so viele Stücke, dass jedes höchstens ~2 px lang ist.
pub fn flatten(p0: P, p1: P, p2: P, p3: P) -> Vec<P> {
    let dist = |a: P, b: P| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    // Länge des Kontrollpolygons ist eine obere Schranke für die Kurvenlänge
    let len = dist(p0, p1) + dist(p1, p2) + dist(p2, p3);
    let n = ((len / 2.0).ceil() as usize).clamp(1, 2000);
    (0..=n).map(|i| cubic_point(p0, p1, p2, p3, i as f32 / n as f32)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints() {
        let pts = flatten((0.0, 0.0), (10.0, 20.0), (30.0, 20.0), (40.0, 0.0));
        assert_eq!(pts[0], (0.0, 0.0));
        assert_eq!(*pts.last().unwrap(), (40.0, 0.0));
        assert!(pts.len() > 10);
    }
}
