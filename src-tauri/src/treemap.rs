use crate::models::TreemapNode;
use crate::storage::{dir_size_full, path_size};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;

pub fn build_treemap(
    root: &str,
    max_children: usize,
    max_depth: usize,
) -> Result<TreemapNode, String> {
    let path = PathBuf::from(root);
    if !path.exists() {
        return Err(format!("Path does not exist: {root}"));
    }
    // Fast path: Direct NTFS $MFT index (< 2 ms when warm!)
    if let Some(drive) = crate::mft::extract_drive_letter(root) {
        if let Some(idx) = crate::mft::get_or_build(drive, None) {
            if let Some(node) = idx.build_treemap_node(root, max_children, max_depth) {
                return Ok(node);
            }
        }
    }
    Ok(build_node(&path, max_children, max_depth, 0))
}

fn build_node(path: &Path, max_children: usize, max_depth: usize, depth: usize) -> TreemapNode {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    let is_dir = path.is_dir();

    if !is_dir || depth >= max_depth {
        let size = if is_dir {
            let denied = AtomicU64::new(0);
            dir_size_full(path, &denied)
        } else {
            fs::metadata(path).map(|m| m.len()).unwrap_or(0)
        };
        return TreemapNode {
            name,
            path: path.to_string_lossy().to_string(),
            size_bytes: size,
            is_dir,
            children: vec![],
        };
    }

    #[cfg(windows)]
    let mut children: Vec<TreemapNode> = match crate::storage::list_dir_fast(path) {
        Ok(list) => list
            .into_par_iter()
            .filter(|c| !c.is_reparse)
            .map(|c| {
                if !c.is_dir {
                    TreemapNode {
                        name: c.name,
                        path: c.path.to_string_lossy().to_string(),
                        size_bytes: c.size,
                        is_dir: false,
                        children: vec![],
                    }
                } else {
                    build_node(&c.path, max_children, max_depth, depth + 1)
                }
            })
            .collect(),
        Err(_) => vec![],
    };

    #[cfg(not(windows))]
    let mut children: Vec<TreemapNode> = fs::read_dir(path)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .par_iter()
        .map(|p| build_node(p, max_children, max_depth, depth + 1))
        .collect();

    children.sort_unstable_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    let total_all: u64 = children.iter().map(|c| c.size_bytes).sum();
    children.truncate(max_children.max(1));

    let size_bytes = if total_all > 0 {
        total_all
    } else {
        path_size(&path.to_string_lossy())
    };

    TreemapNode {
        name,
        path: path.to_string_lossy().to_string(),
        size_bytes,
        is_dir: true,
        children,
    }
}
