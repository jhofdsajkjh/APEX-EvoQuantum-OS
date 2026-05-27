use std::collections::HashMap;

pub struct NumaRegion {
    pub id: u32,
    pub size: usize,
    pub used: usize,
}

/// Apex-Omega 物理内存池 (Generation 3)
/// 继承自 Engineering Artifact: AdvancedAllocator
pub struct MemoryPool {
    regions: HashMap<u32, NumaRegion>,
}

impl MemoryPool {
    pub fn new() -> Self {
        Self {
            regions: HashMap::new(),
        }
    }

    pub fn add_region(&mut self, id: u32, size: usize) {
        self.regions.insert(id, NumaRegion { id, size, used: 0 });
    }

    /// 内化算法：NUMA 亲和性分配逻辑
    pub fn allocate(&mut self, size: usize, preferred_node: u32) -> Option<u32> {
        // 1. 尝试首选节点
        if let Some(region) = self.regions.get_mut(&preferred_node) {
            if region.size - region.used >= size {
                region.used += size;
                return Some(preferred_node);
            }
        }

        // 2. 故障转移：寻找空闲最多的节点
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
