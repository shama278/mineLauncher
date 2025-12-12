// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use serde::{Deserialize, Serialize};
use std::io::Write;
use tauri::{Emitter, Window};

// Глобальное хранилище для PID процесса Minecraft
static MINECRAFT_PID: Mutex<Option<u32>> = Mutex::new(None);

// Структура для хранения настроек лаунчера
#[derive(Debug, Serialize, Deserialize, Clone)]
struct LauncherSettings {
    username: String,
    version: String,
    settings: GameSettingsData,
    #[serde(default)]
    custom_server_mode: bool, // Флаг для режима кастомного сервера
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct GameSettingsData {
    memory: u64,
    width: u64,
    height: u64,
    fullscreen: bool,
}

// Структура для кастомной версии
#[derive(Debug, Serialize, Deserialize, Clone)]
struct CustomVersion {
    id: String,
    name: String,
    download_url: Option<String>, // Основная ссылка для скачивания версии (архив или готовый пакет)
    core_url: String, // URL для скачивания ядра (jar файл) - используется если download_url не указан
    version_json_url: Option<String>, // Опциональный URL для version.json
    libraries_url: Option<String>, // Опциональный URL для библиотек
    mods_url: Option<String>, // Опциональный URL для модов
    plugins_url: Option<String>, // Опциональный URL для плагинов
    main_class: String, // Главный класс для запуска
    release_time: String,
}

fn get_launcher_config_path() -> PathBuf {
    let minecraft_dir = get_minecraft_dir();
    minecraft_dir.join("launcher_config.json")
}

fn get_custom_versions_path() -> PathBuf {
    let minecraft_dir = get_minecraft_dir();
    minecraft_dir.join("custom_versions.json")
}

#[tauri::command]
fn get_total_memory() -> u64 {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("wmic")
            .args(&["computersystem", "get", "TotalPhysicalMemory", "/value"])
            .output()
        {
            if let Ok(output_str) = String::from_utf8(output.stdout) {
                for line in output_str.lines() {
                    if line.starts_with("TotalPhysicalMemory=") {
                        if let Some(memory_str) = line.split('=').nth(1) {
                            if let Ok(memory_bytes) = memory_str.trim().parse::<u64>() {
                                // Конвертируем байты в мегабайты
                                return memory_bytes / (1024 * 1024);
                            }
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::fs;
        if let Ok(contents) = fs::read_to_string("/proc/meminfo") {
            for line in contents.lines() {
                if line.starts_with("MemTotal:") {
                    if let Some(mem_str) = line.split_whitespace().nth(1) {
                        if let Ok(mem_kb) = mem_str.parse::<u64>() {
                            // Конвертируем килобайты в мегабайты
                            return mem_kb / 1024;
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("sysctl")
            .arg("-n")
            .arg("hw.memsize")
            .output()
        {
            if let Ok(output_str) = String::from_utf8(output.stdout) {
                if let Ok(memory_bytes) = output_str.trim().parse::<u64>() {
                    // Конвертируем байты в мегабайты
                    return memory_bytes / (1024 * 1024);
                }
            }
        }
    }

    // Возвращаем значение по умолчанию, если не удалось определить
    8192
}

fn get_minecraft_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let mut path = PathBuf::from(appdata);
            path.push(".minecraft");
            return path;
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let mut path = PathBuf::from(home);
            path.push(".minecraft");
            return path;
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let mut path = PathBuf::from(home);
            path.push("Library");
            path.push("Application Support");
            path.push("minecraft");
            return path;
        }
    }

    PathBuf::from(".minecraft")
}

#[tauri::command]
fn get_minecraft_path() -> String {
    get_minecraft_dir().to_string_lossy().to_string()
}

#[tauri::command]
fn ensure_minecraft_dir() -> Result<String, String> {
    let minecraft_dir = get_minecraft_dir();

    // Создаем основную папку .minecraft
    if let Err(e) = fs::create_dir_all(&minecraft_dir) {
        return Err(format!("Не удалось создать папку .minecraft: {}", e));
    }

    // Создаем папку versions если её нет
    let versions_dir = minecraft_dir.join("versions");
    if let Err(e) = fs::create_dir_all(&versions_dir) {
        return Err(format!("Не удалось создать папку versions: {}", e));
    }

    // Создаем папку assets если её нет
    let assets_dir = minecraft_dir.join("assets");
    if let Err(e) = fs::create_dir_all(&assets_dir) {
        return Err(format!("Не удалось создать папку assets: {}", e));
    }

    Ok(minecraft_dir.to_string_lossy().to_string())
}

#[tauri::command]
fn get_installed_versions() -> Result<Vec<String>, String> {
    let minecraft_dir = get_minecraft_dir();
    let versions_dir = minecraft_dir.join("versions");

    // Если папки не существует, возвращаем пустой список
    if !versions_dir.exists() {
        return Ok(vec![]);
    }

    let mut installed_versions = Vec::new();

    if let Ok(entries) = fs::read_dir(&versions_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // Проверяем, есть ли в папке файл {version}.json
                if let Some(version_name) = path.file_name() {
                    if let Some(version_str) = version_name.to_str() {
                        let json_file = path.join(format!("{}.json", version_str));
                        if json_file.exists() {
                            installed_versions.push(version_str.to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(installed_versions)
}

#[tauri::command]
fn check_version_installed(version: String) -> bool {
    let minecraft_dir = get_minecraft_dir();
    let version_dir = minecraft_dir.join("versions").join(&version);
    let json_file = version_dir.join(format!("{}.json", version));
    json_file.exists()
}

fn find_java() -> Option<String> {
    // Проверяем JAVA_HOME
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        let java_exe = PathBuf::from(java_home).join("bin").join("java");
        #[cfg(target_os = "windows")]
        {
            let java_exe = java_exe.with_extension("exe");
            if java_exe.exists() {
                return Some(java_exe.to_string_lossy().to_string());
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if java_exe.exists() {
                return Some(java_exe.to_string_lossy().to_string());
            }
        }
    }

    // Проверяем java в PATH
    if Command::new("java")
        .arg("-version")
        .output()
        .is_ok()
    {
        return Some("java".to_string());
    }

    None
}

fn generate_uuid_from_username(username: &str) -> String {
    // Генерируем UUID v3 на основе username для офлайн-режима
    let mut hasher = DefaultHasher::new();
    username.hash(&mut hasher);
    let hash = hasher.finish();

    // Форматируем как UUID (8-4-4-4-12)
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        hash & 0xffffffff,
        (hash >> 32) & 0xffff,
        ((hash >> 48) & 0x0fff) | 0x3000, // версия 3
        ((hash >> 60) & 0x3fff) | 0x8000, // вариант
        hash & 0xffffffffffff)
}

// Скачивание файла по URL с отслеживанием прогресса
fn download_file(url: &str, path: &PathBuf, window: Option<&Window>, file_name: &str) -> Result<(), String> {
    // Создаем родительские директории если нужно
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать директорию: {}", e))?;
    }

    let client = reqwest::blocking::Client::new();
    let response = client.get(url)
        .send()
        .map_err(|e| format!("Ошибка при запросе {}: {}", url, e))?;

    if !response.status().is_success() {
        return Err(format!("HTTP ошибка {} при скачивании {}", response.status(), url));
    }

    let total_size = response.content_length().unwrap_or(0);
    let bytes = response.bytes()
        .map_err(|e| format!("Ошибка чтения данных: {}", e))?;

    let total_bytes = bytes.len() as u64;
    let mut file = fs::File::create(path)
        .map_err(|e| format!("Не удалось создать файл {}: {}", path.display(), e))?;

    // Записываем файл по частям для отслеживания прогресса
    let chunk_size = 8192; // 8KB
    let mut downloaded: u64 = 0;

    for chunk in bytes.chunks(chunk_size) {
        file.write_all(chunk)
            .map_err(|e| format!("Ошибка записи файла {}: {}", path.display(), e))?;

        downloaded += chunk.len() as u64;

        // Отправляем событие прогресса
        if let Some(win) = window {
            let progress = if total_size > 0 {
                (downloaded as f64 / total_size as f64 * 100.0) as u32
            } else if total_bytes > 0 {
                (downloaded as f64 / total_bytes as f64 * 100.0) as u32
            } else {
                0
            };

            let _ = win.emit("download-progress", serde_json::json!({
                "file": file_name,
                "progress": progress,
                "downloaded": downloaded,
                "total": if total_size > 0 { total_size } else { total_bytes }
            }));
        }
    }

    Ok(())
}

// Получение URL для версии из manifest
fn get_version_url(version_id: &str) -> Result<String, String> {
    let manifest_url = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

    let response = reqwest::blocking::get(manifest_url)
        .map_err(|e| format!("Ошибка при получении manifest: {}", e))?;

    let text = response.text()
        .map_err(|e| format!("Ошибка чтения ответа: {}", e))?;

    let manifest: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Ошибка парсинга manifest: {}", e))?;

    if let Some(versions) = manifest["versions"].as_array() {
        for version in versions {
            if let Some(id) = version["id"].as_str() {
                if id == version_id {
                    if let Some(url) = version["url"].as_str() {
                        return Ok(url.to_string());
                    }
                }
            }
        }
    }

    Err(format!("Версия {} не найдена в manifest", version_id))
}

// Проверка режима кастомного сервера
fn is_custom_server_mode() -> bool {
    let config_path = get_launcher_config_path();
    if let Ok(json_str) = fs::read_to_string(&config_path) {
        if let Ok(settings) = serde_json::from_str::<LauncherSettings>(&json_str) {
            return settings.custom_server_mode;
        }
    }
    false
}

// Загрузка кастомных версий
fn load_custom_versions() -> Result<Vec<CustomVersion>, String> {
    let custom_versions_path = get_custom_versions_path();

    if !custom_versions_path.exists() {
        return Ok(vec![]);
    }

    let json_str = fs::read_to_string(&custom_versions_path)
        .map_err(|e| format!("Не удалось прочитать кастомные версии: {}", e))?;

    let versions: Vec<CustomVersion> = serde_json::from_str(&json_str)
        .map_err(|e| format!("Не удалось распарсить кастомные версии: {}", e))?;

    Ok(versions)
}

// Сохранение кастомных версий
fn save_custom_versions(versions: &[CustomVersion]) -> Result<(), String> {
    let custom_versions_path = get_custom_versions_path();

    // Создаем родительские директории если нужно
    if let Some(parent) = custom_versions_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать директорию: {}", e))?;
    }

    let json = serde_json::to_string_pretty(versions)
        .map_err(|e| format!("Не удалось сериализовать кастомные версии: {}", e))?;

    fs::write(&custom_versions_path, json)
        .map_err(|e| format!("Не удалось сохранить кастомные версии: {}", e))?;

    Ok(())
}

// Получение списка доступных версий (официальные или кастомные)
#[tauri::command]
fn get_available_versions() -> Result<Vec<Value>, String> {
    // Проверяем режим кастомного сервера
    if is_custom_server_mode() {
        let custom_versions = load_custom_versions()?;
        let mut result = Vec::new();

        for version in custom_versions {
            result.push(serde_json::json!({
                "id": version.id,
                "type": "custom",
                "releaseTime": version.release_time,
                "time": version.release_time,
                "name": version.name
            }));
        }

        return Ok(result);
    }

    // Обычный режим - загружаем из официального репозитория
    let manifest_url = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

    let response = reqwest::blocking::get(manifest_url)
        .map_err(|e| format!("Ошибка при получении manifest: {}", e))?;

    let text = response.text()
        .map_err(|e| format!("Ошибка чтения ответа: {}", e))?;

    let manifest: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Ошибка парсинга manifest: {}", e))?;

    if let Some(versions) = manifest["versions"].as_array() {
        let mut result = Vec::new();
        for version in versions {
            // Фильтруем только версии с типом "release"
            if let Some(version_type) = version["type"].as_str() {
                if version_type == "release" {
                    result.push(version.clone());
                }
            }
        }
        return Ok(result);
    }

    Ok(vec![])
}

// Установка версии Minecraft
#[tauri::command]
fn install_minecraft_version(version: String, window: Window) -> Result<String, String> {
    let minecraft_dir = get_minecraft_dir();
    let version_dir = minecraft_dir.join("versions").join(&version);

    // Отправляем событие начала установки
    let _ = window.emit("install-status", serde_json::json!({
        "status": "starting",
        "message": "Начало установки версии"
    }));

    // Проверяем режим кастомного сервера
    if is_custom_server_mode() {
        // Установка кастомной версии
        let custom_versions = load_custom_versions()?;
        let custom_version = custom_versions.iter()
            .find(|v| v.id == version)
            .ok_or_else(|| format!("Кастомная версия {} не найдена", version))?;

        // Если указана основная ссылка для скачивания, используем её
        if let Some(ref download_url) = custom_version.download_url {
            let _ = window.emit("install-status", serde_json::json!({
                "status": "downloading",
                "message": "Скачивание версии..."
            }));

            // Скачиваем архив/пакет версии
            let download_file_path = version_dir.join(format!("{}.zip", version));
            download_file(download_url, &download_file_path, Some(&window), &format!("{}.zip", version))?;

            // Распаковываем архив (если это zip)
            let _ = window.emit("install-status", serde_json::json!({
                "status": "extracting",
                "message": "Распаковка версии..."
            }));

            // Распаковка zip архива
            if let Ok(file) = std::fs::File::open(&download_file_path) {
                let mut archive = zip::ZipArchive::new(file)
                    .map_err(|e| format!("Не удалось открыть архив: {}", e))?;

                for i in 0..archive.len() {
                    let mut file = archive.by_index(i)
                        .map_err(|e| format!("Ошибка чтения файла из архива: {}", e))?;

                    let outpath = version_dir.join(file.name());

                    // Пропускаем META-INF
                    if file.name().starts_with("META-INF/") {
                        continue;
                    }

                    if let Some(parent) = outpath.parent() {
                        fs::create_dir_all(parent)
                            .map_err(|e| format!("Не удалось создать директорию: {}", e))?;
                    }

                    if let Ok(mut outfile) = fs::File::create(&outpath) {
                        std::io::copy(&mut file, &mut outfile)
                            .map_err(|e| format!("Ошибка копирования файла: {}", e))?;
                    }
                }
            }

            // Удаляем архив после распаковки
            fs::remove_file(&download_file_path).ok();
        } else {
            // Старый способ - скачиваем компоненты по отдельности
            // Скачиваем ядро
            let jar_file = version_dir.join(format!("{}.jar", version));
            let _ = window.emit("install-status", serde_json::json!({
                "status": "downloading",
                "message": "Скачивание ядра..."
            }));
            download_file(&custom_version.core_url, &jar_file, Some(&window), &format!("{}.jar", version))?;

            // Скачиваем version.json если указан
            if let Some(ref version_json_url) = custom_version.version_json_url {
                let json_file = version_dir.join(format!("{}.json", version));
                download_file(version_json_url, &json_file, Some(&window), "version.json")?;
            } else {
                // Создаем минимальный version.json для кастомной версии
                let json_file = version_dir.join(format!("{}.json", version));
                let minimal_json = serde_json::json!({
                    "id": custom_version.id,
                    "mainClass": custom_version.main_class,
                    "libraries": []
                });
                let json_str = serde_json::to_string_pretty(&minimal_json)
                    .map_err(|e| format!("Не удалось сериализовать version.json: {}", e))?;
                fs::write(&json_file, json_str)
                    .map_err(|e| format!("Не удалось записать version.json: {}", e))?;
            }

            // Скачиваем библиотеки если указаны
            if let Some(ref libraries_url) = custom_version.libraries_url {
                let _ = window.emit("install-status", serde_json::json!({
                    "status": "downloading",
                    "message": "Скачивание библиотек..."
                }));
                // Здесь можно добавить логику для скачивания библиотек
            }

            // Скачиваем моды если указаны
            if let Some(ref mods_url) = custom_version.mods_url {
                let mods_dir = minecraft_dir.join("mods");
                fs::create_dir_all(&mods_dir)
                    .map_err(|e| format!("Не удалось создать папку mods: {}", e))?;
                let _ = window.emit("install-status", serde_json::json!({
                    "status": "downloading",
                    "message": "Скачивание модов..."
                }));
                // Здесь можно добавить логику для скачивания модов
            }

            // Скачиваем плагины если указаны
            if let Some(ref plugins_url) = custom_version.plugins_url {
                let plugins_dir = minecraft_dir.join("plugins");
                fs::create_dir_all(&plugins_dir)
                    .map_err(|e| format!("Не удалось создать папку plugins: {}", e))?;
                let _ = window.emit("install-status", serde_json::json!({
                    "status": "downloading",
                    "message": "Скачивание плагинов..."
                }));
                // Здесь можно добавить логику для скачивания плагинов
            }
        }

        // Создаем version.json если его нет (для случая с download_url)
        let json_file = version_dir.join(format!("{}.json", version));
        if !json_file.exists() {
            let minimal_json = serde_json::json!({
                "id": custom_version.id,
                "mainClass": custom_version.main_class,
                "libraries": []
            });
            let json_str = serde_json::to_string_pretty(&minimal_json)
                .map_err(|e| format!("Не удалось сериализовать version.json: {}", e))?;
            fs::write(&json_file, json_str)
                .map_err(|e| format!("Не удалось записать version.json: {}", e))?;
        }

        let _ = window.emit("install-status", serde_json::json!({
            "status": "completed",
            "message": "Установка завершена"
        }));

        return Ok(format!("Кастомная версия {} успешно установлена", version));
    }

    // Обычная установка из официального репозитория
    let json_file = version_dir.join(format!("{}.json", version));

    // Получаем URL для version.json
    let version_url = get_version_url(&version)?;

    // Скачиваем version.json
    download_file(&version_url, &json_file, Some(&window), "version.json")?;

    // Читаем version.json
    let version_json_str = fs::read_to_string(&json_file)
        .map_err(|e| format!("Не удалось прочитать version.json: {}", e))?;

    let version_json: Value = serde_json::from_str(&version_json_str)
        .map_err(|e| format!("Не удалось распарсить version.json: {}", e))?;

    // Скачиваем client jar
    if let Some(downloads) = version_json.get("downloads") {
        if let Some(client) = downloads.get("client") {
            if let Some(url) = client.get("url").and_then(|u| u.as_str()) {
                let jar_file = version_dir.join(format!("{}.jar", version));
                let _ = window.emit("install-status", serde_json::json!({
                    "status": "downloading",
                    "message": "Скачивание клиента..."
                }));
                download_file(url, &jar_file, Some(&window), &format!("{}.jar", version))?;
            }
        }
    }

    // Скачиваем библиотеки
    let libraries_dir = minecraft_dir.join("libraries");
    if let Some(libraries) = version_json["libraries"].as_array() {
        let total_libs = libraries.len();
        let mut lib_index = 0;

        for lib in libraries {
            lib_index += 1;
            // Проверяем правила (rules) для библиотек
            let mut should_download = true;
            if let Some(rules) = lib.get("rules").and_then(|r| r.as_array()) {
                should_download = false;
                for rule in rules {
                    if let Some(action) = rule.get("action").and_then(|a| a.as_str()) {
                        if action == "allow" {
                            if let Some(os) = rule.get("os") {
                                #[cfg(target_os = "windows")]
                                {
                                    if os.get("name").and_then(|n| n.as_str()) == Some("windows") {
                                        should_download = true;
                                    }
                                }
                                #[cfg(target_os = "linux")]
                                {
                                    if os.get("name").and_then(|n| n.as_str()) == Some("linux") {
                                        should_download = true;
                                    }
                                }
                                #[cfg(target_os = "macos")]
                                {
                                    if os.get("name").and_then(|n| n.as_str()) == Some("osx") {
                                        should_download = true;
                                    }
                                }
                            } else {
                                should_download = true;
                            }
                        } else if action == "disallow" {
                            should_download = false;
                        }
                    }
                }
            }

            if !should_download {
                continue;
            }

            if let Some(downloads) = lib.get("downloads") {
                // Скачиваем основной артефакт
                if let Some(artifact) = downloads.get("artifact") {
                    if let Some(url) = artifact.get("url").and_then(|u| u.as_str()) {
                        if let Some(path) = artifact.get("path").and_then(|p| p.as_str()) {
                            let lib_path = libraries_dir.join(path);
                            let lib_name = path.split('/').last().unwrap_or("library");
                            let _ = window.emit("install-status", serde_json::json!({
                                "status": "downloading",
                                "message": format!("Скачивание библиотек ({}/{})...", lib_index, total_libs)
                            }));
                            download_file(url, &lib_path, Some(&window), lib_name).ok(); // Игнорируем ошибки для отдельных библиотек
                        }
                    }
                }

                // Скачиваем natives
                if let Some(classifiers) = downloads.get("classifiers") {
                    #[cfg(target_os = "windows")]
                    let native_key = "natives-windows";
                    #[cfg(target_os = "linux")]
                    let native_key = "natives-linux";
                    #[cfg(target_os = "macos")]
                    let native_key = "natives-osx";

                    if let Some(native) = classifiers.get(native_key) {
                        if let Some(url) = native.get("url").and_then(|u| u.as_str()) {
                            if let Some(path) = native.get("path").and_then(|p| p.as_str()) {
                                let native_path = libraries_dir.join(path);
                                let native_name = path.split('/').last().unwrap_or("native");
                                download_file(url, &native_path, Some(&window), native_name).ok();

                                // Распаковываем natives
                                if lib.get("extract").is_some() {
                                    let natives_dir = version_dir.join("natives");
                                    fs::create_dir_all(&natives_dir).ok();

                                    // Распаковка natives (упрощенная версия)
                                    // В реальности нужно извлечь только указанные файлы, исключая META-INF
                                    if let Ok(file) = std::fs::File::open(&native_path) {
                                        let mut archive = zip::ZipArchive::new(file).ok();
                                        if let Some(ref mut archive) = archive {
                                            for i in 0..archive.len() {
                                                if let Ok(mut file) = archive.by_index(i) {
                                                    let outpath = natives_dir.join(file.name());
                                                    if file.name().starts_with("META-INF/") {
                                                        continue;
                                                    }
                                                    if let Some(parent) = outpath.parent() {
                                                        fs::create_dir_all(parent).ok();
                                                    }
                                                    if let Ok(mut outfile) = fs::File::create(&outpath) {
                                                        std::io::copy(&mut file, &mut outfile).ok();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Отправляем событие завершения установки
    let _ = window.emit("install-status", serde_json::json!({
        "status": "completed",
        "message": "Установка завершена"
    }));

    Ok(format!("Версия {} успешно установлена", version))
}

#[tauri::command]
async fn launch_minecraft(
    version: String,
    username: String,
    memory: u64,
    width: u64,
    height: u64,
    fullscreen: bool,
) -> Result<String, String> {
    // Проверяем что версия установлена
    if !check_version_installed(version.clone()) {
        return Err(format!("Версия {} не установлена", version));
    }

    // Находим Java
    let java_path = find_java().ok_or("Java не найдена. Убедитесь что Java установлена и добавлена в PATH или JAVA_HOME")?;

    let minecraft_dir = get_minecraft_dir();
    let version_dir = minecraft_dir.join("versions").join(&version);
    let json_file = version_dir.join(format!("{}.json", version));

    // Получаем jar файл версии
    let jar_file = version_dir.join(format!("{}.jar", version));
    if !jar_file.exists() {
        return Err(format!("Jar файл версии не найден: {}", jar_file.to_string_lossy()));
    }

    // Строим команду запуска
    let mut cmd = Command::new(&java_path);

    // Параметры JVM
    cmd.arg(format!("-Xmx{}M", memory));
    cmd.arg(format!("-Xms256M"));
    cmd.arg("-Dminecraft.launcher.brand=custom");
    cmd.arg("-Dminecraft.launcher.version=1.0");

    // Строим classpath
    let mut classpath_parts = Vec::new();
    classpath_parts.push(jar_file.to_string_lossy().to_string());

    let main_class: String;
    let mut asset_index: Option<String> = None;

    // Проверяем режим кастомного сервера
    if is_custom_server_mode() {
        // Загружаем кастомную версию
        let custom_versions = load_custom_versions()?;
        let custom_version = custom_versions.iter()
            .find(|v| v.id == version)
            .ok_or_else(|| format!("Кастомная версия {} не найдена", version))?;

        main_class = custom_version.main_class.clone();

        // Добавляем моды в classpath если есть
        let mods_dir = minecraft_dir.join("mods");
        if mods_dir.exists() {
            if let Ok(entries) = fs::read_dir(&mods_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("jar") {
                        classpath_parts.push(path.to_string_lossy().to_string());
                    }
                }
            }
        }
    } else {
        // Обычный режим - читаем version.json
        let json_file = version_dir.join(format!("{}.json", version));
        let version_json_str = fs::read_to_string(&json_file)
            .map_err(|e| format!("Не удалось прочитать version.json: {}", e))?;

        let version_json: Value = serde_json::from_str(&version_json_str)
            .map_err(|e| format!("Не удалось распарсить version.json: {}", e))?;

        // Получаем natives путь из version.json
        let natives_path = version_dir.join("natives");
        if natives_path.exists() {
            let natives_str = natives_path.to_string_lossy().to_string();
            cmd.arg(format!("-Djava.library.path={}", natives_str));
        }

        // Добавляем библиотеки из version.json если есть
        if let Some(libraries) = version_json["libraries"].as_array() {
            let libraries_dir = minecraft_dir.join("libraries");
            for lib in libraries {
                if let Some(downloads) = lib.get("downloads") {
                    if let Some(artifact) = downloads.get("artifact") {
                        if let Some(path) = artifact.get("path").and_then(|p| p.as_str()) {
                            let lib_path = libraries_dir.join(path);
                            if lib_path.exists() {
                                classpath_parts.push(lib_path.to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
        }

        main_class = version_json["mainClass"]
            .as_str()
            .ok_or("mainClass не найден в version.json")?
            .to_string();

        // Получаем assetIndex из version.json
        if let Some(ai) = version_json["assetIndex"]["id"].as_str() {
            asset_index = Some(ai.to_string());
        }
    }

    #[cfg(target_os = "windows")]
    let classpath_separator = ";";
    #[cfg(not(target_os = "windows"))]
    let classpath_separator = ":";

    cmd.arg("-cp");
    cmd.arg(classpath_parts.join(classpath_separator));

    // Главный класс
    cmd.arg(&main_class);

    // Параметры игры
    cmd.arg("--username").arg(&username);
    cmd.arg("--version").arg(&version);
    cmd.arg("--gameDir").arg(minecraft_dir.to_string_lossy().as_ref());

    let assets_dir = minecraft_dir.join("assets");
    cmd.arg("--assetsDir").arg(assets_dir.to_string_lossy().as_ref());

    // Добавляем assetIndex если есть (только для обычных версий)
    if let Some(ref ai) = asset_index {
        cmd.arg("--assetIndex").arg(ai);
    }

    // Обязательные параметры для аутентификации (офлайн-режим)
    let player_uuid = generate_uuid_from_username(&username);
    cmd.arg("--uuid").arg(&player_uuid);
    cmd.arg("--accessToken").arg("0"); // Фиктивный токен для офлайн-режима
    cmd.arg("--userType").arg("legacy"); // Тип пользователя для офлайн-режима

    // Параметры окна
    cmd.arg("--width").arg(width.to_string());
    cmd.arg("--height").arg(height.to_string());
    if fullscreen {
        cmd.arg("--fullscreen");
    }

    // Запускаем в отдельном процессе
    cmd.current_dir(&minecraft_dir);

    // Запускаем процесс
    let child = cmd.spawn()
        .map_err(|e| format!("Не удалось запустить Minecraft: {}. Убедитесь что Java установлена и версия {} правильно установлена.", e, version))?;

    let pid = child.id();

    // Сохраняем PID процесса
    {
        let mut pid_store = MINECRAFT_PID.lock().unwrap();
        *pid_store = Some(pid);
    }

    Ok(format!("Minecraft запущен (PID: {:?})", pid))
}

#[tauri::command]
fn is_minecraft_running() -> bool {
    let mut pid_store = MINECRAFT_PID.lock().unwrap();

    if let Some(pid) = *pid_store {
        let is_running = {
            // Проверяем, существует ли процесс с этим PID
            #[cfg(target_os = "windows")]
            {
                // На Windows используем tasklist для проверки процесса
                if let Ok(output) = Command::new("tasklist")
                    .args(&["/FI", &format!("PID eq {}", pid), "/NH"])
                    .output()
                {
                    if let Ok(output_str) = String::from_utf8(output.stdout) {
                        // Проверяем, что в выводе есть PID (процесс существует)
                        let lines: Vec<&str> = output_str.lines().collect();
                        for line in lines {
                            if line.contains(&pid.to_string()) && !line.trim().is_empty() {
                                return true;
                            }
                        }
                    }
                }
                false
            }

            #[cfg(target_os = "linux")]
            {
                // На Linux проверяем через /proc
                let proc_path = format!("/proc/{}", pid);
                std::path::Path::new(&proc_path).exists()
            }

            #[cfg(target_os = "macos")]
            {
                // На macOS используем ps
                if let Ok(output) = Command::new("ps")
                    .args(&["-p", &pid.to_string()])
                    .output()
                {
                    output.status.success()
                } else {
                    false
                }
            }
        };

        // Если процесс не запущен, очищаем PID
        if !is_running {
            *pid_store = None;
        }

        is_running
    } else {
        false
    }
}

#[tauri::command]
fn save_launcher_settings(
    username: String,
    version: String,
    memory: u64,
    width: u64,
    height: u64,
    fullscreen: bool,
) -> Result<String, String> {
    let config_path = get_launcher_config_path();

    // Загружаем существующие настройки чтобы сохранить custom_server_mode
    let mut custom_server_mode = false;
    if config_path.exists() {
        if let Ok(json_str) = fs::read_to_string(&config_path) {
            if let Ok(existing_settings) = serde_json::from_str::<LauncherSettings>(&json_str) {
                custom_server_mode = existing_settings.custom_server_mode;
            }
        }
    }

    let settings = LauncherSettings {
        username,
        version,
        settings: GameSettingsData {
            memory,
            width,
            height,
            fullscreen,
        },
        custom_server_mode,
    };

    let json = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Не удалось сериализовать настройки: {}", e))?;

    fs::write(&config_path, json)
        .map_err(|e| format!("Не удалось сохранить настройки: {}", e))?;

    Ok("Настройки сохранены".to_string())
}

#[tauri::command]
fn load_launcher_settings() -> Result<Value, String> {
    let config_path = get_launcher_config_path();

    if !config_path.exists() {
        // Возвращаем настройки по умолчанию
        return Ok(serde_json::json!({
            "username": "",
            "version": "",
            "customServerMode": false,
            "settings": {
                "memory": 2048,
                "width": 1920,
                "height": 1080,
                "fullscreen": false
            }
        }));
    }

    let json_str = fs::read_to_string(&config_path)
        .map_err(|e| format!("Не удалось прочитать настройки: {}", e))?;

    let settings: LauncherSettings = serde_json::from_str(&json_str)
        .map_err(|e| format!("Не удалось распарсить настройки: {}", e))?;

    Ok(serde_json::json!({
        "username": settings.username,
        "version": settings.version,
        "customServerMode": settings.custom_server_mode,
        "settings": {
            "memory": settings.settings.memory,
            "width": settings.settings.width,
            "height": settings.settings.height,
            "fullscreen": settings.settings.fullscreen
        }
    }))
}

// Установка режима кастомного сервера
#[tauri::command]
fn set_custom_server_mode(enabled: bool) -> Result<String, String> {
    let config_path = get_launcher_config_path();

    // Загружаем существующие настройки
    let mut settings = if config_path.exists() {
        if let Ok(json_str) = fs::read_to_string(&config_path) {
            serde_json::from_str::<LauncherSettings>(&json_str)
                .unwrap_or_else(|_| LauncherSettings {
                    username: String::new(),
                    version: String::new(),
                    settings: GameSettingsData {
                        memory: 2048,
                        width: 1920,
                        height: 1080,
                        fullscreen: false,
                    },
                    custom_server_mode: false,
                })
        } else {
            LauncherSettings {
                username: String::new(),
                version: String::new(),
                settings: GameSettingsData {
                    memory: 2048,
                    width: 1920,
                    height: 1080,
                    fullscreen: false,
                },
                custom_server_mode: false,
            }
        }
    } else {
        LauncherSettings {
            username: String::new(),
            version: String::new(),
            settings: GameSettingsData {
                memory: 2048,
                width: 1920,
                height: 1080,
                fullscreen: false,
            },
            custom_server_mode: false,
        }
    };

    settings.custom_server_mode = enabled;

    let json = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Не удалось сериализовать настройки: {}", e))?;

    fs::write(&config_path, json)
        .map_err(|e| format!("Не удалось сохранить настройки: {}", e))?;

    Ok(if enabled {
        "Режим кастомного сервера включен".to_string()
    } else {
        "Режим кастомного сервера выключен".to_string()
    })
}

// Получение кастомных версий
#[tauri::command]
fn get_custom_versions() -> Result<Vec<Value>, String> {
    let versions = load_custom_versions()?;
    let mut result = Vec::new();

    for version in versions {
        result.push(serde_json::json!({
            "id": version.id,
            "name": version.name,
            "download_url": version.download_url,
            "core_url": version.core_url,
            "version_json_url": version.version_json_url,
            "libraries_url": version.libraries_url,
            "mods_url": version.mods_url,
            "plugins_url": version.plugins_url,
            "main_class": version.main_class,
            "release_time": version.release_time
        }));
    }

    Ok(result)
}

// Добавление/обновление кастомной версии
#[tauri::command]
fn save_custom_version(version: Value) -> Result<String, String> {
    let mut versions = load_custom_versions().unwrap_or_default();

    let custom_version: CustomVersion = serde_json::from_value(version)
        .map_err(|e| format!("Неверный формат версии: {}", e))?;

    // Ищем существующую версию с таким же id
    if let Some(existing) = versions.iter_mut().find(|v| v.id == custom_version.id) {
        *existing = custom_version;
    } else {
        versions.push(custom_version);
    }

    save_custom_versions(&versions)?;

    Ok("Кастомная версия сохранена".to_string())
}

// Удаление кастомной версии
#[tauri::command]
fn delete_custom_version(version_id: String) -> Result<String, String> {
    let mut versions = load_custom_versions()?;

    let initial_len = versions.len();
    versions.retain(|v| v.id != version_id);

    if versions.len() == initial_len {
        return Err(format!("Версия {} не найдена", version_id));
    }

    save_custom_versions(&versions)?;

    Ok(format!("Версия {} удалена", version_id))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .invoke_handler(tauri::generate_handler![
            get_total_memory,
            get_minecraft_path,
            ensure_minecraft_dir,
            get_installed_versions,
            check_version_installed,
            launch_minecraft,
            is_minecraft_running,
            save_launcher_settings,
            load_launcher_settings,
            install_minecraft_version,
            get_available_versions,
            set_custom_server_mode,
            get_custom_versions,
            save_custom_version,
            delete_custom_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
