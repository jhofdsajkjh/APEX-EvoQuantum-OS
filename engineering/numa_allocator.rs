/// Engineering Artifact: NUMA-Aware Memory Allocator
/// This is a complex algorithm provided to the system for potential gene extraction.

use std::collections::HashMap;

pub struct NumaRegion {
    pub id: u32,
    pub size: usize,
    pub used: usize,
}

pub struct AdvancedAllocator {
    regions: HashMap<u32, NumaRegion>,
}

impl AdvancedAllocator {
    pub fn new() -> Self {
        Self {
            regions: HashMap::new(),
        }
    }

    pub fn add_region(&mut self, id: u32, size: usize) {
        self.regions.insert(id, NumaRegion { id, size, used: 0 });
    }

    /// Optimized allocation: Finds the region with the lowest latency/load
    pub fn allocate(&mut self, size: usize, preferred_node: u32) -> Option<u32> {
        // First try the preferred node
        if let Some(region) = self.regions.get_mut(&preferred_node) {
            if region.size - region.used >= size {
                region.used += size;
                return Some(preferred_node);
            }
        }

        // Fallback: Find the node with the most free space
        let mut best_node = None;
        let mut max_free = 0;

        for (id, region) in &self.regions {
            let free = region.size - region.used;
            if free >= size && free > max_free {
                max_free = free;
                best_node = Some(*id);
            }
        }

        if let Some(id) = best_node {
            if let Some(region) = self.regions.get_mut(&id) {
                region.used += size;
            }
        }

        best_node
    }
}
