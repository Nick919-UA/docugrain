use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Serialize;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const GS_BUNDLE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/gs-bundle.zip"));
const GS_CACHE_VERSION: &str = "gs-10.08.1";

static JOB_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Serialize)]
struct InitialFilePayload {
    name: String,
    mime: String,
    data_base64: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CompressResult {
    output_path: String,
    output_name: String,
    original_size: u64,
    compressed_size: u64,
    kept_original: bool,
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "document.pdf".to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_compressed_name(original_name: &str) -> String {
    let safe = sanitize_filename(original_name);
    let base = if safe.to_ascii_lowercase().ends_with(".pdf") {
        safe
    } else {
        format!("{safe}.pdf")
    };
    if base.starts_with("Opt-") {
        base
    } else {
        format!("Opt-{base}")
    }
}

fn ensure_ghostscript(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let base_dir = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("DocuGrain"));
    let gs_dir = base_dir.join(GS_CACHE_VERSION);
    let gs_exe = gs_dir.join("gswin64c.exe");
    let gs_dll = gs_dir.join("gsdll64.dll");

    if gs_exe.is_file() && gs_dll.is_file() {
        return Ok(gs_exe);
    }

    if !GS_BUNDLE.is_empty() {
        std::fs::create_dir_all(&gs_dir)
            .map_err(|e| format!("Failed to create Ghostscript cache dir: {e}"))?;

        let cursor = Cursor::new(GS_BUNDLE);
        let mut archive = zip::ZipArchive::new(cursor)
            .map_err(|e| format!("Failed to open embedded Ghostscript bundle: {e}"))?;

        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("Failed to read Ghostscript bundle entry: {e}"))?;
            let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = gs_dir.join(enclosed);
            if file.is_dir() {
                std::fs::create_dir_all(&out_path)
                    .map_err(|e| format!("Failed to create dir {}: {e}", out_path.display()))?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed to create parent dir: {e}"))?;
                }
                let mut out_file = std::fs::File::create(&out_path)
                    .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
                std::io::copy(&mut file, &mut out_file)
                    .map_err(|e| format!("Failed to extract {}: {e}", out_path.display()))?;
            }
        }

        if gs_exe.is_file() {
            return Ok(gs_exe);
        }
    }

    // Fallback: check system Ghostscript installation on Windows/Unix
    #[cfg(windows)]
    {
        if let Ok(program_files) = std::env::var("ProgramFiles") {
            let gs_root = PathBuf::from(program_files).join("gs");
            if let Ok(entries) = std::fs::read_dir(gs_root) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("bin").join("gswin64c.exe");
                    if candidate.is_file() {
                        return Ok(candidate);
                    }
                }
            }
        }
        return Ok(PathBuf::from("gswin64c.exe"));
    }

    #[cfg(not(windows))]
    {
        Ok(PathBuf::from("gs"))
    }
}

fn compressed_temp_root() -> PathBuf {
    std::env::temp_dir().join("DocuGrain-Compressed")
}

fn wipe_all_compressed_temp() {
    let root = compressed_temp_root();
    if root.exists() {
        let _ = std::fs::remove_dir_all(&root);
    }
}

fn unique_work_dir() -> Result<PathBuf, String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = JOB_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = compressed_temp_root().join(format!("{ts}-{seq}"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create temp folder: {e}"))?;
    Ok(dir)
}

fn run_ghostscript_compress(
    gs_bin: &Path,
    input_path: &Path,
    output_path: &Path,
    preset: &str,
) -> Result<(), String> {
    let (color_dpi, gray_dpi, mono_dpi, jpeg_q, pdf_setting) = match preset {
        "gentle" => ("220", "220", "300", "88", "/prepress"),
        "strong" => ("110", "110", "180", "60", "/screen"),
        _ => ("150", "150", "250", "78", "/ebook"),
    };

    let mut cmd = Command::new(gs_bin);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .args([
            "-sDEVICE=pdfwrite",
            "-dCompatibilityLevel=1.5",
            &format!("-dPDFSETTINGS={pdf_setting}"),
            "-dNOPAUSE",
            "-dQUIET",
            "-dBATCH",
            "-dSAFER",
            "-dAutoRotatePages=/None",
            "-dColorConversionStrategy=/LeaveColorUnchanged",
            "-dDetectDuplicateImages=true",
            "-dCompressFonts=true",
            "-dSubsetFonts=true",
            "-dDownsampleColorImages=true",
            "-dColorImageDownsampleType=/Bicubic",
            &format!("-dColorImageResolution={color_dpi}"),
            "-dColorImageDownsampleThreshold=1.1",
            "-dDownsampleGrayImages=true",
            "-dGrayImageDownsampleType=/Bicubic",
            &format!("-dGrayImageResolution={gray_dpi}"),
            "-dGrayImageDownsampleThreshold=1.1",
            "-dDownsampleMonoImages=true",
            "-dMonoImageDownsampleType=/Subsample",
            &format!("-dMonoImageResolution={mono_dpi}"),
            "-dAutoFilterColorImages=false",
            "-dColorImageFilter=/DCTEncode",
            "-dAutoFilterGrayImages=false",
            "-dGrayImageFilter=/DCTEncode",
            &format!("-dJPEGQ={jpeg_q}"),
            &format!("-sOutputFile={}", output_path.display()),
            &input_path.display().to_string(),
        ])
        .output()
        .map_err(|e| format!("Failed to launch Ghostscript: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "Ghostscript exited with {}: {} {}",
            output.status,
            stderr.trim(),
            stdout.trim()
        ));
    }

    Ok(())
}

#[tauri::command]
async fn compress_pdf_bytes(
    app: tauri::AppHandle,
    filename: String,
    data_base64: String,
    preset: String,
) -> Result<CompressResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let gs_bin = ensure_ghostscript(&app)?;
        let raw_bytes = BASE64
            .decode(data_base64.as_bytes())
            .map_err(|e| format!("Failed to decode PDF bytes: {e}"))?;

        let original_size = raw_bytes.len() as u64;
        let work_dir = unique_work_dir()?;
        let input_path = work_dir.join("input.pdf");
        let output_name = build_compressed_name(&filename);
        let output_path = work_dir.join(&output_name);

        std::fs::write(&input_path, &raw_bytes)
            .map_err(|e| format!("Failed to write temp input PDF: {e}"))?;

        let gs_res = run_ghostscript_compress(&gs_bin, &input_path, &output_path, &preset);

        // Remove temp input file right after compression
        let _ = std::fs::remove_file(&input_path);
        gs_res?;

        let out_meta = std::fs::metadata(&output_path)
            .map_err(|e| format!("Compressed PDF missing: {e}"))?;
        let mut compressed_size = out_meta.len();
        let mut kept_original = false;

        // Safety guard: never return a larger file than the original
        if compressed_size == 0 || compressed_size >= original_size {
            std::fs::write(&output_path, &raw_bytes)
                .map_err(|e| format!("Failed to restore original PDF: {e}"))?;
            compressed_size = original_size;
            kept_original = true;
        }

        Ok(CompressResult {
            output_path: output_path.to_string_lossy().to_string(),
            output_name,
            original_size,
            compressed_size,
            kept_original,
        })
    })
    .await
    .map_err(|e| format!("Compression worker failed: {e}"))?
}

#[tauri::command]
async fn drag_files_out(
    app: tauri::AppHandle,
    window: tauri::Window,
    paths: Vec<String>,
) -> Result<(), String> {
    let files: Vec<PathBuf> = paths
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect();
    if files.is_empty() {
        return Err("No compressed files available to drag".into());
    }

    let icon = drag::Image::Raw(include_bytes!("../icons/32x32.png").to_vec());
    let (tx, rx) = std::sync::mpsc::channel();

    app.run_on_main_thread(move || {
        let res = drag::start_drag(
            &window,
            drag::DragItem::Files(files),
            icon,
            |_result, _pos| {},
            drag::Options {
                skip_animatation_on_cancel_or_failure: false,
                mode: drag::DragMode::Copy,
            },
        )
        .map_err(|e| format!("Native drag failed: {e}"));
        let _ = tx.send(res);
    })
    .map_err(|e| format!("Failed to dispatch drag to main thread: {e}"))?;

    rx.recv()
        .map_err(|e| format!("Drag completion channel failed: {e}"))?
}

#[tauri::command]
async fn save_existing_file(
    app: tauri::AppHandle,
    source_path: String,
    suggested_name: String,
) -> Result<bool, String> {
    let src = PathBuf::from(&source_path);
    if !src.is_file() {
        return Err("Compressed file no longer exists".into());
    }

    let chosen = app
        .dialog()
        .file()
        .set_file_name(&suggested_name)
        .add_filter("PDF Document", &["pdf"])
        .blocking_save_file();

    let Some(file_path) = chosen else {
        return Ok(false);
    };

    let dest = file_path
        .into_path()
        .map_err(|e| format!("Invalid save path: {e}"))?;

    std::fs::copy(&src, &dest).map_err(|e| format!("Failed to save file: {e}"))?;
    Ok(true)
}

fn copy_unique_to_dir(src: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    if !src.is_file() {
        return Err("Compressed file no longer exists".into());
    }
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to access target folder: {e}"))?;

    let fname = src
        .file_name()
        .ok_or_else(|| "Invalid source filename".to_string())?;
    let mut target = dest_dir.join(fname);
    if target.exists() {
        let stem = src
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Opt-document");
        let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("pdf");
        for n in 2..=999 {
            let candidate = dest_dir.join(format!("{stem} ({n}).{ext}"));
            if !candidate.exists() {
                target = candidate;
                break;
            }
        }
    }
    std::fs::copy(src, &target)
        .map_err(|e| format!("Failed to save {}: {e}", target.display()))?;
    Ok(target)
}

#[tauri::command]
fn get_default_downloads_dir(app: tauri::AppHandle) -> Option<String> {
    app.path()
        .download_dir()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn pick_folder_dialog(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let chosen = app.dialog().file().blocking_pick_folder();
    let Some(folder) = chosen else {
        return Ok(None);
    };
    let path = folder
        .into_path()
        .map_err(|e| format!("Invalid folder path: {e}"))?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
async fn copy_files_to_dir(
    paths: Vec<String>,
    dest_dir: String,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let target_dir = PathBuf::from(&dest_dir);
        let mut saved_paths = Vec::new();
        for raw in paths {
            let src = PathBuf::from(&raw);
            if !src.is_file() {
                continue;
            }
            let saved = copy_unique_to_dir(&src, &target_dir)?;
            saved_paths.push(saved.to_string_lossy().to_string());
        }
        Ok(saved_paths)
    })
    .await
    .map_err(|e| format!("Save worker failed: {e}"))?
}

#[tauri::command]
async fn save_files_to_folder(
    app: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<u32, String> {
    let chosen = app.dialog().file().blocking_pick_folder();
    let Some(folder_path) = chosen else {
        return Ok(0);
    };
    let dest_dir = folder_path
        .into_path()
        .map_err(|e| format!("Invalid folder path: {e}"))?;

    let mut count = 0u32;
    for raw in paths {
        let src = PathBuf::from(&raw);
        if !src.is_file() {
            continue;
        }
        copy_unique_to_dir(&src, &dest_dir)?;
        count += 1;
    }
    Ok(count)
}

#[tauri::command]
fn cleanup_temp_files(paths: Vec<String>) {
    let root = compressed_temp_root();
    let Ok(canon_root) = std::fs::canonicalize(&root) else {
        return;
    };
    for raw in paths {
        let p = PathBuf::from(&raw);
        let Ok(canon_p) = std::fs::canonicalize(&p) else {
            continue;
        };
        if !canon_p.starts_with(&canon_root) || canon_p == canon_root {
            continue;
        }
        let _ = std::fs::remove_file(&canon_p);
        if let Some(parent) = canon_p.parent() {
            if parent != canon_root && parent.starts_with(&canon_root) {
                let _ = std::fs::remove_dir_all(parent);
            }
        }
    }
    // Remove root folder too if it's now empty
    if let Ok(mut entries) = std::fs::read_dir(&canon_root) {
        if entries.next().is_none() {
            let _ = std::fs::remove_dir(&canon_root);
        }
    }
}

#[tauri::command]
fn cleanup_all_temp() {
    wipe_all_compressed_temp();
}

#[tauri::command]
fn reveal_in_explorer(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("File not found".into());
    }
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", p.display()))
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn save_file_dialog(
    app: tauri::AppHandle,
    filename: String,
    filter_name: String,
    extension: String,
    data_base64: String,
) -> Result<bool, String> {
    let ext_ref = extension.as_str();
    let chosen = app
        .dialog()
        .file()
        .set_file_name(&filename)
        .add_filter(&filter_name, &[ext_ref])
        .blocking_save_file();

    let Some(file_path) = chosen else {
        return Ok(false);
    };

    let path = file_path
        .into_path()
        .map_err(|e| format!("Invalid save path: {e}"))?;

    let bytes = BASE64
        .decode(data_base64.as_bytes())
        .map_err(|e| format!("Base64 decode failed: {e}"))?;

    std::fs::write(&path, &bytes).map_err(|e| format!("Failed to write file: {e}"))?;
    Ok(true)
}

#[tauri::command]
fn get_initial_file() -> Option<InitialFilePayload> {
    let allowed = ["pdf", "png", "jpg", "jpeg", "webp"];
    for arg in std::env::args().skip(1) {
        if arg.starts_with('-') {
            continue;
        }
        let path = PathBuf::from(&arg);
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !allowed.contains(&ext.as_str()) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document.pdf")
                .to_string();
            let mime = match ext.as_str() {
                "pdf" => "application/pdf",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                _ => "application/octet-stream",
            }
            .to_string();
            return Some(InitialFilePayload {
                name,
                mime,
                data_base64: BASE64.encode(bytes),
            });
        }
    }
    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Clean any leftover compressed temp files from previous crashed sessions
    wipe_all_compressed_temp();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            save_file_dialog,
            get_initial_file,
            compress_pdf_bytes,
            drag_files_out,
            save_existing_file,
            save_files_to_folder,
            get_default_downloads_dir,
            pick_folder_dialog,
            copy_files_to_dir,
            reveal_in_explorer,
            cleanup_temp_files,
            cleanup_all_temp
        ])
        .build(tauri::generate_context!())
        .expect("error while building DocuGrain")
        .run(|_app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                wipe_all_compressed_temp();
            }
        });
}
