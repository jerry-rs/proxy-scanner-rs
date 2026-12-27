use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use walkdir::WalkDir;

const IGNORED_WEB_ENTRIES: &[&str] = &[
    "node_modules",
    ".svelte-kit",
    "build",
    "data",
    ".DS_Store",
    ".vscode",
    "README.md",
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=SKIP_WEB_BUILD");
    println!("cargo::rerun-if-env-changed=FORCE_WEB_BUILD");
    println!("cargo::rerun-if-env-changed=BUN");

    let manifest_dir = PathBuf::from(
        env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 环境变量缺失"),
    );
    let web_dir = manifest_dir.join("web");
    let build_dir = web_dir.join("build");

    let force_rebuild = matches!(
        env::var("FORCE_WEB_BUILD").ok().as_deref(),
        Some("1" | "true" | "TRUE")
    );
    let skip_build = matches!(
        env::var("SKIP_WEB_BUILD").ok().as_deref(),
        Some("1" | "true" | "TRUE")
    );

    if force_rebuild {
        // 指向不存在的路径以强制每次构建都重新编译前端（配合 Docker BuildKit 缓存挂载）
        println!("cargo::rerun-if-changed=__force_web_build__");
    } else if !skip_build {
        watch_web_sources(&web_dir);
    }

    if skip_build {
        assert!(
            build_dir.is_dir(),
            "已设置 SKIP_WEB_BUILD，但前端构建产物目录不存在: {}",
            build_dir.display()
        );
        return;
    }

    assert!(web_dir.is_dir(), "未找到前端目录: {}", web_dir.display());

    let bun = find_bun().unwrap_or_else(|| {
        panic!(
            "未找到 `bun` 可执行文件，请先安装 Bun (https://bun.sh) 或通过 BUN 环境变量指定路径"
        )
    });

    // 若缺少 node_modules，先自动安装前端依赖
    if !web_dir.join("node_modules").is_dir() {
        run_bun(&bun, &web_dir, &["install", "--frozen-lockfile"]);
    }

    // 编译前端静态产物到 web/build，供 rust-embed 嵌入二进制
    run_bun(&bun, &web_dir, &["run", "build"]);

    assert!(
        build_dir.join("index.html").is_file(),
        "前端编译完成但未生成入口文件: {}",
        build_dir.join("index.html").display()
    );
}

fn watch_web_sources(web_dir: &Path) {
    if !web_dir.is_dir() {
        return;
    }

    let walker = WalkDir::new(web_dir)
        .min_depth(1)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            let name = entry.file_name().to_str();
            if entry.depth() == 1 {
                name.is_none_or(|n| !IGNORED_WEB_ENTRIES.contains(&n))
            } else {
                name != Some(".DS_Store")
            }
        });

    for entry in walker {
        let entry = entry
            .unwrap_or_else(|err| panic!("遍历前端目录 {} 失败: {err}", web_dir.display()));
        println!("cargo::rerun-if-changed={}", entry.path().display());
    }
}

fn find_bun() -> Option<PathBuf> {
    if let Ok(custom) = env::var("BUN") {
        let path = PathBuf::from(custom.trim());
        if !path.as_os_str().is_empty() {
            return Some(path);
        }
    }

    let bin_name = if cfg!(windows) { "bun.exe" } else { "bun" };

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let home_dir = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    let fallback = home_dir.join(".bun").join("bin").join(bin_name);
    if fallback.is_file() {
        return Some(fallback);
    }

    None
}

fn run_bun(bun: &Path, workdir: &Path, args: &[&str]) {
    let mut cmd = Command::new(bun);
    cmd.args(args).current_dir(workdir);

    // 确保 bun 所在目录位于 PATH 最前，避免 package.json scripts 内的 `bun` 调用找不到可执行文件
    if let Some(bun_dir) = bun.parent() {
        let mut paths = vec![bun_dir.to_path_buf()];
        if let Some(existing) = env::var_os("PATH") {
            paths.extend(env::split_paths(&existing));
        }
        if let Ok(joined) = env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }

    let output = cmd.output().unwrap_or_else(|err| {
        panic!(
            "执行 `{} {}` 失败（目录: {}）: {err}",
            bun.display(),
            args.join(" "),
            workdir.display()
        )
    });

    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!(
            "前端命令 `{} {}` 执行失败（退出码: {:?}）\n--- stdout ---\n{}\n--- stderr ---\n{}",
            bun.display(),
            args.join(" "),
            output.status.code(),
            stdout,
            stderr
        );
    }
}
