//! Bounded metric history with O(1) push and cheap statistics.

use crate::metric::MetricId;
use std::collections::{HashMap, HashSet, VecDeque};

/// One bounded ring of values.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    values: VecDeque<f64>,
    capacity: usize,
}

impl Series {
    /// Empty series with a capacity (at least 2).
    pub fn new(capacity: usize) -> Self {
        Series {
            values: VecDeque::new(),
            capacity: capacity.max(2),
        }
    }

    /// Push a finite value (non-finite values are ignored, never fabricated).
    pub fn push(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        if self.values.len() >= self.capacity {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    /// Latest value.
    pub fn latest(&self) -> Option<f64> {
        self.values.back().copied()
    }

    /// Oldest value.
    pub fn oldest(&self) -> Option<f64> {
        self.values.front().copied()
    }

    /// Number of points.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// No points.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Values oldest first.
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        self.values.iter().copied()
    }

    /// Values as a contiguous slice-friendly vector.
    pub fn to_vec(&self) -> Vec<f64> {
        self.values.iter().copied().collect()
    }

    /// Minimum.
    pub fn min(&self) -> Option<f64> {
        self.values.iter().copied().reduce(f64::min)
    }

    /// Maximum.
    pub fn max(&self) -> Option<f64> {
        self.values.iter().copied().reduce(f64::max)
    }

    /// Arithmetic mean.
    pub fn average(&self) -> Option<f64> {
        if self.values.is_empty() {
            None
        } else {
            Some(self.values.iter().sum::<f64>() / self.values.len() as f64)
        }
    }

    /// Remove all points.
    pub fn clear(&mut self) {
        self.values.clear();
    }
}

/// History for many metrics.
#[derive(Debug, Clone)]
pub struct MetricHistory {
    capacity: usize,
    series: HashMap<MetricId, Series>,
}

impl MetricHistory {
    /// Empty history with a per-series capacity.
    pub fn new(capacity: usize) -> Self {
        MetricHistory {
            capacity: capacity.max(2),
            series: HashMap::new(),
        }
    }

    /// Push an optional value: `None` records nothing.
    pub fn push(&mut self, id: MetricId, value: Option<f64>) {
        let Some(value) = value else { return };
        self.series
            .entry(id)
            .or_insert_with(|| Series::new(self.capacity))
            .push(value);
    }

    /// Series for a metric.
    pub fn series(&self, id: &MetricId) -> Option<&Series> {
        self.series.get(id)
    }

    /// Values for a metric.
    pub fn values(&self, id: &MetricId) -> Vec<f64> {
        self.series.get(id).map(Series::to_vec).unwrap_or_default()
    }

    /// Number of tracked metrics.
    pub fn len(&self) -> usize {
        self.series.len()
    }

    /// No tracked metrics.
    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    /// Per-series capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Drop series that are no longer referenced to bound memory use.
    pub fn prune(&mut self, keep: &HashSet<MetricId>) {
        self.series.retain(|id, _| keep.contains(id));
    }

    /// Clear everything.
    pub fn clear(&mut self) {
        self.series.clear();
    }

    /// Total number of stored points.
    pub fn point_count(&self) -> usize {
        self.series.values().map(Series::len).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_evicts_oldest() {
        let mut s = Series::new(3);
        for v in [1.0, 2.0, 3.0, 4.0] {
            s.push(v);
        }
        assert_eq!(s.len(), 3);
        assert_eq!(s.oldest(), Some(2.0));
        assert_eq!(s.latest(), Some(4.0));
        assert_eq!(s.to_vec(), vec![2.0, 3.0, 4.0]);
    }

    #[test]
    fn stats() {
        let mut s = Series::new(10);
        for v in [2.0, 4.0, 6.0] {
            s.push(v);
        }
        assert_eq!(s.min(), Some(2.0));
        assert_eq!(s.max(), Some(6.0));
        assert_eq!(s.average(), Some(4.0));
        assert_eq!(Series::new(10).average(), None);
    }

    #[test]
    fn non_finite_values_are_ignored() {
        let mut s = Series::new(4);
        s.push(1.0);
        s.push(f64::NAN);
        s.push(f64::INFINITY);
        assert_eq!(s.to_vec(), vec![1.0]);
    }

    #[test]
    fn history_tracks_metrics_and_prunes() {
        let mut h = MetricHistory::new(4);
        let cpu = MetricId::cpu_usage();
        let mem = MetricId::memory("used");
        h.push(cpu.clone(), Some(10.0));
        h.push(cpu.clone(), None);
        h.push(mem.clone(), Some(20.0));
        assert_eq!(h.len(), 2);
        assert_eq!(h.values(&cpu), vec![10.0]);
        assert_eq!(h.point_count(), 2);
        let mut keep = HashSet::new();
        keep.insert(cpu.clone());
        h.prune(&keep);
        assert_eq!(h.len(), 1);
        assert!(h.series(&mem).is_none());
        h.clear();
        assert!(h.is_empty());
    }
}
