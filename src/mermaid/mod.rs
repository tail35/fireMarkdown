//! Mermaid 渲染：纯 Rust（merman），LRU 缓存（源码 hash + 主题），失败降级。
//! 对应 TEST_CASES.md 的 UT-MM 系列。

use std::collections::HashMap;

/// 渲染结果
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderOutcome {
    /// 成功：SVG 字符串
    Svg(String),
    /// 失败：源码 + 原因（UI 显示源码 + 错误提示）
    Failed { source: String, reason: String },
}

/// LRU 缓存项
#[derive(Debug)]
struct CacheEntry {
    svg: String,
    last_used: u64,
}

/// LRU 缓存（容量上限）
#[derive(Debug)]
pub struct RenderCache {
    entries: HashMap<u64, CacheEntry>,
    capacity: usize,
    clock: u64,
}

impl RenderCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(capacity),
            capacity: capacity.max(1),
            clock: 0,
        }
    }

    /// FNV-1a hash：源码 + 主题 + 缩放
    pub fn cache_key(source: &str, theme: &str, scale: f32) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let data = format!("{source}\u{0}{theme}\u{0}{scale:.2}");
        for b in data.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    pub fn get(&mut self, key: u64) -> Option<String> {
        if let Some(entry) = self.entries.get_mut(&key) {
            self.clock += 1;
            entry.last_used = self.clock;
            Some(entry.svg.clone())
        } else {
            None
        }
    }

    pub fn put(&mut self, key: u64, svg: String) {
        self.clock += 1;
        if self.entries.len() >= self.capacity && !self.entries.contains_key(&key) {
            // 淘汰最久未使用
            if let Some(lru_key) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| *k)
            {
                self.entries.remove(&lru_key);
            }
        }
        self.entries.insert(
            key,
            CacheEntry {
                svg,
                last_used: self.clock,
            },
        );
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// 调用 merman 渲染为 SVG。
/// 使用默认 Renderer（默认 feature 已含 all-diagrams + svg + 布局引擎）。
pub fn render_svg(source: &str) -> Result<String, String> {
    let renderer = merman::Renderer::new();
    renderer
        .render_svg(source)
        .map(|out| out.svg().to_string())
        .map_err(|e| format!("{e}"))
}

/// 带缓存的渲染（先查缓存，未命中才调用 merman）
pub fn render_with_cache(
    cache: &mut RenderCache,
    source: &str,
    theme: &str,
    scale: f32,
) -> RenderOutcome {
    let key = RenderCache::cache_key(source, theme, scale);
    if let Some(svg) = cache.get(key) {
        return RenderOutcome::Svg(svg);
    }
    match render_svg(source) {
        Ok(svg) => {
            cache.put(key, svg.clone());
            RenderOutcome::Svg(svg)
        }
        Err(reason) => RenderOutcome::Failed {
            source: source.to_string(),
            reason,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_stable() {
        let a = RenderCache::cache_key("graph TD\n A-->B", "neutral", 1.0);
        let b = RenderCache::cache_key("graph TD\n A-->B", "neutral", 1.0);
        assert_eq!(a, b);
    }

    #[test]
    fn cache_key_varies_with_source_theme_scale() {
        let base = RenderCache::cache_key("graph TD", "neutral", 1.0);
        assert_ne!(base, RenderCache::cache_key("graph LR", "neutral", 1.0));
        assert_ne!(base, RenderCache::cache_key("graph TD", "dark", 1.0));
        assert_ne!(base, RenderCache::cache_key("graph TD", "neutral", 2.0));
    }

    #[test]
    fn cache_put_get() {
        let mut c = RenderCache::new(4);
        let k = RenderCache::cache_key("src", "t", 1.0);
        assert!(c.get(k).is_none());
        c.put(k, "<svg/>".into());
        assert_eq!(c.get(k).unwrap(), "<svg/>");
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn lru_evicts_oldest() {
        let mut c = RenderCache::new(2);
        c.put(1, "a".into());
        c.put(2, "b".into());
        let _ = c.get(1); // 1 变为最近使用
        c.put(3, "c".into()); // 淘汰 2
        assert!(c.get(1).is_some());
        assert!(c.get(2).is_none());
        assert!(c.get(3).is_some());
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn cache_clear() {
        let mut c = RenderCache::new(2);
        c.put(1, "a".into());
        c.clear();
        assert!(c.is_empty());
    }

    #[test]
    fn render_real_flowchart() {
        let svg = render_svg("graph TD\n  A[Start] --> B[End]").unwrap();
        assert!(svg.contains("svg"), "SVG output expected: {svg:.80}");
    }

    #[test]
    fn render_invalid_degrades() {
        // 用缓存包装：无效源码返回 Failed，不污染缓存
        let mut c = RenderCache::new(4);
        let outcome = render_with_cache(&mut c, "not a valid diagram @@@", "neutral", 1.0);
        match outcome {
            RenderOutcome::Failed { source, reason } => {
                assert!(source.contains("not a valid"));
                assert!(!reason.is_empty());
            }
            RenderOutcome::Svg(_) => {}
        }
        assert!(c.is_empty(), "failed render must not enter cache");
    }

    #[test]
    fn cached_render_hit() {
        let mut c = RenderCache::new(4);
        let src = "graph LR\n  X --> Y";
        let first = render_with_cache(&mut c, src, "neutral", 1.0);
        assert!(matches!(first, RenderOutcome::Svg(_)));
        assert_eq!(c.len(), 1);
        let second = render_with_cache(&mut c, src, "neutral", 1.0);
        assert_eq!(first, second);
        assert_eq!(c.len(), 1, "cache hit must not grow cache");
    }
}
