/// Apex-Omega 混合组件运行时
/// 支持 WASM 的可移植性与 Native 的高性能

pub enum ComponentKind {
    Wasm(String),   // Omega 风格：WASM 模块路径
    Native(String), // Apex 风格：Rust 原生函数名
}

pub struct SkillLoader {
    active_skills: Vec<ComponentKind>,
}

impl SkillLoader {
    pub fn new() -> Self {
        Self {
            active_skills: Vec::new(),
        }
    }

    /// 加载 Omega 风格 WASM 技能
    pub fn load_wasm_skill(&mut self, path: &str) -> Result<(), String> {
        println!("[Runtime] Loading Omega-style WASM component from: {}", path);
        // 此处对接 wasmi 或 wasmer 运行时
        self.active_skills.push(ComponentKind::Wasm(path.to_string()));
        Ok(())
    }

    /// 加载 Apex 风格 Native 技能 (高性能)
    pub fn load_native_skill(&mut self, name: &str) -> Result<(), String> {
        println!("[Runtime] Linking Apex Native skill: {}", name);
        self.active_skills.push(ComponentKind::Native(name.to_string()));
        Ok(())
    }

    /// 执行技能：自动选择最优调度
    pub fn execute_skill(&self, skill_name: &str) {
        println!("[Runtime] Dispatching skill: {}", skill_name);
        // 基因优化：优先寻找 Native 注册表
        for skill in &self.active_skills {
            if let ComponentKind::Native(name) = skill {
                if name == skill_name {
                    println!("[Runtime] FAST PATH: Executing Native skill: {}", name);
                    return;
                }
            }
        }
        // 回退至 WASM
        println!("[Runtime] SLOW PATH: Falling back to WASM for {}", skill_name);
    }
}
