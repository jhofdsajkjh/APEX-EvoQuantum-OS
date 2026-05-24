//! APEX Evolution Rust Core
//! 基因提取 + GitHub API + 并行扫描
//! 性能目标: 比 Python 快 10x+，内存 < 1/3

use anyhow::{anyhow, Result};
use chrono::Utc;
use rayon::prelude::*;
use regex::Regex;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ─────────────────────────────────────────────
// 数据结构
// ─────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gene {
    pub id: String,
    pub name: String,
    pub category: String,
    pub function: String,
    pub source: String,
    pub priority: String,
    pub learned: bool,
    pub level: String,
    pub context: String,
    pub extracted_at: String,
}

pub struct GeneBank {
    genes: Vec<Gene>,
    existing_names: HashSet<String>,
    next_id: u32,
}

impl GeneBank {
    fn new() -> Self {
        Self { genes: Vec::new(), existing_names: HashSet::new(), next_id: 1 }
    }

    fn load(path: &PathBuf) -> Self {
        if !path.exists() { return Self::new(); }
        match fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str::<Vec<Gene>>(&content) {
                Ok(genes) => {
                    let names: HashSet<String> = genes.iter().map(|g| g.name.clone()).collect();
                    let max_id = genes.iter().filter_map(|g| g.id.strip_prefix("gene_")).filter_map(|id| id.parse::<u32>().ok()).max().unwrap_or(0);
                    Self { genes, existing_names: names, next_id: max_id + 1 }
                }
                _ => Self::new(),
            },
            _ => Self::new(),
        }
    }

    fn add(&mut self, name: String, source: String, context: String) {
        if self.existing_names.contains(&name) { return; }
        self.existing_names.insert(name.clone());
        let id = format!("gene_{:03}", self.next_id);
        self.next_id += 1;
        self.genes.push(Gene {
            id, name, category: "code_gene".into(), function: source.clone(), source,
            priority: "P1".into(), learned: false, level: "theory".into(), context,
            extracted_at: Utc::now().to_rfc3339(),
        });
    }

    fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        let json = serde_json::to_string_pretty(&self.genes)?;
        fs::write(path, json)?;
        Ok(())
    }
}

// ─────────────────────────────────────────────
// GitHub API Client
// ─────────────────────────────────────────────

pub struct GithubClient {
    client: Client,
    headers: std::collections::HashMap<String, String>,
}

impl GithubClient {
    pub fn new(token: Option<String>) -> Result<Self> {
        let client = Client::builder().timeout(Duration::from_secs(15)).build()?;
        let mut h = std::collections::HashMap::new();
        h.insert("Accept".into(), "application/vnd.github+json".into());
        h.insert("User-Agent".into(), "Apex-Evolution-Rust/v0.1".into());
        if let Some(t) = token { h.insert("Authorization".into(), format!("Bearer {}", t)); }
        Ok(Self { client, headers: h })
    }

    fn get<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        let mut req = self.client.get(url);
        for (k, v) in &self.headers { req = req.header(k.as_str(), v.as_str()); }
        let resp = req.send()?;
        if !resp.status().is_success() { return Err(anyhow!("HTTP {}", resp.status())); }
        Ok(resp.json()?)
    }

    fn list_repo_files(&self, repo: &str, path: &str, depth: u8) -> Vec<(String, String)> {
        let url = if path.is_empty() { format!("https://api.github.com/repos/{}/contents", repo) }
                  else { format!("https://api.github.com/repos/{}/contents/{}", repo, path) };

        #[derive(Deserialize)]
        struct Item { name: String, #[serde(rename = "type")] typ: String, path: String, download_url: Option<String> }

        let items: Vec<Item> = match self.get(&url) { Ok(v) => v, Err(_) => vec![] };
        let mut files = vec![];
        let mut dirs = vec![];

        for item in items {
            if item.name.starts_with('.') { continue; }
            if item.typ == "file" {
                if item.name.ends_with(".py") || item.name.ends_with(".rs") || item.name.ends_with(".cu") {
                    if let Some(dl) = item.download_url { files.push((item.path, dl)); }
                }
            } else if item.typ == "dir" && depth < 2 {
                dirs.push((item.path, depth + 1));
            }
        }
        for (d, dd) in dirs.into_iter().take(3) { files.extend(self.list_repo_files(repo, &d, dd)); }
        files.truncate(15);
        files
    }

    fn download_file(&self, url: &str) -> Result<String> {
        let mut req = self.client.get(url);
        for (k, v) in &self.headers { req = req.header(k.as_str(), v.as_str()); }
        Ok(req.send()?.text()?)
    }
}

// ─────────────────────────────────────────────
// 基因提取引擎
// ─────────────────────────────────────────────

pub struct GeneExtractor {
    patterns: Vec<(Regex, &'static str)>,
}

impl GeneExtractor {
    pub fn new() -> Self {
        let rules = [
            (r"(?i)\bquantize\b", "模型量化"), (r"(?i)\bflash[_\s]?attention\b", "Flash Attention"),
            (r"(?i)\bpaged[_\s]?attention\b", "PagedAttention"), (r"(?i)\bkv[_\s]?cache\b", "KV Cache管理"),
            (r"(?i)\bcontinuous[_\s]?batching\b", "连续批处理"), (r"(?i)\bspeculative\b", "投机解码"),
            (r"(?i)\brag\b", "检索增强生成"), (r"(?i)\blora\b", "LoRA微调"),
            (r"(?i)\bmoe\b", "混合专家模型(MoE)"), (r"(?i)\bm(?:ulti)?[_\s]?head[_\s]?latent\b", "多头潜在注意力(MLA)"),
            (r"(?i)\btool[_\s]?call(?:ing)?\b", "工具调用接口"), (r"(?i)\breasoning[_\s]?loop\b", "自主推理环"),
        ];
        let patterns = rules.iter().filter_map(|(r, name)| Regex::new(r).ok().map(|re| (re, *name))).collect();
        Self { patterns }
    }

    pub fn extract(&self, content: &str, repo: &str, fpath: &str, existing: &Mutex<HashSet<String>>) -> Vec<(String, String, String)> {
        let lines: Vec<&str> = content.lines().collect();
        let mut found = vec![];
        for (i, line) in lines.iter().enumerate() {
            for (re, name) in &self.patterns {
                if re.is_match(line) {
                    let mut guard = existing.lock().unwrap();
                    if guard.contains(*name) { continue; }
                    guard.insert((*name).to_string());
                    drop(guard);
                    let ctx = lines[if i >= 2 { i - 2 } else { 0 }..(i + 3).min(lines.len())].join("\n");
                    found.push(((*name).to_string(), format!("github:{}/{}", repo, fpath), ctx.chars().take(200).collect()));
                }
            }
        }
        found
    }
}

// ─────────────────────────────────────────────
// 并行扫描
// ─────────────────────────────────────────────

pub struct RepoScanner {
    github: GithubClient,
    extractor: GeneExtractor,
    existing: Mutex<HashSet<String>>,
    gene_bank: Mutex<GeneBank>,
}

impl RepoScanner {
    pub fn new(token: Option<String>) -> Result<Self> {
        let github = GithubClient::new(token)?;
        let extractor = GeneExtractor::new();
        let path = dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\Users\\Administrator")).join("ApexSpiral").join("evolution-core").join("gene_bank.json");
        let gene_bank = GeneBank::load(&path);
        let mut existing = HashSet::new();
        for g in &gene_bank.genes { existing.insert(g.name.clone()); }
        Ok(Self { github, extractor, existing: Mutex::new(existing), gene_bank: Mutex::new(gene_bank) })
    }

    pub fn scan_repo(&self, repo: &str) {
        println!("[scan] {}", repo);
        let files = self.github.list_repo_files(repo, "", 0);
        files.par_iter().for_each(|(fpath, dl_url)| {
            if let Ok(content) = self.github.download_file(dl_url) {
                let new = self.extractor.extract(&content, repo, fpath, &self.existing);
                for (name, source, ctx) in new {
                    self.gene_bank.lock().unwrap().add(name, source, ctx);
                }
            }
        });
    }

    pub fn save(&self) -> Result<()> {
        let path = dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\Users\\Administrator")).join("ApexSpiral").join("evolution-core").join("gene_bank.json");
        self.gene_bank.lock().unwrap().save(&path)
    }
}

fn main() -> Result<()> {
    let start = Instant::now();
    let scanner = RepoScanner::new(None)?;
    let repos = vec![
        "vllm-project/vllm", "deepseek-ai/DeepSeek-V3", "meta-llama/llama",
        "triton-lang/triton", "flashinfer-ai/flashinfer", "llamafactory/llamafactory",
        "microsoft/DeepSpeed", "QwenLM/Qwen", "milvus-io/milvus", "langchain-ai/langchain",
    ];
    println!("[APEX Rust Core] Starting scan of {} repos...\n", repos.len());
    repos.par_iter().for_each(|r| scanner.scan_repo(r));
    scanner.save()?;
    println!("\n✅ Done in {:.2}s. Total genes: {}", start.elapsed().as_secs_f64(), scanner.gene_bank.lock().unwrap().genes.len());
    Ok(())
}