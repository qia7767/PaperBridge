//! Explicitly opt-in native integration fixtures; excluded from public release binaries.
use crate::*;
use serde_json::{json, Value};
use std::{fs, path::PathBuf};
pub fn handle(args: &[String]) -> bool {
    if args.len() == 4 && args[1] == "--core-request" {
        let value = (|| {
            let v: Value = serde_json::from_slice(&fs::read(&args[2]).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            match v["action"].as_str().unwrap_or("") {
                "translate" => inference::translate_with_library_refresh(
                    v["text"].as_str().unwrap_or(""),
                    v["source"].as_str().unwrap_or("en"),
                    v["target"].as_str().unwrap_or("zh"),
                    v["engine"].as_str(),
                    false,
                    v["library"].as_str(),
                    v["force"].as_bool().unwrap_or(false),
                )
                .map(|t| json!({"text":t})),
                "hymt_bidi_fixture" => {
                    let mut values = json!({});
                    for (label, source, target, text) in [
                        (
                            "zh_en",
                            "zh",
                            "en",
                            "机器学习可以帮助研究人员分析复杂的数据。",
                        ),
                        (
                            "en_zh",
                            "en",
                            "zh",
                            "Machine learning helps researchers analyze complex data.",
                        ),
                        (
                            "again_zh_en",
                            "zh",
                            "en",
                            "机器学习可以帮助研究人员分析复杂的数据。",
                        ),
                    ] {
                        values[label] = json!(inference::translate(
                            text,
                            source,
                            target,
                            Some("hymt"),
                            false
                        )?);
                    }
                    Ok(values)
                }
                "ocr_only_fixture" => {
                    let id = capture::process_frame(
                        capture::Frame {
                            x: 0,
                            y: 0,
                            width: 200,
                            height: 100,
                            pixels: vec![255; 200 * 100 * 4],
                        },
                        "en",
                        "zh",
                        true,
                        false,
                    )?;
                    let value = result_windows::payload(&id)?;
                    result_windows::dismiss(&id);
                    Ok(value)
                }
                "ocr_reuse_fixture" => {
                    let old = config::read()?["reuse_ocr_window"].clone();
                    let shared = config::read()?["share_translation_window"].clone();
                    config::save(
                        json!({"reuse_ocr_window":true,"share_translation_window":false}),
                    )?;
                    let make = |text: &str| json!({"source":text,"translated":"","source_code":"en","target_code":"zh","engine":"argos","mode":"ocr","ocr_pending":true});
                    let (first, ticket1) = result_windows::enqueue_at(make("first"))?;
                    let (second, ticket2) = result_windows::enqueue_at(make("second"))?;
                    let stale_rejected = !result_windows::update_at(
                        &first,
                        Some(ticket1),
                        json!({"source":"stale"}),
                    )?;
                    let current_accepted = result_windows::update_at(
                        &second,
                        Some(ticket2),
                        json!({"source":"current"}),
                    )?;
                    config::save(json!({"reuse_ocr_window":false}))?;
                    let third = result_windows::enqueue(make("third"))?;
                    config::save(
                        json!({"reuse_ocr_window":old,"share_translation_window":shared}),
                    )?;
                    result_windows::dismiss(&first);
                    result_windows::dismiss(&third);
                    Ok(
                        json!({"reused":first==second,"multiple_when_disabled":third!=second,"stale_rejected":stale_rejected,"current_accepted":current_accepted}),
                    )
                }
                "shared_window_fixture" => {
                    let previous = config::read()?["share_translation_window"].clone();
                    config::save(json!({"share_translation_window":true}))?;
                    let make = |mode: &str| json!({"source":"","translated":"","source_code":"en","target_code":"zh","engine":"argos","mode":mode,"ocr_pending":true});
                    let (first, ticket) = result_windows::enqueue_at(make("ocr"))?;
                    let (second, _) = result_windows::enqueue_at(make("selection"))?;
                    let stale = !result_windows::update_at(
                        &first,
                        Some(ticket),
                        json!({"source":"old OCR"}),
                    )?;
                    let separate = result_windows::enqueue(make("ocr_only"))?;
                    config::save(json!({"share_translation_window":false}))?;
                    let third = result_windows::enqueue(make("ocr"))?;
                    let value = json!({"shared":first==second,"stale_rejected":stale,"ocr_only_separate":separate!=second,"separate_when_disabled":third!=second});
                    for id in [first, separate, third] {
                        result_windows::dismiss(&id);
                    }
                    config::save(json!({"share_translation_window":previous}))?;
                    Ok(value)
                }
                "main_image_fixture" => result_inputs::image_text(
                    v["image"].as_str().unwrap_or(""),
                    v["source"].as_str().unwrap_or("en"),
                    v["target"].as_str().unwrap_or("zh"),
                )
                .map(|text| json!({"text":text})),
                "image_input_fixture" => {
                    let id = result_windows::enqueue(
                        json!({"source":"before","translated":"","source_code":"en","target_code":"zh","engine":config::read()?["translator_engine"],"mode":"text","pending":false}),
                    )?;
                    result_inputs::paste(
                        &id,
                        v["image"].as_str().unwrap_or(""),
                        &json!({"source":"en","target":"zh","client_revision":0}),
                    )?;
                    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
                    let value = loop {
                        let value = result_windows::payload(&id)?;
                        if value["ocr_pending"] != true {
                            break value;
                        }
                        if std::time::Instant::now() > deadline {
                            return Err("图片识别超时".into());
                        }
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    };
                    result_windows::dismiss(&id);
                    Ok(value)
                }
                "api_preset_fixture" => {
                    let p = json!({"id":"fixture-one","name":"测试预设一","provider":"openai-compatible","profile":{"url":"http://127.0.0.1:55477","model":"test-model","vision":true}});
                    config::save(
                        json!({"api_presets":[p],"translator_engine":"preset:fixture-one","ocr_engine":"preset:fixture-one"}),
                    )?;
                    let c = config::read()?;
                    let (provider, profile, key) = api_presets::resolve("preset:fixture-one", &c)?;
                    Ok(
                        json!({"provider":provider,"model":profile["model"],"empty_key_allowed_locally":key.is_empty(),"settings_roundtrip":c["translator_engine"]=="preset:fixture-one"}),
                    )
                }
                "preset_crud_fixture" => {
                    let mut ids = Vec::new();
                    let result = (|| {
                        let make = |name: &str| json!({"id":"","name":name,"provider":"openai-compatible","profile":{"url":"http://127.0.0.1:55477","model":"test-model","vision":true}});
                        let first = tauri::async_runtime::block_on(api_presets::save_api_preset(
                            make("预设甲"),
                            "synthetic-a".into(),
                            true,
                        ))?;
                        let one = first["id"].as_str().unwrap().to_owned();
                        ids.push(one.clone());
                        let second = tauri::async_runtime::block_on(api_presets::save_api_preset(
                            make("预设乙"),
                            "synthetic-b".into(),
                            false,
                        ))?;
                        let two = second["id"].as_str().unwrap().to_owned();
                        ids.push(two.clone());
                        let c = config::read()?;
                        let isolated = api_presets::secret(
                            api_presets::find(&api_presets::engine_id(&one), &c).unwrap(),
                        ) == "synthetic-a"
                            && api_presets::secret(
                                api_presets::find(&api_presets::engine_id(&two), &c).unwrap(),
                            ) == "synthetic-b";
                        let copy = tauri::async_runtime::block_on(api_presets::copy_api_preset(
                            one.clone(),
                        ))?;
                        let duplicate = copy["id"].as_str().unwrap().to_owned();
                        ids.push(duplicate.clone());
                        let c = config::read()?;
                        let copied = api_presets::secret(
                            api_presets::find(&api_presets::engine_id(&duplicate), &c).unwrap(),
                        ) == "synthetic-a";
                        tauri::async_runtime::block_on(api_presets::remove_api_preset(
                            one.clone(),
                            false,
                        ))?;
                        let c = config::read()?;
                        let fallback = c["translator_engine"] == "hymt";
                        let retained = api_presets::secret(
                            api_presets::find(&api_presets::engine_id(&two), &c).unwrap(),
                        ) == "synthetic-b";
                        tauri::async_runtime::block_on(api_presets::remove_api_preset(
                            duplicate.clone(),
                            true,
                        ))?;
                        let c = config::read()?;
                        let cleared = api_presets::secret(
                            api_presets::find(&api_presets::engine_id(&duplicate), &c).unwrap(),
                        )
                        .is_empty();
                        Ok(
                            json!({"isolated":isolated,"copied":copied,"fallback":fallback,"other_key_retained":retained,"cleared":cleared}),
                        )
                    })();
                    for id in ids {
                        let _ = tauri::async_runtime::block_on(api_presets::remove_api_preset(
                            id, false,
                        ));
                    }
                    result
                }
                "api_key_fixture" => {
                    let url = format!("http://127.0.0.1:55477/{}", id());
                    let p = json!({"url":url,"model":"synthetic"});
                    providers::prepare("openai-compatible", &p, "synthetic-test")?;
                    let saved = !providers::key("openai-compatible", &url).is_empty();
                    providers::forget_key("openai-compatible", &url)?;
                    let removed = providers::key("openai-compatible", &url).is_empty();
                    providers::prepare("openai-compatible", &p, "synthetic-test-2")?;
                    let replaced = !providers::key("openai-compatible", &url).is_empty();
                    providers::forget_key("openai-compatible", &url)?;
                    Ok(json!({"saved":saved,"removed":removed,"replaced":replaced}))
                }
                "result_reuse_fixture" => {
                    let old = config::read()?["reuse_selection_window"].clone();
                    config::save(json!({"reuse_selection_window":true}))?;
                    let make = |text: &str| json!({"source":text,"translated":"","source_code":"en","target_code":"zh","engine":"argos","mode":"selection","pending":true,"auto_copy":false});
                    let first = result_windows::enqueue(make("first"))?;
                    let second = result_windows::enqueue(make("second"))?;
                    config::save(json!({"reuse_selection_window":false}))?;
                    let third = result_windows::enqueue(make("third"))?;
                    config::save(json!({"reuse_selection_window":old}))?;
                    result_windows::dismiss(&first);
                    result_windows::dismiss(&third);
                    Ok(json!({"reused":first==second,"multiple":third!=second}))
                }
                "model_lifecycle_fixture" => {
                    let engine = v["engine"].as_str().unwrap_or("ocr").to_owned();
                    let key = engine.clone();
                    let ticket = model_lifecycle::epoch(&key);
                    model_lifecycle::loading(&key, ticket)?;
                    let worker =
                        std::thread::spawn(move || model_lifecycle::warm(&key, "en", "zh", ticket));
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    model_lifecycle::cancel(&engine);
                    let canceled = worker.join().map_err(|_| "加载线程失败")?.is_err();
                    let after_cancel = model_lifecycle::snapshot();
                    let ticket = model_lifecycle::epoch(&engine);
                    model_lifecycle::warm(&engine, "en", "zh", ticket)?;
                    let loaded = model_lifecycle::snapshot();
                    model_lifecycle::cancel(&engine);
                    Ok(
                        json!({"canceled":canceled,"after_cancel":after_cancel,"loaded":loaded,"released":model_lifecycle::snapshot()}),
                    )
                }
                "windows_package_plan" => {
                    let codes = v["languages"]
                        .as_array()
                        .ok_or("缺少语言")?
                        .iter()
                        .map(|v| v.as_str().ok_or("语言无效").map(str::to_owned))
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(
                        json!({"capabilities":windows_packages::plan(v["operation"].as_str().unwrap_or("install"),&codes)?}),
                    )
                }
                "windows_package_check" => {
                    windows_packages::manage("install", &vec!["en".into(), "zh".into()])
                }
                "online_audit" => Ok(providers::audit(v["provider"].as_str().unwrap_or("google"))),
                "models" => inference::models("catalog", None, false),
                "model_status" => model_tools::status(),
                "select_ocr_program" => model_tools::select_existing(
                    v["engine"].as_str().ok_or("缺少引擎")?,
                    std::path::Path::new(v["path"].as_str().ok_or("缺少程序路径")?),
                ),
                "runtime" => inference::runtime(
                    v["kind"].as_str().unwrap_or("documents"),
                    v["request"].clone(),
                ),
                "desktop_probe" => {
                    let frame = capture::grab(None)?;
                    let crop = frame.crop(0, 0, frame.width.min(40), frame.height.min(40))?;
                    let png = crop.png()?;
                    let c = config::defaults();
                    for key in [
                        "translate_hotkey",
                        "copy_hotkey",
                        "translate_selection_hotkey",
                        "toggle_window_hotkey",
                    ] {
                        system::parse_hotkey(c[key].as_str().unwrap())?;
                    }
                    Ok(
                        json!({"capture_backend":"xcap","width":frame.width,"height":frame.height,"png_bytes":png.len(),"chinese":system::chinese_script("机器学习与核物理",true)?}),
                    )
                }
                "windows_ocr_fixture" => system::windows_ocr(
                    std::path::Path::new(v["path"].as_str().ok_or("缺少图片")?),
                    "en",
                ),
                "save_settings" => {
                    config::save(v["values"].clone())?;
                    read_settings()
                }
                "result_options_fixture" => {
                    if v["read"] == true {
                        return Ok(result_options::opening(
                            &config::read()?,
                            v["mode"].as_str().unwrap_or("text"),
                        ));
                    }
                    config::save(
                        json!({"result_open_behavior":"defaults","share_translation_window":false,"reuse_ocr_window":false}),
                    )?;
                    let make = |mode| json!({"source":"private source","translated":"private translation","source_code":"en","target_code":"zh","engine":"hymt","mode":mode,"pending":false});
                    let one = result_windows::enqueue(make("selection"))?;
                    let changed =
                        json!({"collapsed":true,"scale":1.3,"pinned":false,"clipboard":true});
                    result_options::patch(&one, &changed);
                    result_windows::dismiss(&one);
                    config::save(json!({"result_open_behavior":"previous"}))?;
                    let two = result_windows::enqueue(make("ocr"))?;
                    let restored = result_windows::payload(&two)?["window_options"].clone();
                    let restored_common = changed
                        .as_object()
                        .unwrap()
                        .iter()
                        .all(|(k, v)| restored[k] == *v);
                    result_windows::dismiss(&two);
                    let live = result_windows::enqueue(make("dynamic"))?;
                    result_options::patch(&live, &json!({"dynamic_auto":true}));
                    result_windows::dismiss(&live);
                    let restored_auto = result_options::opening(&config::read()?, "dynamic")
                        ["dynamic_auto"]
                        == true;
                    config::save(json!({"result_open_behavior":"defaults"}))?;
                    let default_auto = result_options::opening(&config::read()?, "dynamic")
                        ["dynamic_auto"]
                        == false;
                    let default_common = result_options::opening(&config::read()?, "selection")
                        ["collapsed"]
                        == false;
                    let raw = fs::read_to_string(root()?.join("data/result-options.json"))
                        .map_err(|e| e.to_string())?;
                    Ok(
                        json!({"restored_common":restored_common,"restored_auto":restored_auto,"default_auto":default_auto,"default_common":default_common,"content_excluded":!raw.contains("private")}),
                    )
                }
                "prepare_terms_folder" => glossary::prepare_folder().map(|_| json!({"ready":true})),
                "set_terms_directory" => {
                    glossary::select_folder(v["path"].as_str().map(PathBuf::from))
                }
                "translation_context_fixture" => {
                    let mut outputs = vec![];
                    for step in v["steps"].as_array().ok_or("测试参数无效")? {
                        let label = step["label"].as_str().unwrap_or("result-context-fixture");
                        if step["close"] == true {
                            translation_context::clear(label);
                            continue;
                        }
                        if let Some(memory) = step.get("remember") {
                            tauri::async_runtime::block_on(glossary::glossary_action(
                                "remember".into(),
                                Some(memory.clone()),
                            ))?;
                            continue;
                        }
                        if let Some(image) = step["image"].as_str() {
                            outputs.push(
                                providers::direct_vision_with_context(
                                    step["engine"].as_str().unwrap_or("openai-compatible"),
                                    image,
                                    step["source"].as_str().unwrap_or("en"),
                                    step["target"].as_str().unwrap_or("zh"),
                                    &config::read()?,
                                    step["library"].as_str(),
                                    Some(label),
                                )?["translated"]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_owned(),
                            );
                            continue;
                        }
                        outputs.push(inference::translate_with_session(
                            step["text"].as_str().unwrap_or(""),
                            step["source"].as_str().unwrap_or("en"),
                            step["target"].as_str().unwrap_or("zh"),
                            step["engine"].as_str(),
                            false,
                            step["library"].as_str(),
                            step["force"].as_bool().unwrap_or(false),
                            Some(label),
                        )?);
                    }
                    Ok(json!({"outputs":outputs,"models_started":false}))
                }
                "popup_options_fixture" => {
                    config::save(json!({"result_open_behavior":"previous"}))?;
                    for mode in ["text", "ocr_only", "dynamic"] {
                        let first = format!("fixture-first-{mode}");
                        let last = format!("fixture-last-{mode}");
                        result_options::register(&first, mode, &json!({"pinned":true,"scale":1.0}));
                        result_options::register(
                            &last,
                            mode,
                            &json!({"pinned":false,"scale":1.3,"collapsed":true,"dynamic_auto":mode=="dynamic","region_visible":mode=="dynamic","library":mode}),
                        );
                        result_options::closed(&first);
                        result_options::closed(&last);
                    }
                    let c = config::read()?;
                    Ok(
                        json!({"translation":result_options::opening(&c,"selection"),"ocr_only":result_options::opening(&c,"ocr_only"),"dynamic":result_options::opening(&c,"dynamic")}),
                    )
                }
                "history_page" => config::history_page(
                    v["kind"].as_str().unwrap_or("translation"),
                    v["page"].as_u64().unwrap_or(1) as usize,
                    v["page_size"].as_u64().unwrap_or(20) as usize,
                    v["source"].as_str().unwrap_or(""),
                    v["target"].as_str().unwrap_or(""),
                    v["query"].as_str().unwrap_or(""),
                ),
                "glossary_action" => tauri::async_runtime::block_on(glossary::glossary_action(
                    v["operation"].as_str().unwrap_or("state").to_owned(),
                    v.get("value").cloned(),
                )),
                "reorder_api_presets" => {
                    tauri::async_runtime::block_on(api_presets::reorder_api_presets(
                        serde_json::from_value(v["ids"].clone()).map_err(|_| "预设顺序无效")?,
                    ))
                }
                "localization_fixture" => {
                    let c = config::read()?;
                    Ok(
                        json!({"language":c["interface_language"],"main":localization::text("研译"),"ocr":localization::text("研译 · 截图识字"),"save":localization::text("保存设置"),"source":c["ocr_translate_source_language"],"target":c["ocr_translate_target_language"]}),
                    )
                }
                "vision_fixture" => providers::direct_vision(
                    v["provider"].as_str().unwrap_or("openai-compatible"),
                    v["image"].as_str().unwrap_or(""),
                    "en",
                    "zh",
                    &config::read()?,
                ),
                "credential_fixture" => {
                    let target = format!("PaperBridge-test-{}", id());
                    let entry = keyring::Entry::new("PaperBridge-test", &target)
                        .map_err(|e| e.to_string())?;
                    entry
                        .set_password("synthetic-test-secret")
                        .map_err(|e| e.to_string())?;
                    let result = entry
                        .get_password()
                        .map_err(|e| e.to_string())
                        .map(|v| v == "synthetic-test-secret");
                    let _ = entry.delete_credential();
                    Ok(json!({"roundtrip":result?}))
                }
                "pending_hymt_selection_fixture" => {
                    let c = config::defaults();
                    let ticket = model_lifecycle::epoch("hymt");
                    model_lifecycle::loading("hymt", ticket)?;
                    model_lifecycle::set_selection("hymt", ticket, &c)?;
                    config::save(
                        json!({"hymt_model_id":"7b-q8_0","hymt_device":"cpu","hymt_preload":true}),
                    )?;
                    let before = model_lifecycle::snapshot();
                    let effective = inference::effective_hymt_config_for(&config::read()?, "hymt");
                    config::save(json!({"hymt_device":"Vulkan0","hymt_cpu_threads":8}))?;
                    let after = model_lifecycle::snapshot();
                    model_lifecycle::cancel("hymt");
                    Ok(
                        json!({"before":before,"after":after,"effective":hymt_models::fingerprint(&effective),"released":inference::effective_hymt_config_for(&config::read()?, "hymt"),"models_started":false}),
                    )
                }
                "download_thread_settings_fixture" => {
                    config::save(json!({"download_threads":2}))?;
                    let first = install_jobs::run_named("fixture", "thread snapshot", || {
                        let before = install_jobs::thread_count();
                        config::save(json!({"download_threads":7}))?;
                        Ok::<Value, String>(
                            json!({"before":before,"after":install_jobs::thread_count(),"job":install_jobs::snapshot()["configured_threads"],"setting":config::read()?["download_threads"]}),
                        )
                    })?;
                    let next = install_jobs::run_named("fixture", "next download", || {
                        Ok::<_, String>(install_jobs::thread_count())
                    })?;
                    Ok(
                        json!({"current":first,"next":next,"cleared":install_jobs::thread_count().is_none()}),
                    )
                }
                "hymt_load_plan" => {
                    let c = config::read()?;
                    Ok(
                        json!({"startup_allowed":hymt_models::startup_allowed(&c),"memory_check":hymt_models::check_load_memory(&c).err(),"models_started":false}),
                    )
                }
                "hymt_options" => hymt_models::inventory(),
                "diagnostics" => diagnostics_snapshot(),
                "config_cache_fixture" => {
                    config::save(json!({"theme":"light"}))?;
                    let _ = config::read()?;
                    let _ = config::read()?;
                    let before = config::physical_reads();
                    let start = std::time::Instant::now();
                    for _ in 0..1000 {
                        let _ = config::read()?;
                    }
                    let after = config::physical_reads();
                    let path = root()?.join("data/config.json");
                    let mut external: Value =
                        serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
                            .map_err(|e| e.to_string())?;
                    external["theme"] = json!("dark");
                    config::atomic(&path, &external)?;
                    let changed = config::read()?["theme"] == "dark";
                    Ok(
                        json!({"cached_reads":1000,"physical_reads":after-before,"external_change_detected":changed,"elapsed_ms":start.elapsed().as_millis(),"models_started":false}),
                    )
                }
                "settings" => read_settings(),
                _ => Err("测试操作无效".into()),
            }
        })();
        let result = match value {
            Ok(v) => json!({"ok":true,"result":v}),
            Err(e) => json!({"ok":false,"error":e}),
        };
        let _ = config::atomic(&PathBuf::from(&args[3]), &result);
        inference::shutdown();
        return true;
    }
    false
}
